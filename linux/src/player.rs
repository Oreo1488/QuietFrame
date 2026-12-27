//! Hyprlock reads reload_cmd synchronously. Never scan folders or encode images
//! on that path. The next JPEG is prepared by a short-lived, detached child.
use crate::{atomic, now_ms, read, write_json, Paths, Prefs};
use anyhow::{bail, ensure, Context, Result};
use quietframe::{local, render, scan};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    os::unix::{fs::OpenOptionsExt, io::AsRawFd},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct State {
    slot: u8,
    ready: bool,
    shown: u64,
    single: bool,
    ac: u64,
    battery: u64,
    save_power: bool,
}
impl State {
    fn path(&self, p: &Paths) -> PathBuf {
        p.cache.join(if self.slot == 0 { "a.jpg" } else { "b.jpg" })
    }
    fn swap(&mut self) {
        self.slot = 1 - self.slot;
        self.ready = false;
    }
    fn due(&self, time: u64, battery: Option<u8>) -> bool {
        let period = if battery.is_some() {
            self.battery
        } else {
            self.ac
        };
        self.ready
            && (time < self.shown || time - self.shown >= period.saturating_mul(1000))
            && !(self.save_power && battery.is_some_and(|v| v <= 15))
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Queue {
    files: Vec<PathBuf>,
    last: Option<PathBuf>,
    count: usize,
}
pub struct Prepared {
    queue: Queue,
    jpeg: Vec<u8>,
}
pub(crate) fn exclusive(path: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open(path)?;
    // The kernel releases the lock on process exit, including after a crash.
    ensure!(
        unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
        "QuietFrame уже готовит кадр. Повторите через секунду."
    );
    Ok(file)
}
fn read_value(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_default()
        .trim()
        .to_owned()
}
pub fn battery(root: &Path) -> Option<u8> {
    let mut min = None;
    for dev in fs::read_dir(root).ok()?.flatten() {
        let d = dev.path();
        if read_value(&d.join("type")) == "Battery"
            && read_value(&d.join("scope")) != "Device"
            && read_value(&d.join("status")) == "Discharging"
        {
            let capacity = read_value(&d.join("capacity")).parse::<u8>().unwrap_or(100);
            min = Some(min.unwrap_or(100).min(capacity));
        }
    }
    min
}
pub(crate) fn screen() -> Option<(u32, u32)> {
    let mut cmd = Command::new("hyprctl")
        .args(["-j", "monitors"])
        .stdout(Stdio::piped())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let begin = Instant::now();
    while cmd.try_wait().ok()?.is_none() {
        if begin.elapsed() >= Duration::from_millis(400) {
            let _ = cmd.kill();
            let _ = cmd.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let list: Vec<serde_json::Value> =
        serde_json::from_slice(&cmd.wait_with_output().ok()?.stdout).ok()?;
    if !list.is_empty() && list.iter().all(|m| m["dpmsStatus"] == false) {
        return Some((0, 0));
    }
    let m = list
        .iter()
        .find(|v| v["focused"] == true)
        .or(list.first())?;
    let (mut w, mut h) = (m["width"].as_u64()? as u32, m["height"].as_u64()? as u32);
    if m["transform"].as_u64().unwrap_or(0) % 2 == 1 {
        std::mem::swap(&mut w, &mut h);
    }
    if !(320..=16384).contains(&w) || !(200..=16384).contains(&h) {
        return None;
    }
    let scale = (3840.0 / w.max(h) as f64).min(1.0);
    Some(((w as f64 * scale) as u32, (h as f64 * scale) as u32))
}
impl Queue {
    fn fill(&mut self, prefs: &Prefs) {
        self.files = scan(&prefs.photos)
            .into_iter()
            .map(|photo| photo.path)
            .filter(|f| !prefs.photos.exclude.contains(f) && f.to_str().is_some())
            .collect();
        self.count = self.files.len();
        if prefs.photos.random {
            fastrand::shuffle(&mut self.files)
        } else {
            self.files.reverse();
        }
        if self.count > 1 && self.files.last() == self.last.as_ref() {
            self.files.swap(0, self.count - 1);
        }
    }
    fn next(&mut self, prefs: &Prefs, size: (u32, u32)) -> Result<Vec<u8>> {
        // One full retry at a cycle boundary also discovers files added meanwhile.
        for _ in 0..2 {
            if self.files.is_empty() {
                self.fill(prefs);
            }
            while let Some(path) = self.files.pop() {
                if !local(&path) || !path.is_file() {
                    continue;
                }
                let Ok(image) = render(&path, size.0, size.1, &prefs.photos) else {
                    continue;
                };
                let mut bytes = Vec::new();
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 91)
                    .encode_image(&image)?;
                self.last = Some(path);
                return Ok(bytes);
            }
        }
        bail!("Нет доступных фото. Выберите локальную папку и отметьте хотя бы один подходящий снимок.")
    }
}
pub fn first(prefs: &Prefs) -> Result<Prepared> {
    let size = screen().filter(|v| v.0 > 0).unwrap_or((1920, 1080));
    let mut queue = Queue::default();
    let jpeg = queue.next(prefs, size)?;
    Ok(Prepared { queue, jpeg })
}

pub fn install(p: &Paths, prefs: &Prefs, initial: Prepared) -> Result<()> {
    let _writer = exclusive(&p.cache.join("writer.lock"))?;
    let _tick = exclusive(&p.cache.join("tick.lock"))?;
    let state = State {
        slot: 0,
        ready: false,
        shown: 0,
        single: initial.queue.count == 1,
        ac: prefs.photos.ac,
        battery: prefs.photos.battery,
        save_power: prefs.photos.save_power,
    };
    atomic(&state.path(p), &initial.jpeg, 0o600)?;
    write_json(&p.cache.join("queue.json"), &initial.queue)?;
    p.save(prefs)?;
    write_json(&p.cache.join("state.json"), &state)?;
    let _ = fs::remove_file(p.cache.join("b.jpg"));
    Ok(())
}

pub(crate) fn clear(p: &Paths) -> Result<()> {
    for name in ["a.jpg", "b.jpg", "state.json", "queue.json"] {
        let path = p.cache.join(name);
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

pub fn prepare(p: &Paths) -> Result<()> {
    let Ok(_writer) = exclusive(&p.cache.join("writer.lock")) else {
        return Ok(());
    };
    if !crate::integration::enabled(p) {
        return Ok(());
    }
    let state_file = p.cache.join("state.json");
    let queue_file = p.cache.join("queue.json");
    let old = load_state(&state_file);
    if old.as_ref().is_some_and(|s| s.ready && s.path(p).is_file()) {
        return Ok(());
    }
    let prefs = p.prefs()?;
    let size = screen().unwrap_or((1920, 1080));
    if size.0 == 0 {
        return Ok(());
    }
    let mut queue: Queue = read(&queue_file).unwrap_or_default();
    let jpeg = queue.next(&prefs, size)?;
    // The reader never waits for the decoder. If another tick is in progress,
    // simply retry on the next update.
    let _tick = exclusive(&p.cache.join("tick.lock"))?;
    let loaded = load_state(&state_file);
    let cold = loaded.as_ref().is_none_or(|s| !s.path(p).is_file());
    let mut state = loaded.unwrap_or(State {
        ac: prefs.photos.ac,
        battery: prefs.photos.battery,
        save_power: prefs.photos.save_power,
        ..Default::default()
    });
    if cold {
        state.shown = 0;
    }
    let mut target = state.clone();
    if !cold {
        target.swap();
    }
    atomic(&target.path(p), &jpeg, 0o600)?;
    state.ready = !cold;
    state.single = queue.count == 1;
    write_json(&queue_file, &queue)?;
    write_json(&state_file, &state)?;
    Ok(())
}

fn load_state(path: &Path) -> Option<State> {
    read::<State>(path)
        .ok()
        .filter(|s| s.slot <= 1 && (5..=3600).contains(&s.ac) && (5..=3600).contains(&s.battery))
}

/// Called once per Hyprlock background (possibly once per monitor).
pub fn tick(p: &Paths) -> Result<PathBuf> {
    let file = p.cache.join("state.json");
    let Ok(_lock) = exclusive(&p.cache.join("tick.lock")) else {
        return Ok(read::<State>(&file)?.path(p));
    };
    let loaded = load_state(&file);
    let cold = loaded.as_ref().is_none_or(|s| !s.path(p).is_file());
    let mut state = loaded.unwrap_or_default();
    let time = now_ms();
    let battery = battery(Path::new("/sys/class/power_supply"));
    let low = state.save_power && battery.is_some_and(|v| v <= 15);
    if !cold && state.due(time, battery) {
        let mut next = state.clone();
        next.swap();
        if next.path(p).is_file() {
            state = next;
            state.shown = time;
            p.log("Показан следующий кадр");
        } else {
            state.ready = false;
        }
        write_json(&file, &state)?;
    } else if !cold && state.shown == 0 {
        state.shown = time;
        write_json(&file, &state)?;
    }
    drop(_lock);
    if cold || (!state.ready && !low && !state.single) {
        let exe = std::env::current_exe()?;
        Command::new(exe)
            .arg("--prepare")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("Не удалось подготовить следующее фото")?;
    }
    Ok(if cold {
        p.fallback.clone()
    } else {
        state.path(p)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_intervals_and_low_power() {
        let st = State {
            ready: true,
            ac: 5,
            battery: 12,
            shown: 1000,
            save_power: true,
            ..Default::default()
        };
        assert!(!st.due(5999, None));
        assert!(st.due(6000, None));
        assert!(!st.due(6000, Some(50)));
        assert!(st.due(13000, Some(50)));
        assert!(!st.due(13000, Some(15)));
    }
}
