//! Hyprland socket 1, equivalent to `hyprctl -j activewindow`.
//! No subprocess or window list. Queries run off the GTK thread.
use serde::Deserialize;
use std::{
    env,
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Deserialize)]
struct Window {
    fullscreen: Option<serde_json::Value>,
    mapped: Option<bool>,
    hidden: Option<bool>,
}

fn covers_monitor(json: &[u8]) -> bool {
    let Ok(w) = serde_json::from_slice::<Window>(json) else {
        return false;
    };
    // Use the compositor's internal mode, not fullscreenClient. A maximized
    // window (1) may still leave room for Waybar. Older releases used bools.
    w.mapped != Some(false)
        && w.hidden != Some(true)
        && w.fullscreen
            .is_some_and(|v| v == true || matches!(v.as_u64(), Some(2 | 3)))
}

fn socket() -> Option<PathBuf> {
    let instance = env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    if instance.is_empty() || Path::new(&instance).file_name()? != instance {
        return None;
    }
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::geteuid() })));
    runtime
        .is_absolute()
        .then(|| runtime.join("hypr").join(instance).join(".socket.sock"))
}

fn query(socket: &Path) -> std::io::Result<bool> {
    let mut stream = UnixStream::connect(socket)?;
    let limit = Some(Duration::from_millis(150));
    stream.set_read_timeout(limit)?;
    stream.set_write_timeout(limit)?;
    stream.write_all(b"j/activewindow")?;
    let mut reply = Vec::with_capacity(1024);
    stream.take(64 * 1024).read_to_end(&mut reply)?;
    Ok(covers_monitor(&reply))
}

pub fn active() -> bool {
    socket().is_some_and(|socket| query(&socket).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_internal_fullscreen_only() {
        for raw in [
            r#"{"fullscreen":2,"fullscreenClient":0,"mapped":true}"#,
            r#"{"fullscreen":3}"#,
            r#"{"fullscreen":true}"#,
        ] {
            assert!(covers_monitor(raw.as_bytes()), "{raw}");
        }
        for raw in [
            r#"{"fullscreen":1,"fullscreenClient":2}"#,
            r#"{"fullscreen":0}"#,
            r#"{"fullscreen":2,"hidden":true}"#,
            r#"{"fullscreen":2,"mapped":false}"#,
            r#"{"fullscreen":false}"#,
            r#"{"fullscreenClient":2}"#,
            "{}",
            "invalid",
        ] {
            assert!(!covers_monitor(raw.as_bytes()), "{raw}");
        }
    }
}
