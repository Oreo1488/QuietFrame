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
    UI::{
        HiDpi::{
            GetWindowDpiAwarenessContext, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
        },
        WindowsAndMessaging::*,
    },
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

// A single, reusable DIB is handed to the desktop compositor for each frame.
// Never write into the child window's DC: a full-size sibling can clip that
// DC even when StretchDIBits reports that it copied all the scanlines.
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    pixels: *mut u32,
    size: SIZE,
}
impl Surface {
    unsafe fn new(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 || i64::from(width) * i64::from(height) > 36_000_000 {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let info = bitmap_info(width, height);
        let mut pixels = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
        if bitmap.is_null() || pixels.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            DeleteDC(dc);
            return None;
        }
        let original = SelectObject(dc, bitmap);
        if original.is_null() || original as isize == -1 {
            DeleteObject(bitmap);
            DeleteDC(dc);
            return None;
        }
        // Initialize any gaps between monitors as well as the alpha bytes.
        pixels
            .cast::<u32>()
            .write_bytes(0, width as usize * height as usize);
        SetStretchBltMode(dc, COLORONCOLOR);
        Some(Self {
            dc,
            bitmap,
            original,
            pixels: pixels.cast(),
            size: SIZE {
                cx: width,
                cy: height,
            },
        })
    }
    unsafe fn upload(&self, window: HWND, rects: &[RECT], frame: &Frame) -> bool {
        let info = bitmap_info(frame.width as i32, frame.height as i32);
        for r in rects {
            let lines = StretchDIBits(
                self.dc,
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
            if lines == 0 || lines == GDI_ERROR {
                return false;
            }
        }
        if GdiFlush() == 0 {
            return false;
        }
        // GDI does not guarantee the alpha byte of scaled BI_RGB pixels.
        let count = self.size.cx as usize * self.size.cy as usize;
        // The 32bpp DIB has a tightly packed row stride. GdiFlush completed
        // before CPU access, and the DIB lives until after the upload.
        for pixel in std::slice::from_raw_parts_mut(self.pixels, count) {
            *pixel |= 0xff00_0000;
        }
        UpdateLayeredWindow(
            window,
            null_mut(),
            null(),
            &self.size,
            self.dc,
            &POINT { x: 0, y: 0 },
            0,
            &BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            },
            ULW_ALPHA,
        ) != 0
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn bitmap_info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..unsafe { zeroed() }
        },
        ..unsafe { zeroed() }
    }
}

// Use Explorer's coordinate space on laptops with mixed monitor scaling.
struct HostScale(DPI_AWARENESS_CONTEXT);
impl Drop for HostScale {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                SetThreadDpiAwarenessContext(self.0);
            }
        }
    }
}

pub(super) struct Layer {
    _scale: HostScale,
    submitted: std::cell::Cell<u32>,
    surface: Surface,
    window: HWND,
    host: Host,
    monitors: Vec<RECT>,
}
impl Layer {
    pub fn submitted(&self) -> u32 {
        self.submitted.get()
    }
    pub fn layout(&self) -> &'static str {
        if self.host.below.is_null() {
            "WorkerW"
        } else {
            "Progman"
        }
    }
    pub fn size(&self) -> (i32, i32) {
        (self.surface.size.cx, self.surface.size.cy)
    }
    pub fn attach() -> Option<Self> {
        unsafe { Self::create(desktop_host()?) }
    }
    unsafe fn create(host: Host) -> Option<Self> {
        let scale = HostScale(SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(
            host.parent,
        )));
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
        let surface = Surface::new(bounds.right, bounds.bottom)?;
        let style = WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_NOPARENTNOTIFY | WS_EX_LAYERED;
        let window = CreateWindowExW(
            style,
            class.as_ptr(),
            null(),
            WS_CHILD,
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
            _scale: scale,
            submitted: std::cell::Cell::new(0),
            surface,
            window,
            host,
            monitors,
        };
        // Never mix SetLayeredWindowAttributes with UpdateLayeredWindow.
        // Keep the surface hidden until a complete first frame is available.
        layer.valid().then_some(layer)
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
            self.valid() && IsWindowVisible(self.host.parent) != 0
        }
    }
    pub fn present(&self, frame: &Frame) -> bool {
        if !self.pump() {
            return false;
        }
        unsafe {
            if !self.surface.upload(self.window, &self.monitors, frame) {
                return false;
            }
            // An Explorer repaint can re-order its children. Keep our own
            // window immediately behind the icons, above the wallpaper.
            let reorder = IsWindowVisible(self.window) == 0
                || GetWindow(self.window, GW_HWNDPREV) != self.host.below;
            if reorder
                && SetWindowPos(
                    self.window,
                    self.host.below,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                ) == 0
            {
                return false;
            }
            if !self.pump()
                || IsWindowVisible(self.window) == 0
                || GetWindow(self.window, GW_HWNDPREV) != self.host.below
            {
                return false;
            }
            windows_sys::Win32::Graphics::Dwm::DwmFlush();
            self.submitted.set(self.submitted.get() + 1);
            true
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
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&desc);
        let h = CreateWindowExW(
            ex | WS_EX_NOACTIVATE,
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
            assert_eq!(
                std::env::var("QUIETFRAME_TEST_DESKTOP").as_deref(),
                Ok("isolated")
            );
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
                let icon_list = window("SHELLDLL_DefView", icons, WS_EX_LAYERED, 32, 32);
                let marker = Surface::new(32, 32).unwrap();
                let green = Frame::from_rgb(&RgbImage::from_pixel(32, 32, Rgb([0, 255, 0])));
                assert!(marker.upload(
                    icon_list,
                    &[RECT {
                        left: 0,
                        top: 0,
                        right: 32,
                        bottom: 32
                    }],
                    &green
                ));
                if !raised {
                    for top in [surface, icons] {
                        assert_ne!(
                            SetWindowPos(
                                top,
                                HWND_TOP,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE
                            ),
                            0
                        );
                    }
                }
                let host = find_host(shell).expect("test wallpaper host");
                assert_eq!(host.parent, surface);
                let layer = Layer::create(host).expect("create transition layer");
                let handle = layer.window;
                assert_eq!(GetParent(handle), surface);
                assert_eq!(
                    SendMessageW(handle, WM_NCHITTEST, 0, 0),
                    HTTRANSPARENT as isize
                );
                // Wine X11 maps layered children to independent X windows.
                // Test Win32 hit-testing, Z-order and wallpaper pixels there.
                // The additional icon-composition check requires native DWM.
                let x11 = !GetModuleHandleW(wide("winex11.drv").as_ptr()).is_null();
                if x11 {
                    println!("Wine X11: no native DWM icon-composition check");
                }
                let pixel = |x| {
                    // Sample the composited output of the isolated test desktop.
                    // Reading the child's own DC can mask an invisible surface.
                    for _ in 0..3 {
                        assert!(layer.pump());
                        std::thread::sleep(Duration::from_millis(16));
                    }
                    let dc = GetDC(null_mut());
                    let color = GetPixel(dc, x, h / 2);
                    let icon_color = GetPixel(dc, 14, 14);
                    ReleaseDC(null_mut(), dc);
                    assert_eq!(
                        WindowFromPoint(POINT { x: 14, y: 14 }),
                        icon_list,
                        "mouse hits the icon"
                    );
                    if !raised {
                        assert_eq!(GetWindow(surface, GW_HWNDPREV), icons);
                    }
                    if !x11 {
                        assert_eq!(icon_color, 0x00ff00, "DWM must keep the icon visible");
                    }
                    color
                };
                let _ = pixel(14);
                for effect in [Effect::Fade, Effect::Blur] {
                    let mut frames = Sequence::new(&first, &second, effect).unwrap();
                    if raised && effect == Effect::Blur {
                        // Simulate Explorer changing the stacking order.
                        SetWindowPos(
                            handle,
                            HWND_TOP,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                    }
                    assert!(layer.present(frames.at(Duration::ZERO)));
                    assert_eq!(GetWindow(handle, GW_HWNDPREV), host.below);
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
                assert!(layer.submitted() > 8);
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
