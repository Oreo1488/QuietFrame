mod draw;
mod media;
mod tray;
mod view;

use crate::{
    wallpaper::{self, Wallpaper},
    win::*,
};
use anyhow::{ensure, Result};
use draw::*;
use media::Media;
use quietframe::catalog::Scanner;
use quietframe::desktop::{DesktopSettings, Profiles, Target};
use quietframe::{
    gallery::Gallery,
    timing::{Supply, MAX_SECONDS, MIN_SECONDS, PRESETS},
    *,
};
use std::{
    cell::RefCell,
    fs,
    path::Path,
    ptr::{null, null_mut},
};
use std::{
    sync::mpsc::{channel, Receiver},
    time::Instant,
};
const READY: u32 = WM_APP + 22;
const INSTALL: u32 = WM_APP + 23;
#[derive(Clone, Copy, PartialEq)]
enum Schedule {
    Checking,
    Enabled,
    Disabled,
    Failed,
}
impl Schedule {
    fn enabled(self) -> Option<bool> {
        match self {
            Self::Enabled => Some(true),
            Self::Disabled => Some(false),
            _ => None,
        }
    }
}

use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Display,
    Power,
    Log,
}
#[derive(Clone, Copy, PartialEq)]
enum Action {
    Arm(Target),
    Select(Target),
    NextPhoto,
    Theme,
    Add,
    Remove,
    Refresh,
    Personalize,
    Shuffle,
    Recursive,
    Home,
    Folder(usize),
    Grid(isize),
    Row(usize),
    Toggle(usize),
    All,
    Move(isize),
    Scroll(isize),
    Thumb(i32, i32),
    Zoom,
    Drawer(Tab),
    Close,
    Mode(usize),
    Dark,
    Blur,
    EditInterval(Supply),
    SetInterval(Supply, u64),
    Economy,
    Journal,
    Clear,
}
struct App {
    profiles: Profiles,
    wallpaper: Wallpaper,
    photos: Vec<Photo>,
    gallery: Gallery,
    tab: Option<Tab>,
    edit: Option<(Supply, String)>,
    schedule: Schedule,
    status: Option<Receiver<Schedule>>,
    scanner: Scanner,
    deferred: bool,
    scanning: bool,
    tray: tray::Tray,
    journal: String,
    buttons: Vec<(R, Action)>,
    hover: Option<Action>,
    drag: Option<(i32, i32)>,
    rows: usize,
    page_size: usize,
    scale: f32,
    fonts: std::rc::Rc<Fonts>,
    media: Media,
    screen: (u32, u32),
}
thread_local! {static UI:RefCell<Option<App>>=const{RefCell::new(None)};}
fn time(v: u64) -> String {
    if v % 60 == 0 {
        format!("{} мин", v / 60)
    } else {
        format!("{v} с")
    }
}
fn name(p: &Path) -> String {
    p.file_name()
        .unwrap_or_else(|| p.as_os_str())
        .to_string_lossy()
        .into()
}
fn screen_size() -> (u32, u32) {
    let (w, h) = unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN).max(1) as u32,
            GetSystemMetrics(SM_CYSCREEN).max(1) as u32,
        )
    };
    let edge = w.max(h);
    if edge <= 1600 {
        (w, h)
    } else {
        ((w * 1600 / edge).max(1), (h * 1600 / edge).max(1))
    }
}
fn title_bar(hwnd: HWND, beige: bool) {
    let p = palette(beige);
    for (prop, value) in [(20, (!beige) as u32), (35, bgr(p.bg)), (36, bgr(p.text))] {
        unsafe {
            DwmSetWindowAttribute(hwnd, prop, (&value as *const u32).cast(), 4);
        }
    }
}
impl App {
    fn rescan(&mut self) {
        self.photos.clear();
        self.gallery.reload(&self.profiles.cfg, &[]);
        self.media.clear();
        self.scanning = true;
        self.scanner.start(&self.profiles.cfg);
    }
    fn select(&mut self, target: Target) -> Result<()> {
        if self.profiles.target != target {
            if self.profiles.needs_copy() {
                save("desktop.json", &self.profiles.desktop())?;
            }
            self.profiles.select(target);
            self.gallery = Gallery::default();
            self.edit = None;
            self.rescan();
        }
        Ok(())
    }
    fn publish_settings(&mut self, theme: bool) -> Result<()> {
        if theme || self.profiles.target == Target::Lock {
            save("config.json", self.profiles.settings(Target::Lock))?;
        } else {
            save("desktop.json", &self.profiles.desktop())?;
            if self.profiles.enabled {
                self.wallpaper.configure(Some(&self.profiles.cfg));
            }
        }
        Ok(())
    }
    fn toggle_desktop(&mut self, h: HWND) -> Result<()> {
        let enable = !self.profiles.enabled;
        if enable {
            ensure!(
                self.profiles.target == Target::Desktop && !self.scanning,
                "Дождитесь окончания поиска фотографий."
            );
            ensure!(
                self.gallery.albums.iter().any(|a| a.included > 0),
                "Выберите хотя бы одно фото для рабочего стола."
            );
            let prompt = concat!(
                "Включить слайд-шоу на рабочем столе?\n\n",
                "QuietFrame заменит текущий фон на всех мониторах. ",
                "После отключения останется последний кадр.\n\n",
                "Показ работает, пока приложение открыто или свёрнуто в трей. ",
                "Для запуска при входе включите эту опцию в меню значка."
            );
            if unsafe {
                MessageBoxW(
                    h,
                    wide(prompt).as_ptr(),
                    wide("QuietFrame • Рабочий стол").as_ptr(),
                    MB_YESNO | MB_ICONINFORMATION,
                )
            } != IDYES
            {
                return Ok(());
            }
        }
        let mut cfg = self.profiles.desktop();
        cfg.enabled = enable;
        save("desktop.json", &cfg)?;
        self.profiles.enabled = enable;
        self.wallpaper.configure(enable.then_some(&cfg.photos));
        log(if enable {
            "Рабочий стол • показ включён"
        } else {
            "Рабочий стол • показ отключён"
        });
        Ok(())
    }
    fn check_schedule(&mut self, h: HWND, first_paint: Option<u64>) {
        let (tx, rx) = channel();
        self.schedule = Schedule::Checking;
        self.status = Some(rx);
        let handle = h as usize;
        std::thread::spawn(move || {
            if let Some(ms) = first_paint {
                log(&format!("Запуск • до первой отрисовки окна {ms} мс"));
            }
            let start = Instant::now();
            let result = match registered() {
                Ok(true) => Schedule::Enabled,
                Ok(false) => Schedule::Disabled,
                Err(e) => {
                    log(&format!("Проверка автозапуска не удалась • {e:#}"));
                    Schedule::Failed
                }
            };
            let elapsed = start.elapsed().as_millis();
            if tx.send(result).is_ok() {
                unsafe {
                    PostMessageW(handle as HWND, READY, 0, 0);
                }
            }
            log(&format!("Проверка Планировщика • {elapsed} мс"));
        });
    }
    fn receive(&mut self) {
        self.wallpaper.receive();
        if let Some(state) = self.status.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.schedule = state;
            self.status = None;
        }
        if let Some(catalog) = self.scanner.take_latest() {
            self.photos = catalog.photos;
            self.gallery.albums = catalog.albums;
            self.scanning = false;
            log(&format!(
                "Поиск фотографий • {} мс • папок {}, фото {}",
                catalog.elapsed.as_millis(),
                self.gallery.albums.len(),
                self.photos.len()
            ));
        }
        self.media.receive();
    }
    fn hit(&self, x: i32, y: i32) -> Option<Action> {
        self.buttons
            .iter()
            .rev()
            .find(|(q, _)| q.contains(x, y))
            .map(|v| v.1)
    }
    fn toggle(&mut self, j: usize) {
        if let Some(&i) = self.gallery.files().get(j) {
            let on = self.profiles.cfg.exclude.contains(&self.photos[i].path);
            self.gallery
                .set_included(i, &self.photos, &mut self.profiles.cfg, on);
        }
    }
    fn action(&mut self, h: HWND, a: Action) -> Result<()> {
        use Action::*;
        let changes_config = matches!(
            a,
            Add | Remove
                | Theme
                | Recursive
                | Shuffle
                | Toggle(_)
                | All
                | Mode(_)
                | Dark
                | Blur
                | SetInterval(..)
                | Economy
        );
        let old = changes_config.then(|| self.profiles.cfg.clone());
        match a {
            Select(target) => self.select(target)?,
            NextPhoto => {
                if self.profiles.enabled {
                    self.wallpaper.next();
                }
            }
            Arm(Target::Desktop) => self.toggle_desktop(h)?,
            Arm(Target::Lock) => {
                if self.schedule == Schedule::Failed {
                    self.check_schedule(h, None);
                    return Ok(());
                }
                let Some(armed) = self.schedule.enabled() else {
                    return Ok(());
                };
                if !armed {
                    ensure!(
                        self.profiles.target == Target::Lock && !self.scanning,
                        "Дождитесь окончания поиска фотографий."
                    );
                    ensure!(
                        self.gallery.albums.iter().any(|g| g.included > 0),
                        "Выберите хотя бы одно фото для показа."
                    );
                    let yes = unsafe {
                        MessageBoxW(h,wide("Запускать слайд-шоу при блокировке?\n\nQuietFrame обновит своё задание в Планировщике Windows. Последнее фото останется фоном после отключения. В параметрах Windows выберите «Фото».").as_ptr(),wide("QuietFrame").as_ptr(),MB_YESNO|MB_ICONINFORMATION)
                    };
                    if yes != IDYES {
                        return Ok(());
                    }
                    save("config.json", &self.profiles.cfg)?;
                }
                register(!armed)?;
                self.schedule = if armed {
                    Schedule::Disabled
                } else {
                    Schedule::Enabled
                };
            }
            Theme => {
                self.profiles.theme(!self.profiles.cfg.beige);
                title_bar(h, self.profiles.cfg.beige);
            }
            Add => {
                if let Some(path) = pick(h)? {
                    if let Some(i) = self.profiles.cfg.folders.iter().position(|p| p == &path) {
                        self.gallery.open(Some(i));
                    } else {
                        self.profiles.cfg.folders.push(path);
                        self.rescan();
                        self.gallery.open(Some(self.profiles.cfg.folders.len() - 1));
                    }
                    self.tab = None;
                    unsafe {
                        KillTimer(h, 1);
                    }
                }
            }
            Remove => {
                if let Some(f) = self.gallery.folder {
                    let prompt = format!(
                        "Убрать папку «{}» из показа?\n\nФайлы останутся на диске.",
                        name(&self.profiles.cfg.folders[f])
                    );
                    if unsafe {
                        MessageBoxW(
                            h,
                            wide(&prompt).as_ptr(),
                            wide("QuietFrame").as_ptr(),
                            MB_YESNO | MB_ICONQUESTION,
                        )
                    } == IDYES
                    {
                        let dir = self.profiles.cfg.folders.remove(f);
                        self.profiles.cfg.exclude.retain(|p| {
                            !p.starts_with(&dir)
                                || self
                                    .profiles
                                    .cfg
                                    .folders
                                    .iter()
                                    .any(|root| p.starts_with(root))
                        });
                        self.gallery.open(None);
                        self.rescan();
                    }
                }
            }
            Refresh => {
                self.rescan();
                if self.profiles.target == Target::Desktop && self.profiles.enabled {
                    self.wallpaper.configure(Some(&self.profiles.cfg));
                }
            }
            Personalize => open(if self.profiles.target == Target::Desktop {
                "ms-settings:personalization-background"
            } else {
                "ms-settings:lockscreen"
            }),
            Recursive => {
                self.profiles.cfg.recursive = !self.profiles.cfg.recursive;
                self.rescan();
            }
            Shuffle => self.profiles.cfg.random = !self.profiles.cfg.random,
            Folder(i) => self.gallery.open(Some(i)),
            Home => {
                if let Some(f) = self.gallery.folder {
                    self.gallery.page = f / self.page_size.max(1);
                }
                self.gallery.open(None);
            }
            Grid(d) => self.gallery.page = self.gallery.page.saturating_add_signed(d),
            Row(i) => {
                if i < self.gallery.files().len() {
                    self.gallery.selected = i
                }
            }
            Toggle(i) => self.toggle(i),
            All => {
                if let Some(f) = self.gallery.folder {
                    let on = self.gallery.albums[f].included < self.gallery.files().len();
                    for idx in self.gallery.files().to_vec() {
                        self.gallery
                            .set_included(idx, &self.photos, &mut self.profiles.cfg, on);
                    }
                }
            }
            Move(delta) => self.gallery.step(delta, self.rows),
            Scroll(delta) => self.gallery.offset = self.gallery.offset.saturating_add_signed(delta),
            Thumb(..) => {}
            Zoom => {
                if self.gallery.current().is_some() {
                    self.gallery.expanded = !self.gallery.expanded;
                    self.gallery.reveal(self.rows);
                }
            }
            Drawer(t) => {
                self.tab = if self.tab == Some(t) { None } else { Some(t) };
                if self.tab == Some(Tab::Log) {
                    unsafe {
                        SetTimer(h, 1, 3000, None);
                    }
                } else {
                    unsafe {
                        KillTimer(h, 1);
                    }
                }
                self.gallery.reveal(self.rows);
            }
            Close => {
                self.tab = None;
                unsafe {
                    KillTimer(h, 1);
                }
            }
            Mode(m) => self.profiles.cfg.mode = m,
            Dark => self.profiles.cfg.dark = (self.profiles.cfg.dark.min(80) + 10) % 90,
            Blur => {
                self.profiles.cfg.blur = if self.profiles.cfg.blur >= 18 {
                    3
                } else {
                    self.profiles.cfg.blur + 3
                }
            }
            EditInterval(source) => self.edit = Some((source, String::new())),
            SetInterval(source, seconds) => {
                ensure!(
                    (MIN_SECONDS..=MAX_SECONDS).contains(&seconds),
                    "Введите интервал от 5 до 3600 секунд."
                );
                self.profiles.cfg.set_interval(source, seconds);
                self.edit = None;
            }
            Economy => self.profiles.cfg.save_power = !self.profiles.cfg.save_power,
            Journal => open(&data("journal.txt").to_string_lossy()),
            Clear => fs::write(data("journal.txt"), "")?,
        }
        if let Some(old) = old {
            if old != self.profiles.cfg {
                if let Err(e) = self.publish_settings(a == Theme) {
                    self.profiles.theme(old.beige);
                    self.profiles.cfg = old;
                    title_bar(h, self.profiles.cfg.beige);
                    self.gallery.open(None);
                    self.rescan();
                    return Err(e);
                }
            }
        }
        if self.tab == Some(Tab::Log) {
            self.journal = fs::read_to_string(data("journal.txt")).unwrap_or_default();
        }
        Ok(())
    }
    fn key(&mut self, key: u16) -> Option<Action> {
        if let Some((s, digits)) = &mut self.edit {
            match key {
                VK_ESCAPE => self.edit = None,
                VK_RETURN => return Some(Action::SetInterval(*s, digits.parse().unwrap_or(0))),
                VK_BACK => {
                    digits.pop();
                }
                VK_0..=VK_9 | VK_NUMPAD0..=VK_NUMPAD9 if digits.len() < 4 => {
                    let digit = if key >= VK_NUMPAD0 {
                        key - VK_NUMPAD0
                    } else {
                        key - VK_0
                    };
                    digits.push((b'0' + digit as u8) as char);
                }
                _ => {}
            }
            return None;
        }
        use Action::*;
        match key {
            VK_ESCAPE if self.gallery.expanded => Some(Zoom),
            VK_ESCAPE if self.tab.is_some() => Some(Close),
            VK_ESCAPE | VK_BACK if self.gallery.folder.is_some() => Some(Home),
            VK_F5 if !self.gallery.expanded => Some(Refresh),
            VK_F6 if self.profiles.enabled => Some(NextPhoto),
            VK_RETURN => Some(Zoom),
            VK_SPACE => Some(Toggle(self.gallery.selected)),
            VK_LEFT | VK_UP => Some(Move(-1)),
            VK_RIGHT | VK_DOWN => Some(Move(1)),
            VK_PRIOR => Some(Move(-(self.rows as isize))),
            VK_NEXT => Some(Move(self.rows as isize)),
            _ => None,
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    wallpaper::notify(m, w, l);
    if m == WM_DESTROY {
        UI.with(|v| {
            if let Ok(mut ui) = v.try_borrow_mut() {
                if let Some(app) = ui.as_mut() {
                    app.wallpaper.disconnect();
                    app.tray.remove()
                }
            }
        });
        PostQuitMessage(0);
        return 0;
    }
    if m == WM_ERASEBKGND {
        return 1;
    }
    if m == tray::CALLBACK {
        // Don't hold a RefCell borrow while a native pop-up runs its own message loop.
        let result = UI.with(|v| {
            let ui = v.try_borrow().ok()?;
            let app = ui.as_ref()?;
            Some((
                app.tray.event(w, l)?,
                app.schedule,
                app.profiles.target,
                app.profiles.enabled,
                app.deferred || app.scanning,
            ))
        });
        match result {
            Some((tray::Event::Open, ..)) => {
                PostMessageW(h, tray::RESTORE, 0, 0);
            }
            Some((tray::Event::Menu(x, y), status, target, enabled, deferred)) => {
                tray::menu(h, x, y, status, target, enabled, deferred)
            }
            None => {}
        }
        return 0;
    }
    if m == WM_COMMAND && l == 0 && w == tray::EXIT {
        DestroyWindow(h);
        return 0;
    }
    let m = if tray::explorer_restarted(m) {
        INSTALL
    } else {
        m
    };
    if m == WM_SYSCOMMAND && w & 0xfff0 != SC_MINIMIZE as usize {
        return DefWindowProcW(h, m, w, l);
    }
    if !matches!(
        m,
        WM_GETMINMAXINFO
            | WM_CLOSE
            | WM_SYSCOMMAND
            | tray::RESTORE
            | WM_COMMAND
            | INSTALL
            | READY
            | WM_PAINT
            | WM_MOUSEMOVE
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_CAPTURECHANGED
            | WM_MOUSEWHEEL
            | WM_KEYDOWN
            | WM_TIMER
            | WM_DISPLAYCHANGE
            | wallpaper::STATUS
            | media::READY
    ) {
        return DefWindowProcW(h, m, w, l);
    }
    UI.with(|cell| {
        let Ok(mut v) = cell.try_borrow_mut() else {
            return DefWindowProcW(h, m, w, l);
        };
        let Some(app) = v.as_mut() else {
            return DefWindowProcW(h, m, w, l);
        };
        let scale = app.scale;
        let logical = |x: i32| (x as f32 / scale) as i32;
        let hit = app.hit(logical(l as i16 as i32), logical((l >> 16) as i16 as i32));
        let mut action = None;
        match m {
            INSTALL => {
                if !app.tray.install() {
                    log("Не удалось добавить значок в область уведомлений");
                    if IsWindowVisible(h) == 0 {
                        PostMessageW(h, tray::RESTORE, 0, 0);
                    }
                }
                return 0;
            }
            WM_CLOSE | WM_SYSCOMMAND => {
                if !app.tray.present {
                    return DefWindowProcW(h, m, w, l);
                }
                KillTimer(h, 1);
                app.drag = None;
                app.edit = None;
                app.hover = None;
                app.gallery.expanded = false;
                app.media.clear();
                ShowWindow(h, SW_HIDE);
                return 0;
            }
            WM_COMMAND if w == tray::TOGGLE && l == 0 => action = Some(Action::Arm(Target::Lock)),
            WM_COMMAND if w == tray::DESKTOP && l == 0 => {
                action = Some(Action::Arm(Target::Desktop))
            }
            WM_COMMAND if w == tray::NEXT && l == 0 => action = Some(Action::NextPhoto),
            WM_COMMAND if w == tray::LOGIN && l == 0 => {
                if let Err(e) = toggle_tray_at_login() {
                    alert(
                        h,
                        &format!("Не удалось изменить запуск значка при входе.\n{e:#}"),
                    );
                }
                app.receive();
            }
            tray::RESTORE | WM_COMMAND => {
                if m == WM_COMMAND
                    && (l != 0
                        || !matches!(
                            w,
                            tray::OPEN | tray::INTERVAL | tray::SHOW_LOCK | tray::SHOW_DESKTOP
                        ))
                {
                    return DefWindowProcW(h, m, w, l);
                }
                if matches!(w, tray::SHOW_LOCK | tray::SHOW_DESKTOP) {
                    let target = if w == tray::SHOW_LOCK {
                        Target::Lock
                    } else {
                        Target::Desktop
                    };
                    app.tab = None;
                    app.gallery.expanded = false;
                    KillTimer(h, 1);
                    if let Err(e) = app.select(target) {
                        alert(h, &format!("{e:#}"))
                    }
                }
                if w == tray::INTERVAL {
                    app.tab = Some(Tab::Power);
                    app.gallery.expanded = false;
                    KillTimer(h, 1);
                }
                if app.tab == Some(Tab::Log) {
                    app.journal = fs::read_to_string(data("journal.txt")).unwrap_or_default();
                    SetTimer(h, 1, 3000, None);
                }
                if IsIconic(h) != 0 {
                    ShowWindow(h, SW_RESTORE);
                } else {
                    ShowWindow(h, SW_SHOW);
                }
                SetForegroundWindow(h);
                if app.deferred {
                    app.deferred = false;
                    app.scanner.start(&app.profiles.cfg);
                }
                app.receive();
            }
            READY | wallpaper::STATUS => app.receive(),
            WM_GETMINMAXINFO => {
                let info = &mut *(l as *mut MINMAXINFO);
                info.ptMinTrackSize = POINT {
                    x: (818. * scale) as i32,
                    y: (548. * scale) as i32,
                };
                return 0;
            }
            WM_PAINT => {
                let mut ps = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                let mut bounds = r(0, 0, 0, 0);
                GetClientRect(h, &mut bounds);
                if bounds.right > 0 && bounds.bottom > 0 && IsWindowVisible(h) != 0 {
                    let mem = CreateCompatibleDC(dc);
                    let bmp = CreateCompatibleBitmap(dc, bounds.right, bounds.bottom);
                    let old = SelectObject(mem, bmp);
                    let fonts = app.fonts.clone();
                    let view = Canvas::new(mem, &fonts, scale, palette(app.profiles.cfg.beige));
                    app.paint(&view, logical(bounds.right), logical(bounds.bottom));
                    drop(view);
                    BitBlt(dc, 0, 0, bounds.right, bounds.bottom, mem, 0, 0, SRCCOPY);
                    SelectObject(mem, old);
                    DeleteObject(bmp);
                    DeleteDC(mem);
                }
                EndPaint(h, &ps);
                return 0;
            }
            media::READY => app.receive(),
            WM_TIMER => {
                app.receive();
                let journal = fs::read_to_string(data("journal.txt")).unwrap_or_default();
                if journal == app.journal {
                    return 0;
                }
                app.journal = journal;
            }
            WM_DISPLAYCHANGE => app.screen = screen_size(),
            WM_MOUSEMOVE => {
                if let Some((origin, span)) = app.drag {
                    let y = (logical((l >> 16) as i16 as i32) - origin).clamp(0, span);
                    let last = app.gallery.files().len().saturating_sub(app.rows);
                    app.gallery.offset = (last as f64 * y as f64 / span as f64).round() as usize;
                    InvalidateRect(h, null(), 0);
                    return 0;
                }
                SetCursor(LoadCursorW(
                    null_mut(),
                    if hit.is_some() { IDC_HAND } else { IDC_ARROW },
                ));
                if app.hover == hit {
                    return 0;
                }
                app.hover = hit
            }
            WM_LBUTTONDOWN => {
                app.edit = None;
                if let Some(Action::Thumb(start, span)) = hit {
                    app.drag = Some((logical((l >> 16) as i16 as i32) - start, span));
                    SetCapture(h);
                } else {
                    action = hit;
                }
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if app.drag.take().is_some() && m == WM_LBUTTONUP {
                    ReleaseCapture();
                }
            }
            WM_MOUSEWHEEL => {
                let delta = if (w >> 16) as i16 > 0 { -1 } else { 1 };
                action = Some(if app.gallery.folder.is_none() {
                    Action::Grid(delta)
                } else if app.gallery.expanded {
                    Action::Move(delta)
                } else {
                    Action::Scroll(3 * delta)
                });
            }
            WM_KEYDOWN => action = app.key(w as u16),
            _ => {}
        }
        if let Some(a) = action {
            if let Err(e) = app.action(h, a) {
                alert(h, &format!("{e:#}"))
            }
            // Modal folder pickers can pump the completion message while the app is borrowed.
            app.receive();
            app.hover = None;
        }
        if IsWindowVisible(h) != 0 {
            InvalidateRect(h, null(), 0);
        }
        0
    })
}
pub fn run(start_in_tray: bool) -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = wide("QuietFrame.Control.07");
        let existing = FindWindowW(class.as_ptr(), null());
        if !existing.is_null() {
            if !start_in_tray {
                PostMessageW(existing, tray::RESTORE, 0, 0);
                SetForegroundWindow(existing);
            }
            return Ok(());
        }
        let _session = Session::init()?;
        let scale = GetDpiForSystem() as f32 / 96.;
        let cfg = settings()?;
        let desktop = if data("desktop.json").try_exists()? {
            Some(serde_json::from_slice::<DesktopSettings>(&fs::read(
                data("desktop.json"),
            )?)?)
        } else {
            None
        };
        let mut profiles = Profiles::new(cfg, desktop);
        if profiles.enabled {
            profiles.select(Target::Desktop);
        }
        let icon = LoadIconW(instance, 1usize as *const u16);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: if icon.is_null() {
                LoadIconW(null_mut(), IDI_APPLICATION)
            } else {
                icon
            },
            style: CS_HREDRAW | CS_VREDRAW,
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let mut area = r(
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
        );
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        // Fit all controls even on a small laptop at a large text scale.
        let mut border = r(0, 0, 0, 0);
        AdjustWindowRectEx(&mut border, WS_OVERLAPPEDWINDOW, 0, 0);
        let scale = scale
            .min((area.w() - border.w()) as f32 / 805.)
            .min((area.h() - border.h()) as f32 / 515.)
            .max(0.75);
        let width = ((1148. * scale) as i32).min(area.w());
        let height = ((762. * scale) as i32).min(area.h());
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("QuietFrame   •   Рабочий стол и экран блокировки     0.8").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            (area.right + area.left - width) / 2,
            (area.bottom + area.top - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        ensure!(!h.is_null(), "Не удалось открыть окно");
        title_bar(h, profiles.cfg.beige);
        let handle = h as usize;
        let mut gallery = Gallery::default();
        gallery.reload(&profiles.cfg, &[]);
        let app = App {
            profiles,
            wallpaper: Wallpaper::new(h),
            photos: vec![],
            gallery,
            tab: None,
            edit: None,
            schedule: Schedule::Checking,
            status: None,
            deferred: start_in_tray,
            scanning: true,
            scanner: Scanner::new(move || {
                PostMessageW(handle as HWND, READY, 0, 0);
            }),
            tray: tray::Tray::new(h, wc.hIcon),
            buttons: vec![],
            hover: None,
            journal: String::new(),
            drag: None,
            rows: 1,
            page_size: 1,
            scale,
            fonts: std::rc::Rc::new(Fonts::new(scale)),
            media: Media::new(h),
            screen: screen_size(),
        };
        UI.with(|v| *v.borrow_mut() = Some(app));
        let first_paint = if start_in_tray {
            None
        } else {
            ShowWindow(h, SW_SHOW);
            UpdateWindow(h);
            process_age_ms()
        };
        UI.with(|v| {
            let mut ui = v.borrow_mut();
            let app = ui.as_mut().unwrap();
            app.check_schedule(h, first_paint);
            if app.profiles.enabled {
                app.wallpaper.configure(Some(&app.profiles.cfg));
            }
            if !app.deferred {
                app.scanner.start(&app.profiles.cfg);
            }
        });
        PostMessageW(h, INSTALL, 0, 0);
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UI.with(|v| v.borrow_mut().take());
        Ok(())
    }
}
