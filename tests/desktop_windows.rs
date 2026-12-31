//! Opt-in smoke test for an ephemeral Windows runner. This changes the
//! runner's wallpaper temporarily, never the developer's normal desktop.
#![cfg(windows)]
use image::{Rgb, RgbImage};
use quietframe::{desktop::DesktopSettings, Settings};
use std::{
    fs,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    process::{Child, Command},
    ptr::{null, null_mut},
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

fn wallpaper() -> Vec<u16> {
    let mut path = vec![0u16; 260];
    unsafe {
        assert_ne!(
            SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                path.len() as u32,
                path.as_mut_ptr().cast(),
                0
            ),
            0
        );
    }
    path
}

struct TestRun {
    app: Child,
    root: PathBuf,
    previous: Vec<u16>,
}

impl Drop for TestRun {
    fn drop(&mut self) {
        let _ = self.app.kill();
        let _ = self.app.wait();
        unsafe {
            SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                self.previous.as_mut_ptr().cast(),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            );
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl TestRun {
    fn log(&self) -> String {
        fs::read_to_string(self.root.join("QuietFrame/journal.txt")).unwrap_or_default()
    }

    fn frames(&self) -> usize {
        self.log().matches("Рабочий стол • кадр ").count()
    }

    fn until(&mut self, mut check: impl FnMut(&TestRun) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !check(self) {
            // Let our temporary foreground window process wallpaper broadcasts.
            unsafe {
                let mut msg = std::mem::zeroed();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
            }
            assert!(
                self.app.try_wait().unwrap().is_none() && Instant::now() < deadline,
                "QuietFrame did not reach expected state\n{}",
                self.log()
            );
            sleep(Duration::from_millis(100));
        }
    }
}

fn send(h: HWND, msg: u32, code: u32) {
    unsafe {
        assert_ne!(PostMessageW(h, msg, code as usize, 0), 0);
    }
}

// Exercise the worker's automatic timer with an actual borderless Win32 window.
// Resize the same HWND in place to cover apps that toggle fullscreen with F11.
fn check_fullscreen(run: &mut TestRun, read_path: impl Fn() -> PathBuf) {
    struct Window(HWND);
    impl Drop for Window {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }
    let cursor = run.root.join("QuietFrame/desktop-cursor.json");
    let window = unsafe {
        let class: Vec<_> = "STATIC\0".encode_utf16().collect();
        let popup = CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!popup.is_null());
        SetForegroundWindow(popup);
        Window(popup)
    };
    run.until(|_| unsafe { GetForegroundWindow() == window.0 });
    run.until(|r| r.log().contains("пауза • полноэкранное приложение"));
    let before = run.frames();
    let position = fs::read(&cursor).unwrap();
    let paused = Instant::now();
    run.until(|_| paused.elapsed() >= Duration::from_millis(5600));
    assert_eq!(run.frames(), before);
    assert_eq!(fs::read(&cursor).unwrap(), position);
    unsafe {
        assert_ne!(
            SetWindowPos(window.0, null_mut(), 20, 20, 320, 200, SWP_NOZORDER),
            0
        );
    }
    run.until(|r| r.frames() > before);
    assert_eq!(run.frames(), before + 1);
    assert!(run
        .log()
        .contains("показ продолжен после выхода из полного экрана"));
    println!("Verified automatic pause, stable cursor and resume on in-place resize.");

    // SPI exposes the intermediate file directly. Trigger fullscreen while
    // it is visible and check that playback rolls back to the sharp image.
    if run
        .log()
        .lines()
        .rfind(|s| s.contains("Рабочий стол • кадр"))
        .is_some_and(|s| s.ends_with("SPI → SPI"))
    {
        let sharp = read_path();
        let middle = run.root.join("QuietFrame/desktop-transition.jpg");
        run.until(|_| read_path() == middle);
        let position = fs::read(&cursor).unwrap();
        unsafe {
            assert_ne!(
                SetWindowPos(
                    window.0,
                    null_mut(),
                    0,
                    0,
                    GetSystemMetrics(SM_CXSCREEN),
                    GetSystemMetrics(SM_CYSCREEN),
                    SWP_NOZORDER
                ),
                0
            );
        }
        run.until(|r| r.log().matches("пауза • полноэкранное приложение").count() == 2);
        assert_eq!(read_path(), sharp);
        assert_eq!(run.frames(), before + 1);
        assert_eq!(fs::read(&cursor).unwrap(), position);
        println!("Verified interruption of blur restores the sharp wallpaper without skipping.");
    }
}

#[test]
#[ignore = "changes the wallpaper in a disposable test session"]
fn tray_desktop_slideshow() {
    assert_eq!(
        std::env::var("QUIETFRAME_TEST_DESKTOP").as_deref(),
        Ok("isolated")
    );
    let class: Vec<_> = "QuietFrame.Control.07\0".encode_utf16().collect();
    assert!(
        unsafe { FindWindowW(class.as_ptr(), null()) }.is_null(),
        "An existing instance must not be used for testing"
    );
    let root = std::env::temp_dir().join(format!("QuietFrame test {:x}", fastrand::u64(..)));
    let state = root.join("QuietFrame");
    let album = root.join("Фото");
    fs::create_dir_all(&state).unwrap();
    fs::create_dir(&album).unwrap();
    for (i, rgb) in [[200, 20, 20], [20, 200, 20], [20, 20, 200]]
        .into_iter()
        .enumerate()
    {
        RgbImage::from_pixel(128, 72, Rgb(rgb))
            .save(album.join(format!("{i}.png")))
            .unwrap();
    }
    // Two photos via one folder, a duplicate selection and one outside it.
    let separate = root.join("отдельное фото.png");
    fs::rename(album.join("2.png"), &separate).unwrap();
    let config = DesktopSettings {
        enabled: true,
        pause_fullscreen: true,
        photos: Settings {
            files: vec![album.join("0.png"), separate],
            folders: vec![album],
            random: false,
            save_power: false,
            mode: 1,
            ..Settings::default()
        },
    };
    fs::write(
        state.join("desktop.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let previous = wallpaper();
    let binary = std::env::var_os("QUIETFRAME_TEST_EXE")
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_quietframe").into());
    let app = Command::new(binary)
        .env("LOCALAPPDATA", &root)
        .arg("--tray")
        .spawn()
        .unwrap();
    let mut run = TestRun {
        app,
        root,
        previous,
    };
    run.until(|r| r.frames() >= 1 || r.log().contains("Рабочий стол • пауза"));
    if run.frames() == 0 {
        println!("No active desktop on this runner. Confirmed idle state only.");
        return;
    }
    let h = unsafe { FindWindowW(class.as_ptr(), null()) };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h, &mut pid);
    }
    assert_eq!(pid, run.app.id());
    let read_path = || {
        // SPI_GETDESKWALLPAPER can return a per-process cached value. Check
        // the actual persisted selection after each broadcast from the EXE.
        use windows_sys::Win32::System::Registry::*;
        let mut wide = vec![0u16; 1024];
        let mut len = (wide.len() * 2) as u32;
        let key: Vec<_> = "Control Panel\\Desktop\0".encode_utf16().collect();
        let value: Vec<_> = "Wallpaper\0".encode_utf16().collect();
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                wide.as_mut_ptr().cast(),
                &mut len,
            )
        };
        assert_eq!(rc, 0);
        PathBuf::from(std::ffi::OsString::from_wide(
            &wide[..wide.iter().position(|&v| v == 0).unwrap()],
        ))
    };
    assert!(run.log().contains("из 3 •"), "Expected three unique photos");
    let first = read_path();
    assert_eq!(first, state.join("desktop-b.jpg"));
    let mut seen_middle = false;
    run.until(|r| {
        if read_path() == state.join("desktop-transition.jpg") {
            seen_middle = true;
        }
        r.frames() >= 2
    });
    let second = state.join("desktop-a.jpg");
    let entry = run.log();
    let current = entry
        .lines()
        .rfind(|line| line.contains("Рабочий стол • кадр"))
        .unwrap();
    // Windows may return a transcoded copy in the registry while running
    // its native slideshow. The native path verifies via the monitor ID.
    if current.ends_with("SPI") {
        assert_eq!(read_path(), second);
    } else {
        assert!(
            current.ends_with('✓') || current.ends_with("SetWallpaper"),
            "{current}"
        );
    }
    assert_ne!(fs::read(first).unwrap(), fs::read(&second).unwrap());
    let motion = current.contains("Размытие");
    if motion {
        if current.ends_with("SPI → SPI") {
            assert!(seen_middle, "Intermediate wallpaper was not applied");
        }
        let middle = state.join("desktop-transition.jpg");
        let pixel =
            |file: &std::path::Path| image::open(file).unwrap().to_rgb8().get_pixel(64, 64).0;
        let a = pixel(&state.join("desktop-b.jpg"));
        let b = pixel(&second);
        let m = pixel(&middle);
        for i in 0..3 {
            assert!(((a[i] as i32 + b[i] as i32) / 2 - m[i] as i32).abs() <= 8);
        }
        println!("Verified the softened midpoint. Observed via SPI: {seen_middle}");
    } else {
        assert!(current.contains("Сразу"));
    }
    // Send notifications to the test window only. Never lock the machine.
    send(h, WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK);
    run.until(|r| r.log().contains("Рабочий стол • пауза"));
    send(h, WM_POWERBROADCAST, PBT_APMSUSPEND);
    send(h, WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC);
    send(h, WM_COMMAND, 7107); // Next desktop photo
    sleep(Duration::from_millis(5500));
    assert_eq!(run.frames(), 2, "Resuming while locked advanced the queue");
    send(h, WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK);
    run.until(|r| r.frames() >= 3);
    // Exercise each manual path before the next 5-second timer can fire.
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F6;
    for (expected, message, code) in [(4, WM_COMMAND, 7107), (5, WM_KEYDOWN, u32::from(VK_F6))] {
        let started = Instant::now();
        send(h, message, code);
        run.until(|r| r.frames() >= expected);
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "Manual advance timed out: {}",
            run.log()
        );
    }
    // Exercise the user-initiated diagnostic and file-copy command on the
    // disposable runner only. Preserve the saved appearance preferences.
    if motion {
        let look = fs::read(state.join("appearance.json")).ok();
        send(h, WM_COMMAND, 7111);
        run.until(|r| r.log().contains("Тест • завершён"));
        assert!(run.log().contains("Тест • Плавно •"));
        assert!(run.log().contains("Тест • Размытие •"));
        assert_eq!(look, fs::read(state.join("appearance.json")).ok());
        assert!(run.frames() >= 7);
        // Verify the saved effect on consecutive *automatic* changes. Do
        // not send Next or reopen diagnostics to prime the second change.
        let before = run.frames();
        run.until(|r| r.frames() >= before + 2);
        let tail = run.log();
        let frames: Vec<_> = tail
            .lines()
            .filter(|line| line.contains("Рабочий стол • кадр "))
            .skip(before)
            .take(2)
            .collect();
        assert_eq!(frames.len(), 2);
        assert!(
            frames
                .iter()
                .all(|line| line.contains("5 с • Размытие") && line.contains(" → ")),
            "{tail}"
        );
        if tail.contains("0x80004001") && tail.contains("AdvanceSlideshow:") {
            assert!(
                frames.iter().all(|line| line.contains("совместимость")),
                "{tail}"
            );
        }
        println!("Verified two consecutive automatic transitions after diagnostics.");
    }
    check_fullscreen(&mut run, read_path);
    unsafe {
        use windows_sys::Win32::{
            System::{DataExchange::*, Ole::CF_HDROP},
            UI::Shell::DragQueryFileW,
        };
        let serial = GetClipboardSequenceNumber();
        send(h, WM_COMMAND, 7110);
        run.until(|_| {
            GetClipboardSequenceNumber() != serial
                && IsClipboardFormatAvailable(CF_HDROP as u32) != 0
        });
        assert_ne!(OpenClipboard(std::ptr::null_mut()), 0);
        let files = GetClipboardData(CF_HDROP as u32);
        let count = DragQueryFileW(files, 0xffff_ffff, std::ptr::null_mut(), 0);
        let mut buf = [0u16; 2048];
        let len = DragQueryFileW(files, 0, buf.as_mut_ptr(), buf.len() as u32);
        CloseClipboard();
        assert_eq!(count, 1);
        let pasted = PathBuf::from(std::ffi::OsString::from_wide(&buf[..len as usize]));
        assert_eq!(pasted, state.join("journal.txt"));
        assert!(fs::read_to_string(pasted).unwrap().contains(if motion {
            "Тест • завершён"
        } else {
            "Рабочий стол • кадр"
        }));
    }
    println!("{}", run.log());
    send(h, WM_COMMAND, 7106); // Disable desktop without touching the lock task
    run.until(|r| r.log().contains("Рабочий стол • показ отключён"));
    let cfg: DesktopSettings =
        serde_json::from_slice(&fs::read(state.join("desktop.json")).unwrap()).unwrap();
    assert!(
        !cfg.enabled && !state.join("config.json").exists() && !state.join("cursor.json").exists()
    );
    send(h, WM_COMMAND, 7104); // Exit
    let deadline = Instant::now() + Duration::from_secs(10);
    while run.app.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "Tray process did not exit");
        sleep(Duration::from_millis(100));
    }
    assert!(run.app.wait().unwrap().success());
    println!(
        "Verified wallpaper, pause, resume, tray, F6, diagnostics, CF_HDROP log, disable and exit."
    );
}
