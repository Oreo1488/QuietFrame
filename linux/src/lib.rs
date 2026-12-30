pub mod desktop;
pub mod integration;
pub mod player;

use anyhow::{ensure, Context, Result};
use quietframe::Settings;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug)]
pub struct Paths {
    pub config: PathBuf,
    pub cache: PathBuf,
    pub lock: PathBuf,
    pub fallback: PathBuf,
    pub helper: PathBuf,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Prefs {
    pub photos: Settings,
    pub smooth: bool,
    #[serde(default)]
    pub blur_transition: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            photos: Settings::default(),
            smooth: true,
            blur_transition: false,
        }
    }
}
impl Paths {
    pub fn find() -> Result<Self> {
        let home = PathBuf::from(env::var_os("HOME").context("HOME не задан")?);
        ensure!(home.is_absolute(), "HOME должен быть абсолютным путём");
        let base = |name: &str, default: &str| {
            env::var_os(name)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(default))
        };
        let conf = base("XDG_CONFIG_HOME", ".config");
        let paths = Self {
            config: conf.join("quietframe"),
            cache: base("XDG_CACHE_HOME", ".cache").join("quietframe"),
            lock: conf.join("hypr/hyprlock.conf"),
            fallback: home.join(".config/omarchy/current/background"),
            helper: home.join(".local/bin/quietframe-frame"),
        };
        for dir in [&paths.config, &paths.cache] {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
            let md = dir.symlink_metadata()?;
            ensure!(md.is_dir(), "Необычный каталог {}", dir.display());
            if md.permissions().mode() & 0o077 != 0 {
                fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
            }
        }
        Ok(paths)
    }
    pub fn prefs(&self) -> Result<Prefs> {
        let path = self.config.join("settings.json");
        if !path.try_exists()? {
            return Ok(Prefs::default());
        }
        let mut prefs: Prefs = read(&path)?;
        prefs.photos.normalize_timing();
        prefs.photos.mode = prefs.photos.mode.min(3);
        Ok(prefs)
    }
    pub fn save_appearance(&self, look: &impl Serialize) -> Result<()> {
        write_json(&self.config.join("appearance.json"), look)
    }
    pub fn save(&self, prefs: &Prefs) -> Result<()> {
        write_json(&self.config.join("settings.json"), prefs)
    }
    pub fn log(&self, s: &str) {
        let file = self.cache.join("journal.log");
        if file.metadata().is_ok_and(|md| md.len() > 131072) {
            let _ = fs::rename(&file, self.cache.join("previous.log"));
        }
        if let Ok(mut f) = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(file)
        {
            let sec = now_ms() / 1000;
            let _ = writeln!(
                f,
                "[{:02}:{:02}:{:02} UTC] {}",
                sec / 3600 % 24,
                sec / 60 % 60,
                sec % 60,
                s
            );
        }
    }
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&fs::read(path).with_context(|| path.display().to_string())?)
        .with_context(|| format!("Не читается {}", path.display()))
}
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    atomic(path, &serde_json::to_vec(value)?, 0o600)
}
fn atomic(path: &Path, bytes: &[u8], mode: u32) -> Result<()> {
    let temp = path.with_extension(format!("qf-{:016x}.tmp", fastrand::u64(..)));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| -> Result<()> {
        file.write_all(bytes)?;
        file.set_permissions(fs::Permissions::from_mode(mode & 0o777))?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
