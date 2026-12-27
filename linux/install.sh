#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
fail() { printf 'QuietFrame: %s\n' "$*" >&2; exit 1; }
[[ $EUID != 0 ]] || fail 'Запустите ./install.sh от своего пользователя, без sudo.'
[[ $(uname -sm) == "Linux x86_64" ]] || fail 'Сборка предназначена для Linux x86_64.'
[[ $HOME == /* && $HOME != *[$'\r\n"$\\`']* ]] || fail 'Недопустимый путь HOME для ярлыка.'
[[ -x ./quietframe && -x ./quietframe-frame ]] || fail 'Распакуйте архив целиком или запустите ./package.sh после сборки.'
./quietframe --help >/dev/null || fail 'Проверьте наличие GTK 3 (пакет gtk3) и системных библиотек.'
cfg="${XDG_CONFIG_HOME:-$HOME/.config}/hypr/hyprlock.conf"
command -v hyprlock >/dev/null && [[ -f $cfg ]] || printf '%s\n' 'Для показа при блокировке нужны Hyprlock и стандартный конфиг Omarchy.' >&2
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor/scalable/apps"
meta="$HOME/.local/share/quietframe"
desktop="$apps/io.github.Oreo1488.QuietFrame.desktop"
files=("$bin/quietframe" "$bin/quietframe-frame" "$icons/quietframe.svg" "$desktop")
if [[ -e $meta/install.sha256 ]]; then
    sha256sum --status -c "$meta/install.sha256" || fail 'Есть изменения в установленной версии. Проверьте файлы перед обновлением.'
else
    for file in "${files[@]}"; do
        [[ ! -e $file && ! -L $file ]] || fail "Путь занят, файл сохранён: $file"
    done
fi
mkdir -p "$bin" "$icons" "$apps" "$meta"
tmp=$(mktemp -d "$meta/.install-XXXXXXXX")
trap 'rm -f -- "$tmp/launcher" "$tmp/manifest"; rmdir -- "$tmp"' EXIT
cat > "$tmp/launcher" <<DESKTOP
[Desktop Entry]
Type=Application
Name=QuietFrame
Comment=Local photo slideshows for the desktop and Hyprlock
Comment[ru]=Слайд-шоу локальных фото на рабочем столе и экране блокировки
Exec="${bin//%/%%}/quietframe"
Icon=quietframe
Terminal=false
Categories=GTK;Utility;
StartupNotify=true
DESKTOP
install -m 755 quietframe quietframe-frame "$bin/"
install -m 644 quietframe.svg "$icons/"
install -m 644 "$tmp/launcher" "$desktop"
sha256sum "${files[@]}" >"$tmp/manifest"
mv -f "$tmp/manifest" "$meta/install.sha256"
if command -v update-desktop-database >/dev/null; then update-desktop-database "$apps" || true; fi
printf '%s\n' 'Установлено. Откройте QuietFrame в меню приложений или выполните ~/.local/bin/quietframe' 'Настройки Hyprlock не менялись.'
