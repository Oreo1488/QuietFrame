//! Windows' real slideshow, controlled by the same worker as the photo queue.
//! No injected desktop windows or writes to Explorer's registry keys.
use super::{data, log, spi, Shell, SLOTS};
use anyhow::{bail, ensure, Context, Result};
use quietframe::transition::forward;
use std::{
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows::{
    core::{PCWSTR, PWSTR},
    Win32::{
        System::Com::*,
        UI::Shell::{Common::ITEMIDLIST, *},
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};

// Keep the shell's independent clock out of the way. QuietFrame advances on
// its own 5–3600 s schedule and freezes the wallpaper on pause/disable/exit.
const DAY: u32 = 86_400_000;

fn path(slot: usize) -> Vec<u16> {
    data(SLOTS[slot])
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect()
}

struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
struct Item(*mut ITEMIDLIST);
impl Drop for Item {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}
struct StringPtr(PWSTR);
impl StringPtr {
    fn as_pcwstr(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }
}
impl Drop for StringPtr {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.as_ptr().cast())) }
    }
}

fn album(count: usize, old: usize) -> Result<IShellItemArray> {
    let mut items = Vec::with_capacity(count);
    // Start the array with the already visible image. Rotating it preserves
    // the forward/backward order between all other slots.
    for offset in 0..count {
        let slot = (old + offset) % count;
        let mut pidl = null_mut();
        unsafe { SHParseDisplayName(PCWSTR(path(slot).as_ptr()), None, &mut pidl, 0, None) }
            .context("SHParseDisplayName")?;
        ensure!(!pidl.is_null(), "Пустой идентификатор фотографии");
        items.push(Item(pidl));
    }
    let ids: Vec<_> = items.iter().map(|item| item.0.cast_const()).collect();
    unsafe { SHCreateShellItemArrayFromIDLists(&ids) }.context("Список фотографий Windows")
}

struct Session {
    monitor: StringPtr,
    count: usize,
    options: DESKTOP_SLIDESHOW_OPTIONS,
    tick: u32,
    last: usize,
}

pub(super) struct Desktop {
    api: IDesktopWallpaper,
    session: Option<Session>,
    // Release interfaces on this same worker before the COM apartment.
    _com: Com,
}

impl Desktop {
    fn current(&self, state: &Session) -> Result<Option<usize>> {
        // NULL returns S_FALSE during slideshows. Ask for this specific display.
        let raw = StringPtr(
            unsafe { self.api.GetWallpaper(state.monitor.as_pcwstr()) }.context("GetWallpaper")?,
        );
        if raw.0.is_null() {
            return Ok(None);
        }
        let file = PathBuf::from(std::ffi::OsString::from_wide(unsafe { raw.0.as_wide() }));
        Ok(SLOTS[..state.count].iter().position(|&name| {
            file.as_os_str()
                .eq_ignore_ascii_case(data(name).as_os_str())
        }))
    }

    fn api_owns_album(&self) -> Option<bool> {
        unsafe {
            let items = self.api.GetSlideshow().ok()?;
            let file = StringPtr(
                items
                    .GetItemAt(0)
                    .ok()?
                    .GetDisplayName(SIGDN_FILESYSPATH)
                    .ok()?,
            );
            if file.0.is_null() {
                return None;
            }
            let first = std::ffi::OsString::from_wide(file.0.as_wide());
            Some(
                SLOTS
                    .iter()
                    .any(|name| first.eq_ignore_ascii_case(data(name).as_os_str())),
            )
        }
    }
}
impl Shell for Desktop {
    fn new() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() }.context("COM")?;
        let com = Com;
        let api = unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
            .context("IDesktopWallpaper")?;
        Ok(Self {
            api,
            session: None,
            _com: com,
        })
    }

    fn prepare(&mut self, count: usize, old: usize) -> Result<()> {
        ensure!(
            unsafe { GetSystemMetrics(SM_CMONITORS) } == 1,
            "Несколько дисплеев"
        );
        if let Some(state) = self.session.as_ref() {
            if state.count == count {
                ensure!(
                    unsafe { self.api.GetStatus()? }.0 & DSS_SLIDESHOW.0 != 0,
                    "Windows остановила слайд-шоу"
                );
                ensure!(self.current(state)? == Some(old), "Фон изменён вне очереди");
                return Ok(());
            }
            self.stop();
        }
        let items = album(count, old)?;
        unsafe {
            let monitor = (0..self.api.GetMonitorDevicePathCount()?)
                .find_map(|index| {
                    let name = StringPtr(self.api.GetMonitorDevicePathAt(index).ok()?);
                    if name.0.is_null() {
                        return None;
                    }
                    let rect = self.api.GetMonitorRECT(name.as_pcwstr()).ok()?;
                    (rect.right > rect.left && rect.bottom > rect.top).then_some(name)
                })
                .context("Нет активного монитора")?;
            let mut options = DESKTOP_SLIDESHOW_OPTIONS(0);
            let mut tick = 0;
            self.api
                .GetSlideshowOptions(&mut options, &mut tick)
                .context("GetSlideshowOptions")?;
            self.api.SetSlideshow(&items).context("SetSlideshow")?;
            self.session = Some(Session {
                monitor,
                count,
                options,
                tick,
                last: old,
            });
            self.api
                .SetSlideshowOptions(DESKTOP_SLIDESHOW_OPTIONS(0), DAY)
                .context("SetSlideshowOptions")?;
            let start = Instant::now();
            let mut status = self.api.GetStatus()?.0;
            while status & DSS_SLIDESHOW.0 == 0 && start.elapsed() < Duration::from_millis(450) {
                std::thread::sleep(Duration::from_millis(40));
                status = self.api.GetStatus()?.0;
            }
            ensure!(
                status & DSS_SLIDESHOW.0 != 0 && status & DSS_DISABLED_BY_REMOTE_SESSION.0 == 0,
                "Слайд-шоу Windows недоступно, статус {status}"
            );
            let mut applied = DESKTOP_SLIDESHOW_OPTIONS(0);
            let mut actual = 0;
            self.api.GetSlideshowOptions(&mut applied, &mut actual)?;
            ensure!(
                applied.0 == 0 && actual > 3_600_000,
                "Конфликт таймеров Windows"
            );
        }
        log(&format!(
            "Рабочий стол • SetSlideshow • файлов {count} • таймер QuietFrame"
        ));
        Ok(())
    }

    // The visual effect isn't part of the API contract. Only report the
    // target as confirmed when the monitor actually returns our chosen file.
    fn show(&mut self, target: usize) -> Result<&'static str> {
        let state = self.session.as_ref().context("Слайд-шоу не запущено")?;
        let start = Instant::now();
        let from = loop {
            if let Some(slot) = self.current(state)? {
                break slot;
            }
            if start.elapsed() >= Duration::from_millis(400) {
                bail!("Windows не сообщила текущее фото");
            }
            std::thread::sleep(Duration::from_millis(35));
        };
        if let Some(next) = forward(from, target, state.count) {
            let dir = if next { DSD_FORWARD } else { DSD_BACKWARD };
            // The backend is single-display only. Let the shell choose its
            // scheduled monitor. Some builds reject an explicit ID with
            // E_NOTIMPL. GetWallpaper still requires the real ID to verify.
            unsafe { self.api.AdvanceSlideshow(PCWSTR::null(), dir) }
                .context("AdvanceSlideshow")?;
            let start = Instant::now();
            while self.current(state)? != Some(target) {
                if start.elapsed() >= Duration::from_millis(700) {
                    bail!("GetWallpaper не подтвердил смену");
                }
                std::thread::sleep(Duration::from_millis(35));
            }
        } else {
            ensure!(target == from, "Недопустимый номер слайда");
        }
        if target < 2 {
            self.session.as_mut().unwrap().last = target;
        }
        Ok(if from == target {
            "SetSlideshow ✓"
        } else {
            "AdvanceSlideshow ✓"
        })
    }

    fn still(&self, slot: usize) -> Result<()> {
        unsafe {
            self.api
                .SetWallpaper(PCWSTR::null(), PCWSTR(path(slot).as_ptr()))
        }
        .context("SetWallpaper")
    }

    fn stop(&mut self) {
        let Some(state) = self.session.take() else {
            return;
        };
        // Do not undo a wallpaper selected independently in Personalization.
        if matches!(self.current(&state), Ok(None)) && self.api_owns_album() == Some(false) {
            return;
        }
        if let Err(err) = self.still(state.last).or_else(|_| spi(state.last)) {
            log(&format!(
                "Рабочий стол • не удалось закрепить фон • {err:#}"
            ));
        }
        // On remaining slideshow state ask the legacy API to pin one image too.
        if unsafe { self.api.GetStatus() }.is_ok_and(|flags| flags.0 & DSS_SLIDESHOW.0 != 0)
            && self.api_owns_album() == Some(true)
        {
            if let Err(e) = spi(state.last) {
                log(&format!("Рабочий стол • остановка • {e:#}"));
            }
        }
        if state.tick != 0 {
            if let Err(err) = unsafe { self.api.SetSlideshowOptions(state.options, state.tick) } {
                log(&format!("Рабочий стол • таймер Windows • {err}"));
            }
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        self.stop();
    }
}
