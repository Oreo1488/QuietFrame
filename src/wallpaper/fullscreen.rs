//! Inspect only the foreground window. No global hooks, window titles or process list.
use std::{mem, time::Duration};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::*,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

const CHECK: Duration = Duration::from_secs(1);

pub(super) fn active() -> bool {
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null()
            || window == GetDesktopWindow()
            || window == GetShellWindow()
            || IsWindowVisible(window) == 0
            || IsIconic(window) != 0
        {
            return false;
        }
        // Explorer may focus the icon host when the user clicks the background.
        let mut class = [0u16; 32];
        let len = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
        if [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
        ]
        .iter()
        .any(|name| {
            class[..len as usize]
                .iter()
                .copied()
                .eq(name.encode_utf16())
        }) {
            return false;
        }
        // Compare physical pixels on the same monitor, including mixed DPI setups.
        let old = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let full = covers_monitor(window);
        if !old.is_null() {
            SetThreadDpiAwarenessContext(old);
        }
        full
    }
}

unsafe fn covers_monitor(window: HWND) -> bool {
    let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
    let mut info: MONITORINFO = mem::zeroed();
    info.cbSize = mem::size_of::<MONITORINFO>() as u32;
    // A maximized window's outer rectangle can include invisible resize borders.
    // Compare the client area to the entire monitor, including the taskbar.
    let mut client: RECT = mem::zeroed();
    if monitor.is_null()
        || GetMonitorInfoW(monitor, &mut info) == 0
        || GetClientRect(window, &mut client) == 0
    {
        return false;
    }
    let mut start = POINT {
        x: client.left,
        y: client.top,
    };
    let mut end = POINT {
        x: client.right,
        y: client.bottom,
    };
    if ClientToScreen(window, &mut start) == 0 || ClientToScreen(window, &mut end) == 0 {
        return false;
    }
    covers(start, end, info.rcMonitor)
}

fn covers(a: POINT, b: POINT, screen: RECT) -> bool {
    a.x.min(b.x) <= screen.left
        && a.y.min(b.y) <= screen.top
        && a.x.max(b.x) >= screen.right
        && a.y.max(b.y) >= screen.bottom
}

/// Only the desktop worker with a pending frame needs to check the foreground.
/// Pausing preserves the unused part of the interval, even for a long movie.
pub(super) struct Countdown {
    pub remaining: Duration,
    pub frozen: bool,
}

impl Countdown {
    pub fn new(remaining: Duration) -> Self {
        Self {
            remaining,
            frozen: false,
        }
    }

    pub fn timeout(&self, watch: bool) -> Duration {
        if self.frozen {
            CHECK
        } else if watch {
            CHECK.min(self.remaining)
        } else {
            self.remaining
        }
    }

    pub fn tick(&mut self, elapsed: Duration, fullscreen: bool) {
        if !self.frozen {
            self.remaining = self.remaining.saturating_sub(elapsed);
        }
        self.frozen = fullscreen;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_client_area_includes_taskbar_and_supports_negative_coordinates() {
        let screen = RECT {
            left: -1920,
            top: -120,
            right: 0,
            bottom: 960,
        };
        let a = POINT { x: -1920, y: -120 };
        let b = POINT { x: 0, y: 960 };
        assert!(covers(a, b, screen));
        assert!(covers(b, a, screen));
        assert!(!covers(a, POINT { y: 912, ..b }, screen));
        assert!(!covers(POINT { y: -88, ..a }, b, screen));
        assert!(!covers(
            POINT { x: 0, y: 0 },
            POINT { x: 1920, y: 1080 },
            screen
        ));
    }

    #[test]
    fn time_in_fullscreen_does_not_consume_interval_or_queue_catch_up_ticks() {
        let mut timer = Countdown::new(Duration::from_secs(5));
        assert_eq!(timer.timeout(false), Duration::from_secs(5));
        assert_eq!(timer.timeout(true), CHECK);
        timer.tick(Duration::from_secs(2), true);
        timer.tick(Duration::from_secs(7200), true);
        timer.tick(CHECK, false);
        assert_eq!(timer.remaining, Duration::from_secs(3));
        timer.tick(Duration::from_secs(3), true);
        assert_eq!(timer.timeout(true), CHECK);
        timer.tick(CHECK, false);
        assert_eq!(timer.remaining, Duration::ZERO);
    }
}
