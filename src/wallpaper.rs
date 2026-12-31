//! Desktop wallpaper changes are submitted to Windows via its Shell API.
mod fullscreen;
mod native;
mod probe;
#[cfg(test)]
mod tests;

// Mock shell failures must never end up in a real user journal.
#[cfg(test)]
fn log(message: &str) {
    eprintln!("{message}");
}

use crate::{win::*, worker};
use anyhow::{ensure, Context, Result};
use quietframe::transition::{midpoint, sample, Effect, SOFT};
use quietframe::{
    desktop::Pause,
    local, render, scan,
    timing::{next_frame, Next, Supply},
    Cursor, Photo, Settings,
};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc,
};
use std::{
    fs,
    os::windows::ffi::OsStrExt,
    sync::{
        mpsc::{self, Receiver, Sender},
        OnceLock,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{
        Power::*, RemoteDesktop::*, StationsAndDesktops::*,
        SystemServices::GUID_SESSION_DISPLAY_STATUS, Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::*,
};

pub const STATUS: u32 = WM_APP + 24;
pub const PROBED: u32 = WM_APP + 25;
const SETTLE: Duration = Duration::from_millis(350);
const RETRY: Duration = Duration::from_secs(60);
const SLOTS: [&str; 3] = ["desktop-a.jpg", "desktop-b.jpg", "desktop-transition.jpg"];

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Starting,
    Playing,
    Paused,
    Fullscreen,
    LowBattery,
    Single,
    Empty,
    Error,
}
enum Event {
    Configure(Option<Box<Settings>>),
    AutoPause(bool),
    Timing(u64, u64),
    Lock(bool),
    Disconnected(bool),
    DisplayOff(bool),
    Suspend(bool),
    Power,
    Next,
    Probe,
    Quit,
}

// The native picker and confirmation dialogs run nested message loops while
// the UI model is borrowed. Deliver power/session events even inside them.
static EVENTS: OnceLock<Sender<Event>> = OnceLock::new();

pub unsafe fn notify(message: u32, w: usize, l: isize) {
    let Some(tx) = EVENTS.get() else { return };
    let event = match (message, w as u32) {
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => Event::Lock(true),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => Event::Lock(false),
        (WM_WTSSESSION_CHANGE, WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT) => {
            Event::Disconnected(true)
        }
        (WM_WTSSESSION_CHANGE, WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT) => {
            Event::Disconnected(false)
        }
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => Event::Suspend(true),
        (
            WM_POWERBROADCAST,
            PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND | PBT_APMRESUMECRITICAL,
        ) => Event::Suspend(false),
        (WM_POWERBROADCAST, PBT_APMPOWERSTATUSCHANGE) => Event::Power,
        (WM_POWERBROADCAST, PBT_POWERSETTINGCHANGE) if l != 0 => {
            let change = &*(l as *const POWERBROADCAST_SETTING);
            if change.DataLength != 4
                || change.PowerSetting.data1 != GUID_SESSION_DISPLAY_STATUS.data1
            {
                return;
            }
            Event::DisplayOff(change.Data[0] == 0)
        }
        (WM_DISPLAYCHANGE, _) => Event::Next,
        (WM_DESTROY, _) => Event::Quit,
        _ => return,
    };
    let _ = tx.send(event);
}

pub struct Wallpaper {
    hwnd: HWND,
    effect: Arc<AtomicU8>,
    pause_fullscreen: bool,
    power: HPOWERNOTIFY,
    thread: Option<JoinHandle<()>>,
    reports: Option<Receiver<Status>>,
    pub status: Status,
}
impl Wallpaper {
    pub fn new(hwnd: HWND, pause_fullscreen: bool) -> Self {
        Self {
            hwnd,
            effect: Arc::new(AtomicU8::new(2)),
            pause_fullscreen,
            power: 0,
            thread: None,
            reports: None,
            status: Status::Starting,
        }
    }
    // An effect change must not rescan the album, advance the cursor or wake
    // a paused slideshow. The worker reads it on the next change.
    pub fn set_effect(&self, effect: u8, animations: bool) {
        self.effect
            .store(if animations { effect } else { 2 }, Ordering::Relaxed);
    }
    pub fn set_pause_fullscreen(&mut self, enabled: bool) {
        self.pause_fullscreen = enabled;
        // Wake even a one-hour wait when the user enables detection.
        if let Some(tx) = EVENTS.get() {
            let _ = tx.send(Event::AutoPause(enabled));
        }
    }
    pub fn configure(&mut self, cfg: Option<&Settings>) {
        if cfg.is_some() && self.thread.is_none() {
            let (sender, inbox) = mpsc::channel();
            let (reports, receiver) = mpsc::channel();
            let _ = EVENTS.set(sender);
            self.reports = Some(receiver);
            let handle = self.hwnd as usize;
            let effect = self.effect.clone();
            let pause_fullscreen = self.pause_fullscreen;
            self.thread = Some(thread::spawn(move || {
                run(inbox, &effect, pause_fullscreen, handle, |status| {
                    if reports.send(status).is_ok() {
                        unsafe {
                            PostMessageW(handle as HWND, STATUS, 0, 0);
                        }
                    }
                })
            }));
            unsafe {
                if WTSRegisterSessionNotification(self.hwnd, NOTIFY_FOR_THIS_SESSION) == 0 {
                    log("Рабочий стол • события WTS недоступны, проверка перед каждым кадром");
                }
                self.power =
                    RegisterPowerSettingNotification(self.hwnd, &GUID_SESSION_DISPLAY_STATUS, 0);
                if self.power == 0 {
                    log("Рабочий стол • события дисплея недоступны");
                }
            }
        }
        if let Some(tx) = EVENTS.get() {
            self.status = Status::Starting;
            let _ = tx.send(Event::Configure(cfg.map(|v| Box::new(v.clone()))));
        }
    }
    pub fn timing(&self, cfg: &Settings) {
        if let Some(tx) = EVENTS.get() {
            let _ = tx.send(Event::Timing(cfg.ac, cfg.battery));
        }
    }
    pub fn probe(&self) {
        if let Some(tx) = EVENTS.get() {
            let _ = tx.send(Event::Probe);
        }
    }
    pub fn next(&self) {
        if let Some(tx) = EVENTS.get() {
            let _ = tx.send(Event::Next);
        }
    }
    pub fn receive(&mut self) {
        if let Some(status) = self.reports.as_ref().and_then(|r| r.try_iter().last()) {
            self.status = status;
        }
    }
    pub fn disconnect(&mut self) {
        if self.thread.is_some() {
            unsafe {
                WTSUnRegisterSessionNotification(self.hwnd);
                if self.power != 0 {
                    UnregisterPowerSettingNotification(self.power);
                }
            }
        }
    }
}
impl Drop for Wallpaper {
    fn drop(&mut self) {
        if let Some(tx) = EVENTS.get() {
            let _ = tx.send(Event::Quit);
        }
        // Only join after destroying the UI window. Windows broadcasts a
        // settings change to top-level windows during wallpaper replacement.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Position {
    cursor: Cursor,
    second: bool,
}

pub(crate) fn active_desktop() -> bool {
    if let Ok(locked) = worker::locked() {
        return !locked;
    }
    // On systems without WTS support, compare only the names of our own
    // desktop and the active desktop. A failed query always pauses playback.
    unsafe fn name(desk: HDESK) -> Option<Vec<u16>> {
        let mut buf = vec![0u16; 256];
        let mut bytes = 0;
        if desk.is_null()
            || GetUserObjectInformationW(
                desk,
                UOI_NAME,
                buf.as_mut_ptr().cast(),
                (buf.len() * 2) as u32,
                &mut bytes,
            ) == 0
            || bytes <= 2
        {
            return None;
        }
        buf.truncate(bytes as usize / 2);
        Some(buf)
    }
    unsafe {
        let input = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if input.is_null() {
            return false;
        }
        let active = name(input);
        CloseDesktop(input);
        active.is_some() && active == name(GetThreadDesktop(GetCurrentThreadId()))
    }
}

struct Prepared {
    jpeg: Vec<u8>,
    sample: Option<image::RgbImage>,
    size: (u32, u32),
}
fn jpeg(image: &image::RgbImage, quality: u8) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality).encode_image(image)?;
    Ok(bytes)
}
fn prepare(photo: &Photo, cfg: &Settings, multiple: bool) -> Result<Prepared> {
    ensure!(local(&photo.path), "Файл недоступен");
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let image = render(&photo.path, width as u32, height as u32, cfg)?;
    Ok(Prepared {
        jpeg: jpeg(&image, 91)?,
        sample: multiple.then(|| sample(&image)),
        size: image.dimensions(),
    })
}

fn stage(bytes: &[u8], slot: usize) -> Result<()> {
    let temp = data("desktop.tmp");
    fs::write(&temp, bytes)?;
    fs::rename(&temp, data(SLOTS[slot]))?;
    Ok(())
}

fn spi(slot: usize) -> Result<()> {
    let mut path: Vec<u16> = data(SLOTS[slot])
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    unsafe {
        if SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            path.as_mut_ptr().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        ) == 0
        {
            return Err(std::io::Error::last_os_error()).context("Windows не приняла обои");
        }
    }
    Ok(())
}

// A single backend decision covers the whole transition, including both
// images of a blur. A diagnostic run never changes this decision.
trait Shell {
    fn new() -> Result<Self>
    where
        Self: Sized;
    fn prepare(&mut self, count: usize, old: usize) -> Result<()>;
    fn show(&mut self, target: usize) -> Result<&'static str>;
    fn still(&self, slot: usize) -> Result<()>;
    fn stop(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    Slideshow,
    // SetSlideshow succeeded but AdvanceSlideshow is unavailable. Prime the
    // slideshow with the current image, pin it, then submit the new file(s).
    Prepared,
    Direct,
}

struct Engine<D> {
    desktop: Option<D>,
    retry_setup: Instant,
    advance_unsupported: bool,
    previous: Option<image::RgbImage>,
}

impl<D: Shell> Engine<D> {
    fn new() -> Self {
        Self {
            desktop: None,
            retry_setup: Instant::now(),
            advance_unsupported: false,
            previous: None,
        }
    }
    fn stop(&mut self) {
        if let Some(d) = self.desktop.as_mut() {
            d.stop();
        }
    }
    fn prepare(&mut self, old: usize, effect: Effect) -> Result<()> {
        let desktop = match &mut self.desktop {
            Some(d) => d,
            None => self.desktop.insert(D::new()?),
        };
        let count = if effect == Effect::Blur { 3 } else { 2 };
        desktop.prepare(count, old)
    }
    fn begin(&mut self, old: usize, effect: Effect) -> Route {
        if effect == Effect::Cut {
            self.stop();
            return Route::Direct;
        }
        if Instant::now() < self.retry_setup {
            return Route::Direct;
        }
        if let Err(e) = self.prepare(old, effect) {
            // Only a setup failure warrants skipping setup on the next tick.
            // If just AdvanceSlideshow fails, setup still works.
            log(&format!("Рабочий стол • резервный режим • {e:#}"));
            self.stop();
            self.retry_setup = Instant::now() + RETRY;
            return Route::Direct;
        }
        if self.advance_unsupported {
            self.stop();
            Route::Prepared
        } else {
            Route::Slideshow
        }
    }
    fn show(&mut self, slot: usize, route: &mut Route, effect: Effect) -> Result<&'static str> {
        if *route == Route::Slideshow {
            let desktop = self.desktop.as_mut().context("Слайд-шоу не запущено")?;
            match desktop.show(slot) {
                Ok(method) => return Ok(method),
                Err(e) => {
                    if e.downcast_ref::<windows::core::Error>()
                        .is_some_and(|err| err.code() == windows::Win32::Foundation::E_NOTIMPL)
                    {
                        self.advance_unsupported = true;
                    }
                    log(&format!("Рабочий стол • режим совместимости • {e:#}"));
                    desktop.stop();
                    *route = Route::Prepared;
                }
            }
        }
        if effect != Effect::Cut {
            if let Some(d) = &self.desktop {
                match d.still(slot) {
                    Ok(()) => return Ok("SetWallpaper"),
                    Err(e) => {
                        log(&format!("Рабочий стол • {e:#}"));
                        self.desktop = None;
                        self.advance_unsupported = false;
                        *route = Route::Direct;
                    }
                }
            }
        }
        spi(slot)?;
        Ok("SPI")
    }
    fn restore(&mut self, old: usize) {
        self.stop();
        if let Err(e) = spi(old) {
            log(&format!("Рабочий стол • возврат фото • {e:#}"));
        }
    }
}

#[derive(Default)]
struct Trial {
    effect: Option<Effect>,
}
impl Trial {
    fn begin(&mut self) {
        self.effect = Some(Effect::Fade);
        log("Тест • Плавно и Размытие • скройте окна, оставьте рабочий стол открытым");
    }
    fn finish(&mut self, hwnd: usize, reason: &str) {
        if self.effect.take().is_some() {
            log(&format!("Тест • {reason}"));
            unsafe {
                PostMessageW(hwnd as HWND, PROBED, 0, 0);
            }
        }
    }
}

#[derive(Default)]
struct Player {
    cfg: Option<Box<Settings>>,
    pause: Pause,
    photos: Vec<Photo>,
    order: std::vec::IntoIter<usize>,
    errors: usize,
    low: bool,
}

impl Player {
    fn update(&mut self, event: Event) {
        match event {
            Event::Configure(cfg) => {
                self.cfg = cfg;
                self.photos = Vec::new();
                self.order = Vec::new().into_iter();
                self.errors = 0;
                self.low = false;
            }
            Event::Timing(ac, battery) => {
                if let Some(cfg) = &mut self.cfg {
                    cfg.ac = ac;
                    cfg.battery = battery;
                }
            }
            Event::Lock(v) => self.pause.locked = v,
            Event::Disconnected(v) => self.pause.disconnected = v,
            Event::DisplayOff(v) => self.pause.display_off = v,
            Event::Suspend(v) => self.pause.suspended = v,
            Event::Next => self.low = false,
            Event::Probe => {}
            Event::Power | Event::AutoPause(_) | Event::Quit => {}
        }
    }
}

// None means there is no timer. Changes invalidate an in-flight decode before
// it can touch the wallpaper or advance the saved queue.
fn run(
    rx: Receiver<Event>,
    effect: &AtomicU8,
    mut pause_fullscreen: bool,
    hwnd: usize,
    report: impl Fn(Status),
) {
    let mut position: Position = fs::read(data("desktop-cursor.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut player = Player::default();
    let mut engine = Engine::<native::Desktop>::new();
    let mut trial = Trial::default();
    let mut wait = None;
    let mut pending = None;
    let mut last_status = None;
    let mut status = |s| {
        if last_status != Some(s) {
            match s {
                Status::Fullscreen => log("Рабочий стол • пауза • полноэкранное приложение"),
                Status::Playing if last_status == Some(Status::Fullscreen) => {
                    log("Рабочий стол • показ продолжен после выхода из полного экрана")
                }
                Status::Paused => {
                    log("Рабочий стол • пауза до возвращения к активному сеансу и дисплею")
                }
                Status::LowBattery => log("Рабочий стол • экономия при низком заряде"),
                Status::Empty => log("Рабочий стол • нет доступных фотографий"),
                _ => {}
            }
            last_status = Some(s);
            report(s);
        }
    };
    loop {
        let event = if pending.is_some() {
            pending.take()
        } else if let Some(delay) = wait {
            let mut timer = fullscreen::Countdown::new(delay);
            loop {
                // Keep the longer retry sleep when already idle for another reason.
                let watch = !player.low && !player.photos.is_empty() && pause_fullscreen;
                let started = Instant::now();
                match rx.recv_timeout(timer.timeout(watch)) {
                    Ok(Event::AutoPause(enabled)) => pause_fullscreen = enabled,
                    Ok(e) => break Some(e),
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                let was_frozen = timer.frozen;
                timer.tick(
                    started.elapsed(),
                    !player.low && pause_fullscreen && fullscreen::active(),
                );
                if timer.frozen {
                    if !was_frozen {
                        engine.stop();
                        trial.finish(hwnd, "пауза, полноэкранное приложение");
                        status(Status::Fullscreen);
                    }
                    continue;
                }
                if was_frozen && !timer.remaining.is_zero() {
                    status(Status::Playing);
                }
                if timer.remaining.is_zero() {
                    // If a preference change interrupts the decode, retry this frame.
                    wait = Some(Duration::ZERO);
                    break None;
                }
            }
        } else {
            rx.recv().ok()
        };
        if let Some(event) = event {
            // An interval edit restarts the countdown without advancing the queue.
            let mut timing_only = true;
            let mut policy_only = true;
            for event in std::iter::once(event).chain(rx.try_iter()) {
                if let Event::AutoPause(enabled) = event {
                    pause_fullscreen = enabled;
                    continue;
                }
                policy_only = false;
                timing_only &= matches!(event, Event::Timing(..));
                if matches!(event, Event::Quit) {
                    return;
                }
                if matches!(event, Event::Probe) {
                    trial.begin();
                } else if !matches!(event, Event::Power) {
                    trial.finish(hwnd, "прерван изменением режима");
                }
                if matches!(event, Event::Configure(_)) {
                    engine.stop();
                    engine.previous = None;
                    status(Status::Starting);
                }
                player.update(event);
            }
            if policy_only {
                continue;
            }
            wait = if player.cfg.is_none() {
                engine.stop();
                engine.previous = None;
                trial.finish(hwnd, "включите показ на рабочем столе");
                None
            } else if player.pause.active() {
                engine.stop();
                trial.finish(hwnd, "сеанс приостановлен");
                status(Status::Paused);
                None
            } else if timing_only && player.photos.len() > 1 && !player.low && player.errors == 0 {
                let source = if on_battery() {
                    Supply::Battery
                } else {
                    Supply::Mains
                };
                player
                    .cfg
                    .as_ref()
                    .map(|cfg| Duration::from_secs(cfg.interval(source)))
            } else {
                Some(SETTLE)
            };
            continue;
        }
        let Some(cfg) = &player.cfg else { return };
        if !active_desktop() {
            engine.stop();
            trial.finish(hwnd, "рабочий стол недоступен");
            status(Status::Paused);
            wait = Some(Duration::from_secs(10));
            continue;
        }
        let mut power = unsafe { std::mem::zeroed() };
        let battery = unsafe { GetSystemPowerStatus(&mut power) } != 0 && power.ACLineStatus == 0;
        let supply = if battery {
            Supply::Battery
        } else {
            Supply::Mains
        };
        if player.low && cfg.save_power && battery && power.BatteryLifePercent <= 15 {
            engine.stop();
            trial.finish(hwnd, "низкий заряд");
            status(Status::LowBattery);
            wait = Some(RETRY);
            continue;
        }
        player.low = false;
        let blocked = || pause_fullscreen && fullscreen::active();
        let start = Instant::now();
        if player.order.len() == 0 {
            if blocked() {
                continue;
            }
            player.photos = scan(cfg);
            player.photos.retain(|p| !cfg.exclude.contains(&p.path));
            player.order = position
                .cursor
                .order(&player.photos, cfg.random)
                .into_iter();
        }
        if player.photos.len() < 2 {
            trial.finish(hwnd, "добавьте хотя бы два фото");
            engine.stop();
        }
        let Some(&index) = player.order.as_slice().first() else {
            engine.stop();
            trial.finish(hwnd, "добавьте хотя бы два фото");
            status(Status::Empty);
            wait = Some(RETRY);
            continue;
        };
        let photo = &player.photos[index];
        if blocked() {
            continue;
        }
        let encoded = prepare(photo, cfg, player.photos.len() > 1);
        if let Ok(e) = rx.try_recv() {
            pending = Some(e);
            continue;
        }
        if !active_desktop() || blocked() {
            continue;
        }
        let requested = trial
            .effect
            .unwrap_or_else(|| Effect::selected(effect.load(Ordering::Relaxed), true));
        let mut selected = Effect::Cut;
        let old = position.second as usize;
        let target = 1 - old;
        let result = encoded.and_then(|frame| {
            stage(&frame.jpeg, target)?;
            if let (Some(before), Some(after)) = (&engine.previous, &frame.sample) {
                if before.dimensions() == after.dimensions() {
                    selected = requested;
                    if selected == Effect::Blur {
                        let middle = midpoint(before, after, frame.size)
                            .context("Размер кадра изменился")?;
                        stage(&jpeg(&middle, 80)?, SOFT)?;
                    }
                }
            }
            if let Ok(event) = rx.try_recv() {
                pending = Some(event);
                return Ok(None);
            }
            if !active_desktop() || blocked() {
                return Ok(None);
            }
            let testing = trial.effect.is_some() && selected != Effect::Cut;
            let observer = testing.then(probe::Probe::start);
            let mut route = engine.begin(old, selected);
            if let Ok(event) = rx.try_recv() {
                engine.stop();
                pending = Some(event);
                return Ok(None);
            }
            if !active_desktop() || blocked() {
                engine.stop();
                return Ok(None);
            }
            let mut via = String::new();
            if selected == Effect::Blur {
                let method = match engine.show(SOFT, &mut route, selected) {
                    Ok(method) => method,
                    Err(e) => {
                        engine.restore(old);
                        return Err(e);
                    }
                };
                via = format!("{method} → ");
                // A real wallpaper is visible during the middle of the blur.
                // On cancellation always leave a sharp image on the desktop.
                if let Ok(event) = rx.recv_timeout(Duration::from_millis(550)) {
                    engine.restore(old);
                    pending = Some(event);
                    return Ok(None);
                }
            }
            if let Ok(event) = rx.try_recv() {
                if selected == Effect::Blur {
                    engine.restore(old);
                } else {
                    engine.stop();
                }
                pending = Some(event);
                return Ok(None);
            }
            if !active_desktop() || blocked() {
                if selected == Effect::Blur {
                    engine.restore(old);
                } else {
                    engine.stop();
                }
                return Ok(None);
            }
            match engine.show(target, &mut route, selected) {
                Ok(method) => via.push_str(method),
                Err(e) => {
                    engine.restore(old);
                    return Err(e);
                }
            }
            if route == Route::Prepared {
                via.insert_str(0, "совместимость • ");
            }
            engine.previous = frame.sample;
            Ok(Some((via, observer)))
        });
        match result {
            Ok(None) => {
                if pending.is_none() {
                    engine.stop();
                }
                continue;
            }
            Ok(Some((method, observer))) => {
                player.errors = 0;
                position.second = !position.second;
                status(Status::Playing);
                log(&format!(
                    "Рабочий стол • кадр {} из {} • {} с • {} • {method}",
                    index + 1,
                    player.photos.len(),
                    cfg.interval(supply),
                    selected.label()
                ));
                if let Some(observer) = observer {
                    if let Ok(event) = rx.recv_timeout(Duration::from_millis(1400)) {
                        pending = Some(event);
                    }
                    observer.finish(selected.label());
                    if selected == Effect::Fade {
                        trial.effect = Some(Effect::Blur);
                    } else {
                        trial.finish(hwnd, "завершён • возвращены выбранные настройки");
                    }
                }
            }
            Err(e) => {
                trial.finish(hwnd, "остановлен из-за ошибки");
                player.errors += 1;
                status(Status::Error);
                log(&format!("Рабочий стол • ошибка смены фото • {e:#}"));
            }
        }

        player.order.next();
        position.cursor.advance(&photo.path);
        if let Err(e) = save("desktop-cursor.json", &position) {
            log(&format!("Рабочий стол • ошибка сохранения очереди • {e:#}"));
        }
        wait = match next_frame(
            cfg,
            supply,
            power.BatteryLifePercent,
            player.photos.len(),
            player.errors,
            start.elapsed(),
        ) {
            Next::Wait(delay) if trial.effect.is_some() => {
                Some(delay.min(Duration::from_millis(850)))
            }
            Next::Wait(delay) => Some(delay),
            Next::LowBattery => {
                player.low = true;
                engine.stop();
                trial.finish(hwnd, "низкий заряд");
                status(Status::LowBattery);
                Some(RETRY)
            }
            Next::OnlyPhoto if player.errors == 0 => {
                status(Status::Single);
                None
            }
            Next::OnlyPhoto | Next::TooManyErrors => {
                engine.stop();
                player.errors = 0;
                Some(RETRY)
            }
        };
    }
}
