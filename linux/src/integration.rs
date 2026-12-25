use crate::{atomic, player, Paths, Prefs};
use anyhow::{ensure, Context, Result};
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
};

const MARK: &str = "# QuietFrame / Omarchy v1";
const SAVED: &str = "hyprlock.conf.before";
const ACTIVE: &str = "hyprlock.conf.active";

// Only handle the standard single-background Omarchy layout. No edits to
// authentication, session handling, keyboard input or personal theme includes.
pub fn patch(text: &str, prefs: &Prefs) -> Result<String> {
    ensure!(
        !text.contains(MARK) && !text.contains("quietframe-frame"),
        "В конфигурации уже есть QuietFrame."
    );
    let mut out = String::new();
    let mut block = String::new();
    let mut backgrounds = 0;
    let mut inputs = 0;
    let mut animation = false;
    let mut level = 0usize;
    let a = prefs.photos.ac;
    let b = prefs.photos.battery;
    let seconds = (1..=5).rev().find(|d| a % d == 0 && b % d == 0).unwrap();
    for line in text.split_inclusive('\n') {
        let code = line.split('#').next().unwrap().trim();
        if let Some(header) = code.strip_suffix('{') {
            if level == 0 {
                block = header.trim().to_owned();
                if block == "background" {
                    backgrounds += 1
                }
                if block == "input-field" {
                    inputs += 1
                }
            }
            level += 1;
            out.push_str(line);
            if level == 1 && block == "background" {
                out.push_str(&format!("    {MARK}\n    blur_passes = 0\n    reload_time = {seconds}\n    reload_cmd = ~/.local/bin/quietframe-frame\n"));
            }
            continue;
        }
        if code == "}" {
            level = level
                .checked_sub(1)
                .context("Лишняя скобка в hyprlock.conf")?;
            out.push_str(line);
            continue;
        }
        if level == 1 {
            if let Some((k, v)) = code.split_once('=') {
                let key = k.trim();
                if block == "background" {
                    ensure!(
                        key != "monitor" || v.trim().is_empty(),
                        "Поддерживается общий фон для всех экранов."
                    );
                    ensure!(
                        key != "source",
                        "Вложенный source внутри background не поддерживается."
                    );
                    if matches!(key, "path" | "blur_passes" | "reload_cmd" | "reload_time") {
                        continue;
                    }
                }
                if block == "animations" && key == "enabled" {
                    ensure!(!animation, "Несколько настроек animations.enabled.");
                    animation = true;
                    out.push_str(&format!("    enabled = {}\n", prefs.smooth));
                    continue;
                }
            }
        }
        out.push_str(line);
    }
    ensure!(level==0 && backgrounds==1 && inputs>=1,
        "Нужен стандартный hyprlock.conf Omarchy с одним блоком background и полем ввода. Файл не изменён.");
    if !animation {
        out.push_str(&format!(
            "\nanimations {{\n    enabled = {}\n}}\n",
            prefs.smooth
        ));
    }
    Ok(out)
}

pub fn enabled(p: &Paths) -> bool {
    fs::read_to_string(&p.lock).is_ok_and(|s| s.contains(MARK))
}
fn load(p: &Paths) -> Result<(String, String, u32)> {
    let md = p
        .lock
        .symlink_metadata()
        .context("Не найден ~/.config/hypr/hyprlock.conf")?;
    ensure!(
        md.is_file() && md.nlink() == 1,
        "Нужен обычный hyprlock.conf, без ссылок."
    );
    let actual = fs::read_to_string(&p.lock)?;
    let original = if actual.contains(MARK) {
        let expected = fs::read_to_string(p.config.join(ACTIVE))
            .context("Не найдена контрольная копия конфига")?;
        ensure!(expected==actual,"После включения hyprlock.conf изменили вручную. Правки сохранены. Сравните файл с резервной копией hyprlock.conf.before.");
        fs::read_to_string(p.config.join(SAVED))?
    } else {
        actual.clone()
    };
    Ok((actual, original, md.permissions().mode()))
}

pub fn apply(p: &Paths, prefs: &Prefs) -> Result<()> {
    let _action = player::exclusive(&p.config.join("change.lock"))?;
    ensure!(
        p.helper.is_file() && p.helper.metadata()?.permissions().mode() & 0o111 != 0,
        "Сначала выполните ./install.sh"
    );
    let (actual, original, mode) = load(p)?;
    let updated = patch(&original, prefs)?;
    let backup = p.config.join(SAVED);
    let expected = p.config.join(ACTIVE);
    let prepared = player::first(prefs)?;
    ensure!(
        fs::read_to_string(&p.lock)? == actual,
        "Конфигурация изменилась. Повторите."
    );
    if !actual.contains(MARK) {
        atomic(&backup, original.as_bytes(), 0o600)?;
    }
    player::install(p, prefs, prepared)?;
    atomic(&expected, updated.as_bytes(), 0o600)?;
    if let Err(e) = atomic(&p.lock, updated.as_bytes(), mode) {
        if actual.contains(MARK) {
            atomic(&expected, actual.as_bytes(), 0o600)?;
        }
        return Err(e);
    }
    p.log("Показ включён. Следующая блокировка использует QuietFrame.");
    Ok(())
}
pub fn disable(p: &Paths) -> Result<()> {
    let _action = player::exclusive(&p.config.join("change.lock"))?;
    let (actual, original, mode) = load(p)?;
    ensure!(actual.contains(MARK), "QuietFrame не включён");
    ensure!(
        fs::read_to_string(&p.lock)? == actual,
        "Конфигурация изменилась. Повторите."
    );
    let _writer = player::exclusive(&p.cache.join("writer.lock"))?;
    let _tick = player::exclusive(&p.cache.join("tick.lock"))?;
    atomic(&p.lock, original.as_bytes(), mode)?;
    player::clear(p)?;
    p.log("Восстановлен исходный hyprlock.conf");
    Ok(())
}
