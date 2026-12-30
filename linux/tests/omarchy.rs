use quietframe_omarchy::{integration, player, Prefs};
use std::{
    fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::PathBuf,
    process::{Command, Output},
    time::{Duration, Instant},
};

const CONF: &str = "source = ~/theme.conf\n\
general {\n  ignore_empty_input = true\n}\n\
background {\n  monitor =\n  path = ~/wall.jpg\n  color = $color\n  blur_passes = 3\n}\n\
animations {\n  enabled = false\n}\n\
input-field {\n  placeholder_text = Password\n}\nauth {\n  fingerprint:enabled = true\n}\n";

struct Profile(PathBuf);
impl Profile {
    fn new() -> Self {
        let p = Self(std::env::temp_dir().join(format!("quietframe test {:x}", fastrand::u64(..))));
        fs::create_dir(&p.0).unwrap();
        for dir in [
            ".config/hypr",
            ".local/bin",
            "Фотографии",
            ".config/quietframe",
        ] {
            fs::create_dir_all(p.0.join(dir)).unwrap();
        }
        symlink(
            env!("CARGO_BIN_EXE_quietframe-frame"),
            p.0.join(".local/bin/quietframe-frame"),
        )
        .unwrap();
        fs::write(p.conf(), CONF).unwrap();
        fs::set_permissions(p.conf(), fs::Permissions::from_mode(0o640)).unwrap();
        p
    }
    fn conf(&self) -> PathBuf {
        self.0.join(".config/hypr/hyprlock.conf")
    }
    fn cache(&self, name: &str) -> PathBuf {
        self.0.join(".cache/quietframe").join(name)
    }
    fn run(&self, bin: &str, args: &[&str]) -> Output {
        Command::new(bin)
            .env_clear()
            .env("HOME", &self.0)
            .env("PATH", self.0.join(".local/bin"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn app(&self, args: &[&str]) -> Output {
        self.run(env!("CARGO_BIN_EXE_quietframe"), args)
    }
    fn ok(&self, args: &[&str]) -> String {
        let output = self.app(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }
    fn photo(&self, name: &str, rgb: [u8; 3]) {
        image::RgbImage::from_pixel(24, 16, image::Rgb(rgb))
            .save(self.0.join("Фотографии").join(name))
            .unwrap();
    }
    fn tick(&self) -> PathBuf {
        let result = self.run(env!("CARGO_BIN_EXE_quietframe-frame"), &[]);
        assert!(result.status.success());
        PathBuf::from(String::from_utf8(result.stdout).unwrap().trim_end())
    }
    fn wait_ready(&self) {
        let start = Instant::now();
        loop {
            if let Ok(bytes) = fs::read(self.cache("state.json")) {
                let state: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                if state["ready"] == true {
                    break;
                }
            }
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "prefetch timed out"
            );
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    fn advance(&self) {
        let path = self.cache("state.json");
        let mut state: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        state["shown"] = 1.into();
        fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn omarchy_keeps_auth_and_theme_and_accepts_two_intervals() {
    let mut settings = Prefs::default();
    settings.photos.battery = 12;
    settings.photos.ac = 8;
    let patched = integration::patch(CONF, &settings).unwrap();
    assert!(patched.starts_with("source = ~/theme.conf"));
    assert!(patched.ends_with(&CONF[CONF.find("input-field").unwrap()..]));
    assert!(patched.contains("reload_time = 4"));
    assert!(patched.contains("enabled = true"));
    assert!(!patched.contains("path = "));
    assert_eq!(patched.matches("reload_cmd").count(), 1);
    assert!(integration::patch(&patched, &settings).is_err());
    for bad in [
        &format!("{CONF}background {{\n}}\n"),
        &CONF.replace("monitor =", "monitor = HDMI-A-1"),
        &CONF.replace("input-field", "label"),
        &CONF.replace("}\n", ""),
    ] {
        assert!(integration::patch(bad, &settings).is_err());
    }
}

#[test]
fn three_frames_skip_bad_files_and_preserve_case_and_permissions() {
    let p = Profile::new();
    p.photo("a.png", [225, 10, 10]);
    p.photo("A.png", [10, 10, 225]);
    p.photo("ignore.png", [0, 100, 0]);
    fs::write(p.0.join("Фотографии/0.png"), b"bad data").unwrap();
    symlink(p.0.join("Фотографии"), p.0.join("Фотографии/loop")).unwrap();
    let mut prefs = Prefs::default();
    prefs.photos.random = false;
    prefs
        .photos
        .exclude
        .insert(p.0.join("Фотографии/ignore.png"));
    fs::write(
        p.0.join(".config/quietframe/settings.json"),
        serde_json::to_vec(&prefs).unwrap(),
    )
    .unwrap();
    p.ok(&["--enable", "Фотографии"]);
    p.ok(&["--enable"]);
    assert_eq!(p.ok(&["--status"]), "enabled");
    assert!(fs::read_to_string(p.conf())
        .unwrap()
        .contains("reload_time = 5"));
    let first = p.tick();
    let first_bytes = fs::read(&first).unwrap();
    p.wait_ready();
    assert_eq!(p.tick(), first);
    p.advance();
    let second = p.tick();
    assert_ne!(first, second);
    assert_ne!(first_bytes, fs::read(&second).unwrap());
    p.wait_ready();
    p.advance();
    assert_eq!(first, p.tick());
    assert_eq!(first_bytes, fs::read(&first).unwrap());
    p.wait_ready();
    p.ok(&["--disable"]);
    assert_eq!(p.ok(&["--status"]), "disabled");
    assert_eq!(fs::read_to_string(p.conf()).unwrap(), CONF);
    assert_eq!(
        fs::metadata(p.conf()).unwrap().permissions().mode() & 0o777,
        0o640
    );
    assert!(!first.exists() && !second.exists());
}

#[test]
fn no_write_on_empty_folder_symbolic_link_or_external_edits() {
    let p = Profile::new();
    assert!(!p.app(&["--enable", "Фотографии"]).status.success());
    assert_eq!(fs::read_to_string(p.conf()).unwrap(), CONF);
    p.photo("a.png", [0, 0, 0]);
    fs::rename(p.conf(), p.0.join("original")).unwrap();
    symlink(p.0.join("original"), p.conf()).unwrap();
    assert!(!p.app(&["--enable", "Фотографии"]).status.success());
    fs::rename(p.0.join("original"), p.conf()).unwrap();
    p.ok(&["--enable", "Фотографии"]);
    let changed = format!("{}# user edit\n", fs::read_to_string(p.conf()).unwrap());
    fs::write(p.conf(), &changed).unwrap();
    assert!(!p.app(&["--disable"]).status.success());
    assert!(!p.app(&["--enable"]).status.success());
    assert_eq!(fs::read_to_string(p.conf()).unwrap(), changed);
    assert_eq!(
        fs::read_to_string(p.0.join(".config/quietframe/hyprlock.conf.before")).unwrap(),
        CONF
    );
}

#[test]
fn discharging_laptop_only() {
    let p = Profile::new();
    let bat = p.0.join("BAT0");
    fs::create_dir(&bat).unwrap();
    for (k, v) in [
        ("type", "Battery"),
        ("status", "Discharging"),
        ("scope", "Device"),
        ("capacity", "15\n"),
    ] {
        fs::write(bat.join(k), v).unwrap();
    }
    assert_eq!(player::battery(&p.0), None);
    fs::write(bat.join("scope"), "System").unwrap();
    assert_eq!(player::battery(&p.0), Some(15));
    fs::write(bat.join("status"), "Charging").unwrap();
    assert_eq!(player::battery(&p.0), None);
}

#[test]
fn pinned_photos_mix_with_folders_without_duplicates_or_links() {
    use quietframe::{gallery::Gallery, scan, Settings};
    let profile = Profile::new();
    profile.photo("один.png", [10, 20, 30]);
    let root = profile.0.join("Фотографии");
    let first = root.join("один.png");
    let extra = profile.0.join("пейзаж.JPG");
    fs::copy(&first, &extra).unwrap();
    let link = profile.0.join("linked.jpg");
    symlink(&extra, &link).unwrap();
    let mut cfg = Settings {
        folders: vec![root],
        files: vec![
            first.clone(),
            extra.clone(),
            first.clone(),
            link,
            profile.0.join("missing.jpg"),
            profile.conf(),
        ],
        ..Default::default()
    };
    let found = scan(&cfg);
    assert_eq!(found.len(), 2);
    assert_eq!(found.iter().find(|p| p.path == first).unwrap().group, 0);
    let mut gallery = Gallery::default();
    gallery.reload(&cfg, &found);
    assert_eq!(gallery.albums.len(), 2);
    cfg.folders.clear();
    assert_eq!(scan(&cfg).len(), 2);
    cfg.files.clear();
    assert!(scan(&cfg).is_empty());
    assert!(extra.is_file() && first.is_file());
}
#[test]
fn individual_photo_lock_profile_and_legacy_settings() {
    let profile = Profile::new();
    profile.photo("выбранное.png", [220, 20, 70]);
    profile.photo("личное.png", [1, 2, 3]);
    let legacy: Prefs = serde_json::from_str(
        r#"{"photos":{"folders":[],"ac":7,"timing_version":1},"smooth":true}"#,
    )
    .unwrap();
    assert!(legacy.photos.files.is_empty() && legacy.smooth && !legacy.blur_transition);
    assert_eq!(legacy.photos.ac, 7);
    profile.ok(&["--enable", "Фотографии/выбранное.png"]);
    let prefs: Prefs = serde_json::from_slice(
        &fs::read(profile.0.join(".config/quietframe/settings.json")).unwrap(),
    )
    .unwrap();
    assert!(prefs.photos.folders.is_empty());
    assert_eq!(prefs.photos.files.len(), 1);
    assert_eq!(quietframe::scan(&prefs.photos).len(), 1);
    assert!(profile.tick().is_file());
    profile.ok(&["--disable"]);
    assert_eq!(fs::read_to_string(profile.conf()).unwrap(), CONF);
}
