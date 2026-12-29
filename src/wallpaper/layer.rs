//! A short-lived child of Explorer's wallpaper host, never a top-level window.
//! If the shell changes its layout or exits, leave the actual wallpaper to SPI.
use crate::win::wide;
use quietframe::transition::Frame;
use std::{
    mem::zeroed,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::*,
};

#[derive(Clone, Copy)]
struct Host {
    parent: HWND,
    // Newer Windows 11 uses a composited icon view and a background child
    // inside Progman. The transition belongs between those two children.
    below: HWND,
}

unsafe fn process(window: HWND) -> u32 {
    let mut pid = 0;
    GetWindowThreadProcessId(window, &mut pid);
    pid
}
unsafe fn find_host(shell: HWND) -> Option<Host> {
    let icons = wide("SHELLDLL_DefView");
    let worker = wide("WorkerW");
    let pid = process(shell);
    if pid == 0 {
        return None;
    }
    let view = FindWindowExW(shell, null_mut(), icons.as_ptr(), null());
    if !view.is_null() && GetWindowLongW(shell, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0
    {
        return Some(Host {
            parent: shell,
            below: view,
        });
    }
    // Classic layout: the WorkerW following the icon window hosts the wallpaper.
    let mut top = null_mut();
    let mut behind = false;
    for _ in 0..128 {
        top = FindWindowExW(null_mut(), top, worker.as_ptr(), null());
        if top.is_null() {
            break;
        }
        if process(top) != pid {
            continue;
        }
        if !FindWindowExW(top, null_mut(), icons.as_ptr(), null()).is_null() {
            behind = true;
        } else if behind && IsWindowVisible(top) != 0 {
            return Some(Host {
                parent: top,
                below: HWND_TOP,
            });
        }
    }
    None
}

unsafe fn desktop_host() -> Option<Host> {
    let shell = GetShellWindow();
    if shell.is_null() || shell != FindWindowW(wide("Progman").as_ptr(), null()) {
        return None;
    }
    if let Some(host) = find_host(shell) {
        return Some(host);
    }
    // Ask Explorer to expose the wallpaper surface if it has not been created.
    // This shell message is undocumented; never assume it succeeded.
    for show in [0, 1] {
        if SendMessageTimeoutW(
            shell,
            0x052c,
            0xd,
            show,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            200,
            null_mut(),
        ) == 0
        {
            return None;
        }
    }
    find_host(shell)
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe extern "system" fn collect(_: HMONITOR, _: HDC, rect: *mut RECT, context: LPARAM) -> BOOL {
    (*(context as *mut Vec<RECT>)).push(*rect);
    1
}

pub(super) struct Layer {
    window: HWND,
    host: Host,
    monitors: Vec<RECT>,
}
impl Layer {
    pub fn attach() -> Option<Self> {
        unsafe { Self::create(desktop_host()?) }
    }
    unsafe fn create(host: Host) -> Option<Self> {
        let mut bounds = zeroed();
        if IsWindowVisible(host.parent) == 0
            || GetClientRect(host.parent, &mut bounds) == 0
            || bounds.right <= 0
            || bounds.bottom <= 0
        {
            return None;
        }
        let mut monitors: Vec<RECT> = Vec::new();
        if EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            (&mut monitors as *mut Vec<RECT>) as isize,
        ) == 0
            || monitors.is_empty()
        {
            return None;
        }
        let mut origin = POINT { x: 0, y: 0 };
        if ClientToScreen(host.parent, &mut origin) == 0 {
            return None;
        }
        for rect in &mut monitors {
            OffsetRect(rect, -origin.x, -origin.y);
        }
        if !monitors
            .iter()
            .any(|r| r.left < bounds.right && r.top < bounds.bottom && r.right > 0 && r.bottom > 0)
        {
            return None;
        }
        let instance = GetModuleHandleW(null());
        let class = wide("QuietFrame.Wallpaper.Transition");
        let desc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&desc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return None;
        }
        let layered = !host.below.is_null();
        let style = WS_EX_TRANSPARENT
            | WS_EX_NOACTIVATE
            | WS_EX_NOPARENTNOTIFY
            | if layered { WS_EX_LAYERED } else { 0 };
        let window = CreateWindowExW(
            style,
            class.as_ptr(),
            null(),
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            bounds.right,
            bounds.bottom,
            host.parent,
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return None;
        }
        let layer = Self {
            window,
            host,
            monitors,
        };
        if !layer.valid() || (layered && SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) == 0)
        {
            return None;
        }
        if SetWindowPos(
            window,
            host.below,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        ) == 0
        {
            return None;
        }
        Some(layer)
    }
    fn valid(&self) -> bool {
        unsafe {
            GetWindowThreadProcessId(self.window, null_mut()) == GetCurrentThreadId()
                && GetParent(self.window) == self.host.parent
                && (self.host.below.is_null() || GetParent(self.host.below) == self.host.parent)
        }
    }
    pub fn pump(&self) -> bool {
        unsafe {
            let mut msg = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            self.valid() && IsWindowVisible(self.window) != 0
        }
    }
    pub fn present(&self, frame: &Frame) -> bool {
        if !self.pump() {
            return false;
        }
        unsafe {
            let dc = GetDC(self.window);
            if dc.is_null() {
                return false;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: frame.width as i32,
                    biHeight: -(frame.height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..zeroed()
                },
                ..zeroed()
            };
            let mut painted = false;
            SetStretchBltMode(dc, COLORONCOLOR);
            for r in &self.monitors {
                let lines = StretchDIBits(
                    dc,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    0,
                    0,
                    frame.width as i32,
                    frame.height as i32,
                    frame.pixels.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
                painted |= lines != 0 && lines != GDI_ERROR;
            }
            GdiFlush();
            ReleaseDC(self.window, dc);
            painted
        }
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            if GetWindowThreadProcessId(self.window, null_mut()) == GetCurrentThreadId() {
                DestroyWindow(self.window);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wallpaper::{animate, Event, Playback};
    use image::{Rgb, RgbImage};
    use quietframe::transition::{Effect, Sequence};
    use std::sync::{atomic::AtomicU8, mpsc};
    use std::time::Duration;

    // Exercise real HWND and DIB operations without making any changes to the shell.
    unsafe fn window(class: &str, parent: HWND, ex: u32, width: i32, height: i32) -> HWND {
        let instance = GetModuleHandleW(null());
        let class = wide(class);
        let desc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&desc);
        let h = CreateWindowExW(
            ex,
            class.as_ptr(),
            null(),
            WS_VISIBLE | if parent.is_null() { WS_POPUP } else { WS_CHILD },
            0,
            0,
            width,
            height,
            parent,
            null_mut(),
            instance,
            null(),
        );
        assert!(!h.is_null());
        h
    }

    #[test]
    #[ignore = "needs a private interactive desktop"]
    fn draws_behind_icons_and_destroys_both_forms_of_wallpaper_layer() {
        unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let first = Frame::from_rgb(&RgbImage::from_fn(280, 140, |x, _| {
                Rgb([if x >= 140 { 255 } else { 0 }, 0, 0])
            }));
            let second = Frame::from_rgb(&RgbImage::from_fn(280, 140, |x, _| {
                Rgb([0, 0, if x >= 140 { 255 } else { 0 }])
            }));
            for raised in [false, true] {
                let shell = window(
                    "QuietFrame.TestShell",
                    null_mut(),
                    if raised { WS_EX_NOREDIRECTIONBITMAP } else { 0 },
                    w,
                    h,
                );
                let (surface, icons) = if raised {
                    (shell, shell)
                } else {
                    (
                        window("WorkerW", null_mut(), 0, w, h),
                        window("WorkerW", null_mut(), 0, 32, 32),
                    )
                };
                let icon_list = window("SHELLDLL_DefView", icons, 0, 32, 32);
                let host = find_host(shell).expect("test wallpaper host");
                assert_eq!(host.parent, surface);
                let layer = Layer::create(host).expect("create transition layer");
                let handle = layer.window;
                assert_eq!(GetParent(handle), surface);
                assert_eq!(
                    SendMessageW(handle, WM_NCHITTEST, 0, 0),
                    HTTRANSPARENT as isize
                );
                if raised {
                    assert_eq!(GetWindow(handle, GW_HWNDPREV), icon_list);
                }
                let pixel = |x| {
                    let dc = GetDC(handle);
                    let color = GetPixel(dc, x, h / 2);
                    ReleaseDC(handle, dc);
                    color
                };
                for effect in [Effect::Fade, Effect::Blur] {
                    let mut frames = Sequence::new(&first, &second, effect).unwrap();
                    assert!(layer.present(frames.at(Duration::ZERO)));
                    assert_eq!(pixel(w * 3 / 4), 0x0000ff);
                    assert!(layer.present(frames.at(frames.duration / 2)));
                    let mix = pixel(w * 3 / 4);
                    let edge = pixel(w / 2 - 3);
                    println!(
                        "raised={raised}, {effect:?}, centre color {mix:06x}, edge {edge:06x}"
                    );
                    assert_eq!(mix, 0x7f007f);
                    if effect == Effect::Blur {
                        assert!((20..110).contains(&(edge & 255)));
                    } else {
                        assert_eq!(edge, 0);
                    }
                    assert!(layer.present(frames.at(frames.duration)));
                    assert_eq!(pixel(w * 3 / 4), 0xff0000);
                }
                // A running slideshow must respond to the same messages as the
                // static wallpaper path, including lock during a dissolve.
                let (tx, rx) = mpsc::channel();
                let mode = AtomicU8::new(1);
                let mut seq = Sequence::new(&first, &second, Effect::Fade).unwrap();
                assert!(matches!(
                    animate(&layer, &mut seq, &rx, &mode, Effect::Blur),
                    Ok(Playback::Changed)
                ));
                let cancel = std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(80));
                    let _ = tx.send(Event::Lock(true));
                    tx
                });
                assert!(matches!(
                    animate(&layer, &mut seq, &rx, &mode, Effect::Fade),
                    Err(Event::Lock(true))
                ));
                let _keep_open = cancel.join().unwrap();
                assert!(matches!(
                    animate(&layer, &mut seq, &rx, &mode, Effect::Fade),
                    Ok(Playback::Complete)
                ));
                assert_eq!(pixel(w * 3 / 4), 0xff0000);
                drop(layer);
                assert_eq!(IsWindow(handle), 0);
                assert_ne!(IsWindow(icon_list), 0);
                if !raised {
                    DestroyWindow(icons);
                    DestroyWindow(surface);
                }
                DestroyWindow(shell);
            }
        }
    }
}
