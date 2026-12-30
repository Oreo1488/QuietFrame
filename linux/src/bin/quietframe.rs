#[path = "../ui/mod.rs"]
mod ui;

use anyhow::{bail, ensure, Result};
use quietframe_omarchy::{integration, Paths};

fn main() {
    if let Err(e) = run() {
        eprintln!("QuietFrame: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let option = args.next();
    let command = option.as_deref().map(|s| s.to_string_lossy());
    if matches!(command.as_deref(), Some("--help" | "-h")) {
        println!("QuietFrame for Omarchy {}", env!("CARGO_PKG_VERSION"));
        println!("quietframe [--tray | --desktop | --next | --desktop-disable | --status | --enable [FILE_OR_FOLDER ...] | --disable]");
        return Ok(());
    }

    let paths = Paths::find()?;
    match command.as_deref() {
        Some("--disable") => integration::disable(&paths)?,
        Some("--status") => {
            let state = if integration::enabled(&paths) {
                "enabled"
            } else {
                "disabled"
            };
            println!("{state}");
        }
        Some("--enable") => {
            let mut prefs = paths.prefs()?;
            let mut folders = Vec::new();
            let mut files = Vec::new();
            for folder in args {
                let absolute = std::path::absolute(folder)?;
                ensure!(
                    quietframe::local(&absolute)
                        && (absolute.is_dir()
                            || (absolute.is_file() && quietframe::supported(&absolute))),
                    "Нужны локальные фотографии или папки без ссылок"
                );
                let path = absolute.canonicalize()?;
                ensure!(
                    quietframe::local(&path) && path.to_str().is_some(),
                    "Нужен локальный путь в UTF-8"
                );
                let source = if path.is_dir() {
                    &mut folders
                } else {
                    &mut files
                };
                if !source.contains(&path) {
                    source.push(path);
                }
            }
            if !folders.is_empty() || !files.is_empty() {
                prefs.photos.files = files;
                prefs.photos.folders = folders;
            }
            integration::apply(&paths, &prefs)?;
        }
        Some("--tray" | "--desktop" | "--next" | "--desktop-disable") | None => {
            ui::run(paths, command.as_deref())?
        }
        Some(_) => bail!("Неизвестная команда. См. quietframe --help"),
    }
    Ok(())
}
