#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod wallpaper;
#[cfg(windows)]
mod win;
#[cfg(windows)]
mod worker;
#[cfg(windows)]
fn main() {
    use win::*;
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_SYSTEM_AWARE,
        );
    }
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("--locked") {
        if let Err(e) = worker::run() {
            log(&format!("Ошибка показа • {e:#}"));
        }
    } else if let Err(e) = ui::run(arg.as_deref() == Some("--tray")) {
        alert(std::ptr::null_mut(), &format!("{e:#}"));
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("QuietFrame requires Windows 11 x64");
}
