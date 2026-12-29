use crate::win::*;
use anyhow::{ensure, Result};
use quietframe::{
    timing::{next_frame, Next, Supply},
    *,
};
use std::{
    fs,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering::*},
        mpsc,
    },
    time::{Duration, Instant},
};
use windows::{
    core::HSTRING,
    Storage::StorageFile,
    System::UserProfile::LockScreen,
    Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{
        LibraryLoader::GetModuleHandleW, Power::*, RemoteDesktop::*,
        SystemServices::GUID_SESSION_DISPLAY_STATUS,
    },
    UI::WindowsAndMessaging::*,
};
static ON: AtomicBool = AtomicBool::new(true);
static STOP: AtomicBool = AtomicBool::new(false);
static EVENTS: std::sync::OnceLock<mpsc::Sender<()>> = std::sync::OnceLock::new();
pub(crate) fn locked() -> Result<bool> {
    unsafe {
        let mut p = null_mut();
        let mut len = 0;
        ensure!(
            WTSQuerySessionInformationW(
                null_mut(),
                WTS_CURRENT_SESSION,
                WTSSessionInfoEx,
                &mut p,
                &mut len
            ) != 0,
            "Ошибка WTS • {}",
            GetLastError()
        );
        let flags = if !p.is_null() && len as usize >= size_of::<WTSINFOEXW>() {
            let info = &*p.cast::<WTSINFOEXW>();
            if info.Level == 1 {
                Some(info.Data.WTSInfoExLevel1.SessionFlags)
            } else {
                None
            }
        } else {
            None
        };
        WTSFreeMemory(p.cast());
        match flags {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => anyhow::bail!("Неизвестное состояние сеанса Windows"),
        }
    }
}
unsafe extern "system" fn events(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_WTSSESSION_CHANGE if w as u32 == WTS_SESSION_UNLOCK => {
            STOP.store(true, Release);
            if let Some(tx) = EVENTS.get() {
                let _ = tx.send(());
            }
        }
        WM_POWERBROADCAST if w as u32 == PBT_POWERSETTINGCHANGE && l != 0 => {
            let change = &*(l as *const POWERBROADCAST_SETTING);
            if change.DataLength == 4
                && change.PowerSetting.data1 == GUID_SESSION_DISPLAY_STATUS.data1
            {
                let on = change.Data[0] != 0;
                if ON.swap(on, AcqRel) != on {
                    if let Some(tx) = EVENTS.get() {
                        let _ = tx.send(());
                    }
                }
            }
            return 1;
        }
        _ => {}
    }
    DefWindowProcW(h, msg, w, l)
}
pub fn run() -> Result<()> {
    unsafe {
        if !locked()? {
            log("Нет подтверждения блокировки WTS. Показ не запущен.");
            return Ok(());
        }
        let (tx, rx) = mpsc::channel();
        let _ = EVENTS.set(tx);
        let name = wide("QuietFrameSession");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(events),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            0,
            name.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        ensure!(!h.is_null(), "Не создано окно уведомлений");
        if WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION) == 0 {
            log("WTS • проверка перед каждым кадром")
        }
        let power = RegisterPowerSettingNotification(h, &GUID_SESSION_DISPLAY_STATUS, 0);
        if power == 0 {
            log("Дисплей • события недоступны")
        }
        let handle = h as usize;
        let thread = std::thread::spawn(move || {
            let result = slideshow(rx);
            PostMessageW(handle as HWND, WM_APP, 0, 0);
            result
        });
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_APP {
                break;
            }
            DispatchMessageW(&msg);
        }
        STOP.store(true, Release);
        let _ = EVENTS.get().unwrap().send(());
        WTSUnRegisterSessionNotification(h);
        if power != 0 {
            UnregisterPowerSettingNotification(power);
        }
        DestroyWindow(h);
        thread.join().unwrap()
    }
}
// Give Windows distinct paths and retain the active image through the handoff.
// Only delete this process's own successfully created temporary files.
struct PendingFrame(std::path::PathBuf);
impl Drop for PendingFrame {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.0) {
            log(&format!("Не удалось удалить временный кадр • {error}"));
        }
    }
}
fn show(photo: &Photo, cfg: &Settings, current: &mut Option<PendingFrame>) -> Result<bool> {
    ensure!(local(&photo.path), "Файл недоступен");
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let frame = render(&photo.path, width as u32, height as u32, cfg)?;
    if STOP.load(Acquire) || !ON.load(Acquire) || !locked()? {
        return Ok(false);
    }
    let path = data(&format!("frame-{:016x}.jpg", fastrand::u64(..)));
    let target = fs::File::create_new(&path)?;
    let temp = PendingFrame(path);
    let mut out = std::io::BufWriter::new(target);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 91).encode_image(&frame)?;
    use std::io::Write;
    out.flush()?;
    drop(out);
    drop(frame);
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(temp.0.as_os_str()))?.get()?;
    if STOP.load(Acquire) || !ON.load(Acquire) || !locked()? {
        return Ok(false);
    }
    LockScreen::SetImageFileAsync(&file)?.get()?;
    *current = Some(temp);
    Ok(true)
}
fn slideshow(rx: mpsc::Receiver<()>) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let cfg = settings()?;
    let mut cursor: Cursor = fs::read(data("cursor.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    log(&format!(
        "Сеанс заблокирован • сеть {} с, батарея {} с",
        cfg.ac, cfg.battery
    ));
    let mut current: Option<PendingFrame> = None;
    let mut paused = false;
    let mut order = Vec::new().into_iter();
    let mut photos = vec![];
    let mut errors = 0;
    // Let the display notification arrive before decoding a photo.
    let _ = rx.recv_timeout(Duration::from_millis(450));
    while !STOP.load(Acquire) && locked()? {
        if !ON.load(Acquire) {
            if !paused {
                log("Пауза • дисплей выключен");
                paused = true;
            }
            let _ = rx.recv_timeout(Duration::from_secs(300));
            continue;
        }
        if paused {
            log("Дисплей включён • продолжаю показ");
            paused = false;
        }
        let start = Instant::now();
        if order.len() == 0 {
            photos = scan(&cfg);
            photos.retain(|p| {
                !cfg.exclude.contains(&p.path)
                    && current.as_ref().is_none_or(|frame| frame.0 != p.path)
            });
            ensure!(!photos.is_empty(), "Нет доступных фотографий");
            order = cursor.order(&photos, cfg.random).into_iter();
        }
        let mut power = unsafe { std::mem::zeroed() };
        let battery = unsafe { GetSystemPowerStatus(&mut power) } != 0 && power.ACLineStatus == 0;
        let source = if battery {
            Supply::Battery
        } else {
            Supply::Mains
        };
        let i = order.next().unwrap();
        let photo = &photos[i];
        match show(photo, &cfg, &mut current) {
            Ok(false) => {
                order = vec![].into_iter();
                continue;
            }
            Ok(true) => {
                errors = 0;
                log(&format!(
                    "Кадр принят Windows • фото {} из {} • {} • интервал {} с",
                    i + 1,
                    photos.len(),
                    if battery {
                        "батарея"
                    } else {
                        "сеть"
                    },
                    cfg.interval(source)
                ));
            }
            Err(e) => {
                errors += 1;
                log(&format!("Кадр {} пропущен • {e:#}", i + 1));
            }
        }
        cursor.advance(&photo.path);
        if let Err(e) = save("cursor.json", &cursor) {
            // Losing resume state must not interrupt the current slideshow.
            log(&format!("Не удалось запомнить порядок • {e:#}"));
        }
        match next_frame(
            &cfg,
            source,
            power.BatteryLifePercent,
            photos.len(),
            errors,
            start.elapsed(),
        ) {
            Next::Wait(delay) => {
                let _ = rx.recv_timeout(delay);
            }
            Next::LowBattery => {
                log(&format!(
                    "Один кадр • экономия при заряде {}%",
                    power.BatteryLifePercent
                ));
                return Ok(());
            }
            Next::OnlyPhoto => {
                log("Показ завершён • доступно только одно фото");
                return Ok(());
            }
            Next::TooManyErrors => {
                log("Показ остановлен • серия ошибок при смене фото");
                return Ok(());
            }
        }
    }
    log("Показ завершён • сеанс разблокирован");
    Ok(())
}
