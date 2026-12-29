//! Desktop slideshow. The short-lived animation is a child of the wallpaper
//! surface, below Explorer icons. Never draw above application windows.
mod layer;
use crate::{win::*, worker};
use anyhow::{ensure, Context, Result};
use quietframe::transition::{Effect, Frame, Sequence};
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
const SETTLE: Duration = Duration::from_millis(350);
const RETRY: Duration = Duration::from_secs(60);
const SLOTS: [&str; 2] = ["desktop-a.jpg", "desktop-b.jpg"];

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Starting,
    Playing,
    Paused,
    LowBattery,
    Single,
    Empty,
    Error,
}
enum Event {
    Configure(Option<Box<Settings>>),
    Timing(u64, u64),
    Lock(bool),
    Disconnected(bool),
    DisplayOff(bool),
    Suspend(bool),
    Power,
    Next,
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
    power: HPOWERNOTIFY,
    thread: Option<JoinHandle<()>>,
    reports: Option<Receiver<Status>>,
    pub status: Status,
}
impl Wallpaper {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            effect: Arc::new(AtomicU8::new(2)),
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
    pub fn configure(&mut self, cfg: Option<&Settings>) {
        if cfg.is_some() && self.thread.is_none() {
            let (sender, inbox) = mpsc::channel();
            let (reports, receiver) = mpsc::channel();
            let _ = EVENTS.set(sender);
            self.reports = Some(receiver);
            let handle = self.hwnd as usize;
            let effect = self.effect.clone();
            self.thread = Some(thread::spawn(move || {
                run(inbox, &effect, |status| {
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

fn prepare(photo: &Photo, cfg: &Settings, multiple: bool) -> Result<(Vec<u8>, Option<Frame>)> {
    ensure!(local(&photo.path), "Файл недоступен");
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let image = render(&photo.path, width as u32, height as u32, cfg)?;
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 91).encode_image(&image)?;
    Ok((bytes, multiple.then(|| Frame::from_rgb(&image))))
}

// Keep the previous file intact until Windows has accepted its replacement.
fn publish(bytes: &[u8], second: bool) -> Result<()> {
    let dest = data(SLOTS[second as usize]);
    let temp = data("desktop.tmp");
    fs::write(&temp, bytes)?;
    fs::rename(&temp, &dest)?;
    let mut path: Vec<u16> = dest.as_os_str().encode_wide().chain([0]).collect();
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
            Event::Power | Event::Quit => {}
        }
    }
}

#[derive(Debug, PartialEq)]
enum Playback {
    Complete,
    Changed,
    Unavailable,
}
fn animate(
    layer: &layer::Layer,
    frames: &mut Sequence,
    rx: &Receiver<Event>,
    effect: &AtomicU8,
    selected: Effect,
) -> Result<Playback, Event> {
    let start = Instant::now();
    let period = Duration::from_millis(if on_battery() { 50 } else { 33 });
    loop {
        if let Ok(e) = rx.try_recv() {
            return Err(e);
        }
        if Effect::selected(effect.load(Ordering::Relaxed), true) != selected {
            return Ok(Playback::Changed);
        }
        let tick = Instant::now();
        let elapsed = tick.duration_since(start);
        if !layer.present(frames.at(elapsed)) {
            return Ok(Playback::Unavailable);
        }
        if elapsed >= frames.duration {
            return Ok(Playback::Complete);
        }
        if let Ok(e) = rx.recv_timeout(period.saturating_sub(tick.elapsed())) {
            return Err(e);
        }
    }
}

// None means there is no timer. Changes invalidate an in-flight decode before
// it can touch the wallpaper or advance the saved queue.
fn run(rx: Receiver<Event>, effect: &AtomicU8, report: impl Fn(Status)) {
    let mut position: Position = fs::read(data("desktop-cursor.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut player = Player::default();
    let mut previous: Option<Frame> = None;
    let mut try_after = Instant::now();
    let mut wait = None;
    let mut pending = None;
    let mut last_status = None;
    let mut status = |s| {
        if last_status != Some(s) {
            match s {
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
            match rx.recv_timeout(delay) {
                Ok(e) => Some(e),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            }
        } else {
            rx.recv().ok()
        };
        if let Some(event) = event {
            // An interval edit restarts the countdown without advancing the queue.
            let mut timing_only = true;
            for event in std::iter::once(event).chain(rx.try_iter()) {
                timing_only &= matches!(event, Event::Timing(..));
                if matches!(event, Event::Quit) {
                    return;
                }
                if matches!(event, Event::Configure(_)) {
                    status(Status::Starting);
                }
                player.update(event);
            }
            wait = if player.cfg.is_none() {
                previous = None;
                None
            } else if player.pause.active() {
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
            status(Status::LowBattery);
            wait = Some(RETRY);
            continue;
        }
        player.low = false;
        let start = Instant::now();
        if player.order.len() == 0 {
            player.photos = scan(cfg);
            player.photos.retain(|p| !cfg.exclude.contains(&p.path));
            player.order = position
                .cursor
                .order(&player.photos, cfg.random)
                .into_iter();
        }
        let Some(&index) = player.order.as_slice().first() else {
            status(Status::Empty);
            wait = Some(RETRY);
            continue;
        };
        let photo = &player.photos[index];
        let encoded = prepare(photo, cfg, player.photos.len() > 1);
        if let Ok(e) = rx.try_recv() {
            pending = Some(e);
            continue;
        }
        if !active_desktop() {
            status(Status::Paused);
            wait = Some(Duration::from_secs(10));
            continue;
        }
        let selected = Effect::selected(effect.load(Ordering::Relaxed), true);
        let mut cover = None;
        if selected != Effect::Cut && Instant::now() >= try_after {
            if let (Some(old), Ok((_, Some(new)))) = (&previous, &encoded) {
                if let Some(mut frames) = Sequence::new(old, new, selected) {
                    if let Ok(e) = rx.try_recv() {
                        pending = Some(e);
                        continue;
                    }
                    if !active_desktop() {
                        status(Status::Paused);
                        wait = Some(Duration::from_secs(10));
                        continue;
                    }
                    let mut unavailable = true;
                    if let Some(layer) = layer::Layer::attach() {
                        match animate(&layer, &mut frames, &rx, effect, selected) {
                            Ok(Playback::Complete) => {
                                cover = Some(layer);
                                unavailable = false;
                            }
                            Ok(Playback::Changed) => unavailable = false,
                            Ok(Playback::Unavailable) => {}
                            Err(e) => {
                                pending = Some(e);
                                continue;
                            }
                        }
                    }
                    if unavailable {
                        // An alternative shell or a restarting Explorer may lack
                        // a background surface. Keep static wallpaper working.
                        log("Рабочий стол • слой переходов недоступен, обычная смена обоев");
                        try_after = Instant::now() + RETRY;
                    }
                }
            }
        }
        if let Ok(e) = rx.try_recv() {
            pending = Some(e);
            continue;
        }
        if !active_desktop() {
            status(Status::Paused);
            wait = Some(Duration::from_secs(10));
            continue;
        }
        match encoded.and_then(|(bytes, frame)| {
            publish(&bytes, !position.second)?;
            previous = frame;
            Ok(())
        }) {
            Ok(()) => {
                player.errors = 0;
                position.second = !position.second;
                status(Status::Playing);
                if let (Some(layer), Some(frame)) = (cover.as_ref(), previous.as_ref()) {
                    // Hold the exact end frame during the shell's own refresh.
                    // Keep servicing the window queue and stop immediately on pause.
                    let until = Instant::now() + Duration::from_millis(550);
                    if layer.present(frame) {
                        while Instant::now() < until && layer.pump() {
                            if let Ok(e) = rx.try_recv() {
                                pending = Some(e);
                                break;
                            }
                            thread::sleep(Duration::from_millis(16));
                        }
                    }
                }
                log(&format!(
                    "Рабочий стол • кадр {} из {} • {} с{}{}",
                    index + 1,
                    player.photos.len(),
                    cfg.interval(supply),
                    match (cover.is_some(), selected) {
                        (true, Effect::Blur) => " • Размытие",
                        (true, Effect::Fade) => " • Плавно",
                        _ => "",
                    },
                    cover
                        .as_ref()
                        .map(|layer| {
                            let (w, h) = layer.size();
                            format!(
                                " • ULW {} {w}×{h} • отправлено кадров {}",
                                layer.layout(),
                                layer.submitted()
                            )
                        })
                        .unwrap_or_default()
                ));
            }
            Err(e) => {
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
            Next::Wait(delay) => Some(delay),
            Next::LowBattery => {
                player.low = true;
                status(Status::LowBattery);
                Some(RETRY)
            }
            Next::OnlyPhoto if player.errors == 0 => {
                status(Status::Single);
                None
            }
            Next::OnlyPhoto | Next::TooManyErrors => {
                player.errors = 0;
                Some(RETRY)
            }
        };
    }
}
