use super::{Schedule, Target};
use crate::win::{tray_at_login, wide};
use std::{
    ptr::null,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

pub const CALLBACK: u32 = WM_APP + 30;
pub const RESTORE: u32 = WM_APP + 31;
pub const OPEN: usize = 7101;
pub const INTERVAL: usize = 7102;
pub const TOGGLE: usize = 7103;
pub const EXIT: usize = 7104;
pub const LOGIN: usize = 7105;
pub const DESKTOP: usize = 7106;
pub const NEXT: usize = 7107;
pub const SHOW_LOCK: usize = 7108;
pub const SHOW_DESKTOP: usize = 7109;
pub const COPY_LOG: usize = 7110;
pub const PROBE: usize = 7111;
const ID: u32 = 1;
static RESTART: AtomicU32 = AtomicU32::new(0);
pub fn explorer_restarted(m: u32) -> bool {
    m >= 0xc000 && m == RESTART.load(Ordering::Relaxed)
}

pub struct Tray {
    info: NOTIFYICONDATAW,
    pub present: bool,
    modern: bool,
}
impl Tray {
    pub fn new(hwnd: HWND, icon: HICON) -> Self {
        unsafe {
            RESTART.store(
                RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
                Ordering::Relaxed,
            );
            let mut info: NOTIFYICONDATAW = std::mem::zeroed();
            info.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            info.hWnd = hwnd;
            info.uID = ID;
            info.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
            info.uCallbackMessage = CALLBACK;
            info.hIcon = icon;
            let title = wide("QuietFrame • Рабочий стол и блокировка");
            info.szTip[..title.len()].copy_from_slice(&title);
            Self {
                info,
                present: false,
                modern: false,
            }
        }
    }
    pub fn install(&mut self) -> bool {
        unsafe {
            self.present = Shell_NotifyIconW(NIM_ADD, &self.info) != 0
                || Shell_NotifyIconW(NIM_MODIFY, &self.info) != 0;
            self.info.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            self.modern = self.present && Shell_NotifyIconW(NIM_SETVERSION, &self.info) != 0;
        }
        self.present
    }
    pub fn remove(&mut self) {
        if self.present {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &self.info);
            }
            self.present = false;
        }
    }
    pub fn event(&self, w: usize, l: isize) -> Option<Event> {
        let code = (l as u32) & 0xffff;
        if self.modern {
            if (l as u32 >> 16) != ID {
                return None;
            }
            match code {
                NIN_SELECT | 0x401 => Some(Event::Open), // NIN_KEYSELECT
                WM_CONTEXTMENU => Some(Event::Menu(w as i16 as i32, (w >> 16) as i16 as i32)),
                _ => None,
            }
        } else if w == ID as usize {
            match code {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => Some(Event::Open),
                WM_RBUTTONUP => Some(Event::Menu(-1, -1)),
                _ => None,
            }
        } else {
            None
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        self.remove()
    }
}
pub enum Event {
    Open,
    Menu(i32, i32),
}

pub(super) fn menu(
    h: HWND,
    x: i32,
    y: i32,
    schedule: Schedule,
    target: Target,
    desktop: bool,
    deferred: bool,
) {
    unsafe {
        let popup = CreatePopupMenu();
        if popup.is_null() {
            return;
        }
        AppendMenuW(popup, MF_STRING, OPEN, wide("Открыть QuietFrame").as_ptr());
        AppendMenuW(
            popup,
            MF_STRING,
            INTERVAL,
            wide("Интервал и питание").as_ptr(),
        );
        AppendMenuW(popup, MF_SEPARATOR, 0, null());
        let (desktop_id, caption) = if desktop {
            (DESKTOP, "Отключить показ на рабочем столе")
        } else if deferred || target != Target::Desktop {
            (SHOW_DESKTOP, "Настроить рабочий стол…")
        } else {
            (DESKTOP, "Включить показ на рабочем столе")
        };
        AppendMenuW(popup, MF_STRING, desktop_id, wide(caption).as_ptr());
        if desktop {
            AppendMenuW(
                popup,
                MF_STRING,
                NEXT,
                wide("Следующее фото на рабочем столе").as_ptr(),
            );
        }
        if desktop {
            AppendMenuW(popup, MF_STRING, PROBE, wide("Тест переходов").as_ptr());
        }
        let (id, title) = match schedule {
            Schedule::Enabled => (TOGGLE, "Отключить показ при блокировке"),
            Schedule::Disabled if deferred || target != Target::Lock => {
                (SHOW_LOCK, "Настроить экран блокировки…")
            }
            Schedule::Disabled => (TOGGLE, "Включить показ при блокировке"),
            Schedule::Checking => (TOGGLE, "Проверка автозапуска…"),
            Schedule::Failed => (TOGGLE, "Повторить проверку автозапуска"),
        };
        AppendMenuW(
            popup,
            if schedule != Schedule::Checking {
                MF_STRING
            } else {
                MF_GRAYED
            },
            id,
            wide(title).as_ptr(),
        );
        AppendMenuW(
            popup,
            MF_STRING,
            COPY_LOG,
            wide("Копировать файл журнала").as_ptr(),
        );
        let login = match tray_at_login() {
            Ok(true) => MF_CHECKED,
            Ok(false) => MF_UNCHECKED,
            Err(_) => MF_GRAYED,
        };
        AppendMenuW(
            popup,
            MF_STRING | login,
            LOGIN,
            wide("Запускать в трее при входе в Windows").as_ptr(),
        );
        AppendMenuW(popup, MF_SEPARATOR, 0, null());
        AppendMenuW(popup, MF_STRING, EXIT, wide("Выйти из QuietFrame").as_ptr());
        let mut pt = POINT { x, y };
        if (x == -1 && y == -1) || (x == 0 && y == 0) {
            GetCursorPos(&mut pt);
        }
        SetForegroundWindow(h);
        let choice = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(popup);
        PostMessageW(h, WM_NULL, 0, 0);
        if choice > 0 {
            PostMessageW(h, WM_COMMAND, choice as usize, 0);
        }
    }
}
