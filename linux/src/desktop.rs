//! The desktop uses its own preferences and cursor. It never writes an
//! image to the Hyprlock cache or changes Omarchy's current/background.
pub mod fullscreen;
use crate::{player, read, write_json, Paths, Prefs};
use anyhow::{bail, ensure, Context, Result};
use quietframe::{local, render, scan, Cursor, Photo};
use serde::{Deserialize, Serialize};
use std::{fs, os::unix::fs::MetadataExt, path::Path, time::Duration};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Desktop {
    pub enabled: bool,
    pub pause_fullscreen: bool,
    pub prefs: Prefs,
}

impl Default for Desktop {
    fn default() -> Self {
        Self {
            enabled: false,
            pause_fullscreen: true,
            prefs: Prefs::default(),
        }
    }
}

impl Paths {
    pub fn desktop(&self) -> Result<Option<Desktop>> {
        let file = self.config.join("desktop.json");
        if !file.try_exists()? {
            return Ok(None);
        }
        let mut cfg: Desktop = read(&file)?;
        cfg.prefs.photos.normalize_timing();
        cfg.prefs.photos.mode = cfg.prefs.photos.mode.min(3);
        Ok(Some(cfg))
    }
    pub fn save_desktop(&self, d: &Desktop) -> Result<()> {
        write_json(&self.config.join("desktop.json"), d)
    }
    pub fn first_desktop(&self, lock: &Prefs) -> Result<Desktop> {
        if let Some(d) = self.desktop()? {
            return Ok(d);
        }
        let desktop = Desktop {
            prefs: lock.clone(),
            ..Desktop::default()
        };
        self.save_desktop(&desktop)?;
        Ok(desktop)
    }
    pub fn startup_path(&self) -> std::path::PathBuf {
        self.config
            .parent()
            .unwrap()
            .join("autostart/io.github.Oreo1488.QuietFrame.desktop")
    }
    pub fn startup(&self, enable: bool) -> Result<()> {
        let dest = self.startup_path();
        let marker = "X-QuietFrame-Managed=true";
        if dest.is_symlink() || dest.try_exists()? {
            ensure!(
                dest.symlink_metadata()?.is_file()
                    && fs::read_to_string(&dest)?.lines().any(|s| s == marker),
                "В автозапуске уже есть сторонний файл QuietFrame. Он сохранён."
            );
            if !enable {
                fs::remove_file(dest)?;
                return Ok(());
            }
        } else if !enable {
            return Ok(());
        }
        let exe = self.helper.with_file_name("quietframe");
        ensure!(
            exe.is_file() && exe.metadata()?.mode() & 0o111 != 0,
            "Сначала запустите ./install.sh"
        );
        let path = exe.to_str().context("Нужен путь в UTF-8")?;
        ensure!(
            !path.contains(['\n', '\r', '"', '\\', '`', '$']),
            "Неподдерживаемый путь к приложению"
        );
        fs::create_dir_all(dest.parent().unwrap())?;
        let entry=format!("[Desktop Entry]\nType=Application\nName=QuietFrame\nExec=\"{}\" --tray\nIcon=quietframe\nTerminal=false\n{marker}\n",path.replace('%',"%%"));
        crate::atomic(&dest, entry.as_bytes(), 0o600)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pause {
    Lock,
    Display,
    Battery,
    Fullscreen,
}

fn locked(proc: &Path, uid: u32) -> bool {
    let Ok(entries) = fs::read_dir(proc) else {
        return true;
    };
    entries.flatten().any(|e| {
        e.file_name()
            .as_encoded_bytes()
            .first()
            .is_some_and(u8::is_ascii_digit)
            && e.metadata().is_ok_and(|m| m.uid() == uid)
            && fs::read_to_string(e.path().join("comm")).is_ok_and(|name| name.trim() == "hyprlock")
    })
}

fn pause(pause_fullscreen: bool) -> Option<Pause> {
    if locked(Path::new("/proc"), unsafe { libc::geteuid() }) {
        return Some(Pause::Lock);
    }
    if pause_fullscreen && fullscreen::active() {
        return Some(Pause::Fullscreen);
    }
    if player::screen() == Some((0, 0)) {
        return Some(Pause::Display);
    }
    None
}

pub enum Step {
    Wait(Pause),
    Frame {
        pixels: image::RgbaImage,
        interval: Duration,
        single: bool,
        low: bool,
    },
}

pub struct Sequence {
    prefs: Prefs,
    cursor: Cursor,
    photos: Vec<Photo>,
    order: std::vec::IntoIter<usize>,
    shown: bool,
}
impl Sequence {
    pub fn new(p: &Paths, prefs: Prefs) -> Self {
        let cursor = read(&p.cache.join("desktop-cursor.json")).unwrap_or_default();
        Self {
            prefs,
            cursor,
            photos: vec![],
            order: Vec::new().into_iter(),
            shown: false,
        }
    }
    // Commit only frames accepted by the still-active GTK playback task.
    pub fn commit(&mut self, p: &Paths) -> Result<()> {
        // A decoded frame stays at the front until the entire transition
        // succeeds. A cancelled fade/blur retries exactly the same photo.
        let index = self.order.next().context("Пустая очередь рабочего стола")?;
        self.cursor.advance(&self.photos[index].path);
        self.shown = true;
        write_json(&p.cache.join("desktop-cursor.json"), &self.cursor)
    }
    pub fn step(&mut self, size: (u32, u32), pause_fullscreen: bool) -> Result<Step> {
        let charge = player::battery(Path::new("/sys/class/power_supply"));
        self.advance(size, charge, || pause(pause_fullscreen))
    }
    fn advance(
        &mut self,
        size: (u32, u32),
        charge: Option<u8>,
        check: impl Fn() -> Option<Pause>,
    ) -> Result<Step> {
        if let Some(reason) = check() {
            return Ok(Step::Wait(reason));
        }
        let cfg = &self.prefs.photos;
        let low = cfg.save_power && charge.is_some_and(|c| c <= 15);
        if self.shown && low {
            return Ok(Step::Wait(Pause::Battery));
        }
        let interval = Duration::from_secs(if charge.is_some() {
            cfg.battery
        } else {
            cfg.ac
        });
        for _ in 0..2 {
            if self.order.len() == 0 {
                self.photos = scan(cfg);
                self.photos
                    .retain(|f| !cfg.exclude.contains(&f.path) && f.path.to_str().is_some());
                if self.photos.is_empty() {
                    break;
                }
                self.order = self.cursor.order(&self.photos, cfg.random).into_iter();
            }
            while let Some(&idx) = self.order.as_slice().first() {
                let path = &self.photos[idx].path;
                let pixels = if local(path) && path.is_file() {
                    render(path, size.0, size.1, cfg).ok()
                } else {
                    None
                };
                // A lock or DPMS change during a long decode must not consume a frame.
                if pixels.is_some() {
                    if let Some(reason) = check() {
                        return Ok(Step::Wait(reason));
                    }
                }
                if let Some(rgb) = pixels {
                    // Cairo RGB24 on x86_64 is a four-byte native-endian BGRX pixel.
                    let mut pixels = image::DynamicImage::ImageRgb8(rgb).into_rgba8();
                    for pixel in pixels.as_mut().chunks_exact_mut(4) {
                        pixel.swap(0, 2);
                    }
                    return Ok(Step::Frame {
                        pixels,
                        interval,
                        low,
                        single: self.photos.len() == 1,
                    });
                }
                self.order.next();
                self.cursor.advance(path);
            }
        }
        bail!("Нет доступных фото для рабочего стола")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, os::unix::fs::PermissionsExt, path::PathBuf};

    struct Profile(PathBuf);
    impl Profile {
        fn new() -> Self {
            let dir =
                std::env::temp_dir().join(format!("QuietFrame desktop {:x}", fastrand::u64(..)));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
        fn paths(&self) -> Paths {
            let config = self.0.join("config/quietframe");
            let cache = self.0.join("cache");
            for dir in [&config, &cache] {
                fs::create_dir_all(dir).unwrap();
            }
            Paths {
                config,
                cache,
                helper: self.0.join("quietframe-frame"),
                fallback: self.0.join("background"),
                lock: self.0.join("hyprlock.conf"),
            }
        }
    }
    impl Drop for Profile {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn existing_desktop_defaults_to_auto_pause_without_modifying_lock() -> Result<()> {
        let pdir = Profile::new();
        let p = pdir.paths();
        fs::write(
            p.config.join("desktop.json"),
            r#"{"enabled":true,"prefs":{"photos":{"ac":35},"smooth":true}}"#,
        )?;
        let mut d = p.desktop()?.unwrap();
        assert!(d.enabled && d.pause_fullscreen);
        d.pause_fullscreen = false;
        p.save_desktop(&d)?;
        let d = p.desktop()?.unwrap();
        assert!(!d.pause_fullscreen);
        assert_eq!(d.prefs.photos.ac, 35);
        assert!(!p.config.join("settings.json").exists());
        Ok(())
    }

    #[test]
    fn opt_in_and_only_copy_lock_profile_once() -> Result<()> {
        let dir = Profile::new();
        let p = dir.paths();
        let mut lock = Prefs::default();
        lock.photos.folders.push(dir.0.join("private"));
        lock.photos.ac = 40;
        p.save(&lock)?;
        assert!(p.desktop()?.is_none());
        let mut d = p.first_desktop(&lock)?;
        assert!(!d.enabled);
        assert!(d.pause_fullscreen);
        assert_eq!(d.prefs.photos, lock.photos);
        d.enabled = true;
        d.prefs.photos.folders.clear();
        d.prefs.photos.ac = 5;
        p.save_desktop(&d)?;
        let saved = p.first_desktop(&lock)?;
        assert!(saved.enabled && saved.prefs.photos.folders.is_empty());
        assert_eq!(saved.prefs.photos.ac, 5);
        assert_eq!(p.prefs()?.photos, lock.photos);
        assert!(!p.lock.exists() && !p.fallback.exists());
        Ok(())
    }

    #[test]
    fn startup_preserves_manual_entries_and_links() -> Result<()> {
        let dir = Profile::new();
        let p = dir.paths();
        let exe = dir.0.join("quietframe");
        fs::write(&exe, "")?;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755))?;
        p.startup(true)?;
        let path = p.startup_path();
        assert!(fs::read_to_string(&path)?.contains(&format!("Exec=\"{}\" --tray", exe.display())));
        p.startup(false)?;
        assert!(!path.exists());
        fs::write(&path, "custom")?;
        assert!(p.startup(true).is_err() && p.startup(false).is_err());
        assert_eq!(fs::read_to_string(&path)?, "custom");
        fs::remove_file(&path)?;
        std::os::unix::fs::symlink("missing", &path)?;
        assert!(p.startup(true).is_err() && path.is_symlink());
        Ok(())
    }

    #[test]
    fn check_lock_only_for_current_user() -> Result<()> {
        let dir = Profile::new();
        let uid = dir.0.metadata()?.uid();
        fs::create_dir(dir.0.join("123"))?;
        fs::write(dir.0.join("123/comm"), "hyprlock\n")?;
        assert!(locked(&dir.0, uid));
        assert!(!locked(&dir.0, uid.wrapping_add(1)));
        fs::write(dir.0.join("123/comm"), "swaybg\n")?;
        assert!(!locked(&dir.0, uid));
        Ok(())
    }

    #[test]
    fn pauses_do_not_consume_photos_and_resume_uses_desktop_cursor() -> Result<()> {
        let dir = Profile::new();
        let p = dir.paths();
        let mut pref = Prefs::default();
        pref.photos.folders.push(dir.0.clone());
        pref.photos.random = false;
        pref.photos.battery = 37;
        pref.photos.exclude.insert(dir.0.join("2.png"));
        fs::write(dir.0.join("0.png"), "invalid")?;
        for i in 1..=3 {
            image::RgbImage::from_pixel(24, 16, image::Rgb([50 * i, 60, 70]))
                .save(dir.0.join(format!("{i}.png")))?;
        }
        let mut seq = Sequence::new(&p, pref.clone());
        let size = (24, 16);
        assert!(matches!(
            seq.advance(size, None, || Some(Pause::Lock))?,
            Step::Wait(Pause::Lock)
        ));
        let after_decode = Cell::new(false);
        assert!(matches!(
            seq.advance(size, None, || after_decode
                .replace(true)
                .then_some(Pause::Display))?,
            Step::Wait(Pause::Display)
        ));
        let Step::Frame {
            pixels,
            interval,
            low,
            ..
        } = seq.advance(size, Some(15), || None)?
        else {
            panic!()
        };
        assert_eq!(pixels.get_pixel(0, 0).0, [70, 60, 50, 255]);
        assert_eq!(interval, Duration::from_secs(37));
        assert!(low);
        // Interrupt between decoding and committing the first frame.
        assert!(matches!(
            seq.advance(size, None, || Some(Pause::Fullscreen))?,
            Step::Wait(Pause::Fullscreen)
        ));
        let Step::Frame { pixels: retry, .. } = seq.advance(size, None, || None)? else {
            panic!()
        };
        assert_eq!(pixels, retry);
        assert!(!p.cache.join("desktop-cursor.json").exists());
        seq.commit(&p)?;
        assert!(matches!(
            seq.advance(size, Some(12), || None)?,
            Step::Wait(Pause::Battery)
        ));
        let mut resumed = Sequence::new(&p, pref);
        let Step::Frame {
            pixels,
            interval,
            low,
            ..
        } = resumed.advance(size, None, || None)?
        else {
            panic!()
        };
        assert_eq!(pixels.get_pixel(0, 0).0, [70, 60, 150, 255]);
        assert_eq!(interval, Duration::from_secs(5));
        assert!(!low);
        Ok(())
    }
}
