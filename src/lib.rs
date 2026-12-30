pub mod catalog;
pub mod gallery;
pub mod timing;
use anyhow::{ensure, Result};
use image::{
    imageops::{self, FilterType::*},
    DynamicImage, ImageDecoder, ImageReader, RgbImage,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub files: Vec<PathBuf>,
    pub folders: Vec<PathBuf>,
    pub exclude: HashSet<PathBuf>,
    pub recursive: bool,
    pub random: bool,
    #[serde(default)]
    pub timing_version: u8,
    pub ac: u64,
    pub battery: u64,
    pub save_power: bool,
    pub mode: usize,
    pub dark: u8,
    pub blur: u8,
    pub beige: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            files: vec![],
            folders: vec![],
            exclude: HashSet::new(),
            recursive: true,
            random: true,
            timing_version: 1,
            ac: timing::DEFAULT_SECONDS,
            battery: timing::DEFAULT_SECONDS,
            save_power: true,
            mode: 0,
            dark: 0,
            blur: 6,
            beige: false,
        }
    }
}
pub const MODES: [&str; 4] = ["Умный", "Заполнение", "Вписать", "Размытие"];
pub fn regular(md: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Skip junctions, symbolic links and placeholders requiring downloads.
        md.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000) == 0
    }
    #[cfg(not(windows))]
    {
        !md.is_symlink()
    }
}
// Never feed generated lock frames back into a slideshow of the home folder.
#[cfg(target_os = "linux")]
fn excluded_roots() -> Vec<PathBuf> {
    let mut roots = remote_mounts();
    if let Some(base) = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))
    {
        roots.push(base.join("quietframe"));
    }
    roots
}

// Exclude common remote filesystems before descending into mounted subfolders.
#[cfg(target_os = "linux")]
fn remote_mounts() -> Vec<PathBuf> {
    fs::read_to_string("/proc/self/mountinfo")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (info, kind) = line.split_once(" - ")?;
            let fs_type = kind.split_whitespace().next()?;
            if !matches!(
                fs_type,
                "nfs"
                    | "nfs4"
                    | "cifs"
                    | "smb3"
                    | "smbfs"
                    | "sshfs"
                    | "davfs"
                    | "9p"
                    | "ceph"
                    | "autofs"
                    | "afs"
                    | "glusterfs"
                    | "fuse"
            ) && !fs_type.starts_with("fuse.")
            {
                return None;
            }
            Some(PathBuf::from(
                info.split_whitespace()
                    .nth(4)?
                    .replace("\\040", " ")
                    .replace("\\011", "\t")
                    .replace("\\012", "\n")
                    .replace("\\134", "\\"),
            ))
        })
        .collect()
}
pub fn local(p: &Path) -> bool {
    local_filter()(p)
}
/// Reuse one mount snapshot within a selection or scan. Playback rechecks
/// paths against the current mount list before decoding a queued image.
pub fn local_filter() -> impl Fn(&Path) -> bool {
    #[cfg(target_os = "linux")]
    let roots = excluded_roots();
    move |p| {
        #[cfg(target_os = "linux")]
        if !p.is_absolute()
            || p.components().any(|v| v == std::path::Component::ParentDir)
            || roots.iter().any(|root| p.starts_with(root))
        {
            return false;
        }
        #[cfg(windows)]
        {
            use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
            let Some(std::path::Component::Prefix(pre)) = p.components().next() else {
                return false;
            };
            let (std::path::Prefix::Disk(c) | std::path::Prefix::VerbatimDisk(c)) = pre.kind()
            else {
                return false;
            };
            if !p.is_absolute() || unsafe { GetDriveTypeW([c as u16, 58, 92, 0].as_ptr()) } != 3 {
                return false;
            }
        }
        p.ancestors()
            .all(|a| fs::symlink_metadata(a).is_ok_and(|m| regular(&m)))
    }
}
#[derive(Debug, Clone)]
pub struct Photo {
    pub path: PathBuf,
    pub size: u64,
    pub group: usize,
}
pub fn supported(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "jpg" | "jpeg" | "bmp" | "png" | "webp"
    )
}

fn photo_key(path: &Path) -> PathBuf {
    #[cfg(windows)]
    return path.to_string_lossy().to_lowercase().into();
    #[cfg(not(windows))]
    path.to_owned()
}
pub fn scan(cfg: &Settings) -> Vec<Photo> {
    scan_while(cfg, || true).expect("unconditional scan")
}
fn scan_while(cfg: &Settings, active: impl Fn() -> bool) -> Option<Vec<Photo>> {
    let local = local_filter();
    let mut photos = vec![];
    let mut known = HashSet::new();
    #[cfg(target_os = "linux")]
    let excluded = excluded_roots();
    for (group, root) in cfg.folders.iter().enumerate() {
        if !active() {
            return None;
        }
        if !local(root) {
            continue;
        }
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            if !active() {
                return None;
            }
            let Ok(entries) = dir.read_dir() else {
                continue;
            };
            for entry in entries.flatten() {
                if !active() {
                    return None;
                }
                #[cfg(target_os = "linux")]
                if excluded.iter().any(|p| entry.path() == *p) {
                    continue;
                }
                let Ok(md) = entry.metadata() else { continue };
                if !regular(&md) {
                    continue;
                }
                let path = entry.path();
                if md.is_dir() && cfg.recursive {
                    stack.push(path);
                    continue;
                }
                if !md.is_file() {
                    continue;
                }
                if path.to_str().is_some() && supported(&path) && known.insert(photo_key(&path)) {
                    photos.push(Photo {
                        path,
                        size: md.len(),
                        group,
                    });
                }
            }
        }
    }
    if !active() {
        return None;
    }
    // Folder membership takes precedence. A pinned photo still survives
    // removing the folder, and never occurs twice in a playback queue.
    for path in &cfg.files {
        if !active() {
            return None;
        }
        if supported(path) && !known.contains(&photo_key(path)) && local(path) {
            if let Ok(md) = path.symlink_metadata() {
                if md.is_file() && known.insert(photo_key(path)) {
                    photos.push(Photo {
                        path: path.clone(),
                        size: md.len(),
                        group: cfg.folders.len(),
                    });
                }
            }
        }
    }
    photos.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    active().then_some(photos)
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cursor {
    catalog: u64,
    seed: u64,
    pos: usize,
    last: PathBuf,
    first_swap: usize,
}
impl Cursor {
    pub fn order(&mut self, photos: &[Photo], random: bool) -> Vec<usize> {
        let mut h = DefaultHasher::new();
        random.hash(&mut h);
        for p in photos {
            p.path.hash(&mut h)
        }
        let mut index: Vec<_> = (0..photos.len()).collect();
        let fresh = self.catalog != h.finish() || self.pos >= index.len();
        if fresh {
            self.pos = 0;
            self.catalog = h.finish();
            self.seed = fastrand::u64(..);
            self.first_swap = 0;
        }
        if random {
            fastrand::Rng::with_seed(self.seed).shuffle(&mut index);
            if index.len() > 1 {
                if fresh && photos[index[0]].path == self.last {
                    self.first_swap = 1
                }
                index.swap(0, self.first_swap.min(1));
            }
        }
        index.into_iter().skip(self.pos).collect()
    }
    pub fn advance(&mut self, path: &Path) {
        self.last = path.to_owned();
        self.pos += 1
    }
}

pub fn render(path: &Path, w: u32, h: u32, cfg: &Settings) -> Result<RgbImage> {
    Ok(render_with_size(path, w, h, cfg)?.0)
}

/// Use the same crop and EXIF orientation in both the preview and lock worker.
pub fn render_with_size(
    path: &Path,
    w: u32,
    h: u32,
    cfg: &Settings,
) -> Result<(RgbImage, (u32, u32))> {
    ensure!(
        w > 0 && h > 0 && w as u64 * h as u64 <= 36_000_000,
        "Недопустимый размер экрана"
    );
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let (x, y) = decoder.dimensions();
    ensure!(
        x > 0 && y > 0 && x as u64 * y as u64 <= 75_000_000 && decoder.total_bytes() <= 320_000_000,
        "Слишком большое изображение"
    );
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut pic = DynamicImage::from_decoder(decoder)?;
    pic.apply_orientation(orientation);
    let original = (pic.width(), pic.height());
    let ratio = (pic.width() as f64 * h as f64) / (pic.height() as f64 * w as f64);
    let mode = if cfg.mode == 0 {
        if (0.80..=1.25).contains(&ratio) {
            1
        } else {
            3
        }
    } else {
        cfg.mode
    };
    let mut result = if mode == 1 {
        // Crop first so panoramic originals do not cause huge intermediate buffers.
        let cw = pic
            .width()
            .min((pic.width() as f64 / ratio).round().max(1.) as u32);
        let ch = pic
            .height()
            .min((pic.height() as f64 * ratio).round().max(1.) as u32);
        let cropped = if cw == pic.width() && ch == pic.height() {
            pic
        } else {
            let crop = pic.crop_imm((pic.width() - cw) / 2, (pic.height() - ch) / 2, cw, ch);
            drop(pic);
            crop
        };
        if w <= 600 && cropped.width() > w * 2 {
            cropped.thumbnail_exact(w, h).into_rgb8()
        } else {
            cropped.resize_exact(w, h, Triangle).into_rgb8()
        }
    } else {
        let fg = pic.resize(w, h, Triangle).into_rgb8();
        drop(pic);
        let mut bg = if mode == 3 {
            let tiny = imageops::resize(&fg, (w / 12).max(1), (h / 12).max(1), Triangle);
            let mut blurred = imageops::blur(&tiny, cfg.blur.clamp(1, 25) as f32);
            for x in blurred.as_mut() {
                *x = (*x as u16 * 55 / 100) as u8;
            }
            imageops::resize(&blurred, w, h, Triangle)
        } else {
            RgbImage::new(w, h)
        };
        imageops::replace(
            &mut bg,
            &fg,
            ((w - fg.width()) / 2) as i64,
            ((h - fg.height()) / 2) as i64,
        );
        bg
    };
    if cfg.dark > 0 {
        for x in result.as_mut() {
            *x = (*x as u16 * (100 - cfg.dark.min(90) as u16) / 100) as u8;
        }
    }
    Ok((result, original))
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
/// Scheduler XML. UserId must precede StateChange in sessionStateChangeTriggerType.
pub fn task_xml(exe: &str, sid: &str) -> String {
    let path = xml(exe);
    let sid = xml(sid);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<Triggers><SessionStateChangeTrigger><Enabled>true</Enabled><UserId>{sid}</UserId><StateChange>SessionLock</StateChange></SessionStateChangeTrigger></Triggers>
<Principals><Principal id="User"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>StopExisting</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit></Settings>
<Actions Context="User"><Exec><Command>{path}</Command><Arguments>--locked</Arguments></Exec></Actions></Task>"#
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schedule_only_on_lock() {
        let xml = task_xml(r"C:\Фотографии & фото\QuietFrame.exe", "S-1-5-21");
        assert!(xml.contains("<UserId>S-1-5-21</UserId><StateChange>SessionLock</StateChange>"));
        assert!(xml.contains(r"<Command>C:\Фотографии &amp; фото\QuietFrame.exe</Command>"));
        assert_eq!(xml.matches("<StateChange>").count(), 1);
        assert!(xml.contains("<Arguments>--locked</Arguments>"));
        assert!(!xml.contains("WakeToRun"));
    }
    #[test]
    fn resume() {
        let photos: Vec<_> = (0..9)
            .map(|i| Photo {
                path: i.to_string().into(),
                group: 0,
                size: 1,
            })
            .collect();
        let mut c = Cursor::default();
        let order = c.order(&photos, true);
        for &i in &order[..3] {
            c.advance(&photos[i].path);
        }
        let mut c: Cursor = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(c.order(&photos, true), order[3..]);
        for &i in &order[3..] {
            c.advance(&photos[i].path);
        }
        assert_ne!(order[8], c.order(&photos, true)[0]);
        assert_eq!(c.order(&photos, false), (0..9).collect::<Vec<_>>());
    }
    #[test]
    fn album() {
        let root = std::env::temp_dir().join(format!("quietframe-{}", fastrand::u64(..)));
        let sub = root.join("подпапка");
        fs::create_dir_all(&sub).unwrap();
        let file = sub.join("фото.PNG");
        RgbImage::from_pixel(10, 30, image::Rgb([200, 20, 40]))
            .save(&file)
            .unwrap();
        fs::write(root.join("skip.txt"), "").unwrap();
        let mut cfg = Settings {
            folders: vec![root.clone(), sub],
            ..Default::default()
        };
        assert_eq!(scan(&cfg).len(), 1);
        cfg.folders.pop();
        cfg.recursive = false;
        assert!(scan(&cfg).is_empty());
        for mode in 0..4 {
            cfg.mode = mode;
            let pic = render(&file, 100, 60, &cfg).unwrap();
            assert_eq!(pic.dimensions(), (100, 60));
            assert_eq!(pic.get_pixel(50, 30)[0], 200);
            assert_eq!(
                pic.get_pixel(0, 0)[0],
                match mode {
                    1 => 200,
                    2 => 0,
                    _ => 110,
                }
            );
        }
        assert!(render(&root.join("skip.txt"), 10, 10, &cfg).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
