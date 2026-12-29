use anyhow::{ensure, Context, Result};
use quietframe::*;
use std::{fs, os::windows::process::CommandExt, path::PathBuf, process::Command, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*, System::SystemInformation::GetLocalTime, UI::WindowsAndMessaging::*,
};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn alert(h: HWND, s: &str) {
    unsafe {
        MessageBoxW(
            h,
            wide(s).as_ptr(),
            wide("QuietFrame").as_ptr(),
            MB_ICONWARNING,
        );
    }
}
pub fn data(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("QuietFrame")
        .join(name)
}
pub fn save(name: &str, value: &impl serde::Serialize) -> Result<()> {
    fs::create_dir_all(data(""))?;
    let tmp = data(&format!("{name}.tmp"));
    fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    fs::rename(tmp, data(name))?;
    Ok(())
}
pub fn settings() -> Result<Settings> {
    if data("config.json").exists() {
        let mut s: Settings = serde_json::from_slice(&fs::read(data("config.json"))?)?;
        s.mode = s.mode.min(3);
        s.normalize_timing();
        return Ok(s);
    }
    let mut s = Settings::default();
    if let Ok(old) = fs::read_to_string(data("settings.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(old.trim_start_matches('\u{feff}'))
        {
            if let Some(path) = v["folder"].as_str() {
                s.folders.push(path.into())
            }
            s.ac = v["seconds"].as_u64().unwrap_or(timing::DEFAULT_SECONDS);
            s.timing_version = 0;
            s.normalize_timing();
        }
    }
    Ok(s)
}
pub fn log(msg: &str) {
    let _ = fs::create_dir_all(data(""));
    let file = data("journal.txt");
    if file.metadata().is_ok_and(|m| m.len() > 131072) {
        let _ = fs::rename(&file, data("previous.txt"));
    }
    use std::io::Write;
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) {
        let line = format!(
            "[{:02}:{:02}:{:02}] {}\n",
            t.wHour, t.wMinute, t.wSecond, msg
        );
        let _ = f.write_all(line.as_bytes());
    }
}
fn sys(exe: &str) -> Command {
    let mut cmd = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
            .join("System32")
            .join(exe),
    );
    cmd.creation_flags(0x08000000);
    cmd
}

// User opt-in for the settings icon, independent of the lock-screen task.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const TRAY_VALUE: &str = "QuietFrame Tray";
pub fn tray_at_login() -> Result<bool> {
    use windows_sys::Win32::System::Registry::*;
    let mut bytes = 0;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide(TRAY_VALUE).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut bytes,
        )
    };
    match rc {
        ERROR_SUCCESS => Ok(true),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(false),
        other => Err(std::io::Error::from_raw_os_error(other as i32).into()),
    }
}
pub fn toggle_tray_at_login() -> Result<()> {
    use windows_sys::Win32::System::Registry::*;
    let key = wide(RUN_KEY);
    let value = wide(TRAY_VALUE);
    let enable = !tray_at_login()?;
    let rc = if enable {
        let exe = std::env::current_exe()?;
        ensure!(
            local(&exe),
            "Сначала распакуйте QuietFrame на локальный диск."
        );
        let path = exe.to_str().context("Недопустимый путь к программе")?;
        let command = wide(&format!("\"{path}\" --tray"));
        ensure!(
            command.len() <= 260,
            "Слишком длинный путь для автозапуска. Выберите папку ближе к корню диска."
        );
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) }
    };
    if rc != ERROR_SUCCESS {
        return Err(std::io::Error::from_raw_os_error(rc as i32).into());
    }
    log(if enable {
        "Значок в трее при входе включён"
    } else {
        "Значок в трее при входе отключён"
    });
    Ok(())
}

// Query only the current user's own scheduler entry, without starting a shell.
fn task() -> Result<(String, String)> {
    use windows_sys::Win32::{
        Security::{Authorization::ConvertSidToStringSidW, *},
        System::Threading::*,
    };
    #[repr(C)]
    struct User {
        token: TOKEN_USER,
        sid: [u8; SECURITY_MAX_SID_SIZE as usize],
    }
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut user: User = std::mem::zeroed();
        let mut len = 0;
        let ok = GetTokenInformation(
            token,
            TokenUser,
            (&mut user as *mut User).cast(),
            size_of::<User>() as u32,
            &mut len,
        );
        let error = std::io::Error::last_os_error();
        CloseHandle(token);
        if ok == 0 {
            return Err(error.into());
        }
        let mut ptr = null_mut();
        if ConvertSidToStringSidW(user.token.User.Sid, &mut ptr) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let sid = windows::core::PWSTR(ptr).to_string();
        LocalFree(ptr.cast());
        let sid = sid?;
        Ok((format!("QuietFrame-{sid}"), sid))
    }
}
struct Apartment;
impl Apartment {
    fn enter() -> Result<Self> {
        use windows::Win32::System::Com::*;
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            windows::Win32::System::Com::CoUninitialize();
        }
    }
}
pub fn registered() -> Result<bool> {
    use windows::{
        core::{BSTR, VARIANT},
        Win32::System::{Com::*, TaskScheduler::*},
    };
    let (name, _) = task()?;
    let _com = Apartment::enter()?;
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let empty = VARIANT::default();
        service.Connect(&empty, &empty, &empty, &empty)?;
        let root = service.GetFolder(&BSTR::from("\\"))?;
        match root.GetTask(&BSTR::from(name.as_str())) {
            Ok(job) => Ok(job.Xml()?.to_string().contains("--locked") && job.Enabled()?.as_bool()),
            Err(e) if e.code().0 as u32 == 0x80070002 => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
}
pub fn process_age_ms() -> Option<u64> {
    use windows_sys::Win32::System::{SystemInformation::GetSystemTimeAsFileTime, Threading::*};
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    unsafe {
        let mut start: FILETIME = std::mem::zeroed();
        let (mut exit, mut kernel, mut user, mut now) = (start, start, start, start);
        if GetProcessTimes(
            GetCurrentProcess(),
            &mut start,
            &mut exit,
            &mut kernel,
            &mut user,
        ) == 0
        {
            return None;
        }
        GetSystemTimeAsFileTime(&mut now);
        Some(ticks(now).checked_sub(ticks(start))? / 10000)
    }
}
pub fn register(enable: bool) -> Result<()> {
    let (name, sid) = task()?;
    if !enable {
        ensure!(registered()?, "Задача Rust не найдена");
        let out = sys("schtasks.exe")
            .args(["/Delete", "/TN", &name, "/F"])
            .output()?;
        ensure!(
            out.status.success(),
            "Планировщик не удалил задачу. Код {}",
            out.status
        );
        log("Автозапуск отключён");
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    ensure!(
        local(&exe),
        "Распакуйте QuietFrame.exe в постоянную локальную папку"
    );
    let doc = task_xml(exe.to_str().context("Недопустимый путь")?, &sid);
    let tmp = data("task.xml");
    fs::write(
        &tmp,
        std::iter::once(0xfeffu16)
            .chain(doc.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    )?;
    let result = sys("schtasks.exe")
        .args(["/Create", "/TN", &name, "/F", "/XML"])
        .arg(&tmp)
        .output();
    let _ = fs::remove_file(tmp);
    let out = result?;
    ensure!(
        out.status.success(),
        "Планировщик не создал задачу ({}) • {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    log("Включён запуск при блокировке сеанса");
    Ok(())
}
pub fn pick(owner: HWND, folders: bool) -> Result<Vec<PathBuf>> {
    let _com = Apartment::enter()?;
    use windows::{
        core::w,
        Win32::{System::Com::*, UI::Shell::*},
    };
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let mut options = dialog.GetOptions()?
            | FOS_FORCEFILESYSTEM
            | FOS_ALLOWMULTISELECT
            | FOS_FILEMUSTEXIST
            | FOS_DONTADDTORECENT
            | FOS_NODEREFERENCELINKS;
        if folders {
            options |= FOS_PICKFOLDERS;
            dialog.SetTitle(w!("Добавить папки"))?;
        } else {
            dialog.SetTitle(w!("Добавить фотографии"))?;
            dialog.SetFileTypes(&[Common::COMDLG_FILTERSPEC {
                pszName: w!("Фотографии"),
                pszSpec: w!("*.jpg;*.jpeg;*.png;*.webp;*.bmp"),
            }])?;
        }
        dialog.SetOptions(options)?;
        if let Err(e) = dialog.Show(windows::Win32::Foundation::HWND(owner)) {
            if e.code().0 as u32 == 0x800704c7 {
                return Ok(vec![]);
            }
            return Err(e.into());
        }
        let items = dialog.GetResults()?;
        let mut paths = vec![];
        for i in 0..items.GetCount()? {
            let p = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = p.to_string();
            CoTaskMemFree(Some(p.0.cast()));
            paths.push(PathBuf::from(path?));
        }
        Ok(paths)
    }
}
pub unsafe fn dropped(handle: usize) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
    let drop = handle as HDROP;
    let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
    let mut items = vec![];
    for i in 0..count {
        let n = DragQueryFileW(drop, i, null_mut(), 0);
        let mut buffer = vec![0; n as usize + 1];
        if n > 0 && DragQueryFileW(drop, i, buffer.as_mut_ptr(), n + 1) == n {
            items.push(std::ffi::OsString::from_wide(&buffer[..n as usize]).into());
        }
    }
    DragFinish(drop);
    items
}
pub fn light_system() -> bool {
    use windows_sys::Win32::System::Registry::*;
    let mut light = 0u32;
    let mut len = 4;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut light as *mut u32).cast(),
            &mut len,
        ) == 0
            && light != 0
    }
}
pub fn on_battery() -> bool {
    let mut status = unsafe { std::mem::zeroed() };
    unsafe {
        windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut status) != 0
            && status.ACLineStatus == 0
    }
}
pub fn open(s: &str) {
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            null_mut(),
            std::ptr::null(),
            wide(s).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}
