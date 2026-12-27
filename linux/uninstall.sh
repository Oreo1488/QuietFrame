#!/usr/bin/env bash
set -euo pipefail
fail() { printf 'QuietFrame: %s\n' "$*" >&2; exit 1; }
[[ $EUID != 0 ]] || fail 'Запустите скрипт без sudo.'
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
meta="$HOME/.local/share/quietframe"
manifest="$meta/install.sha256"
[[ -f $manifest ]] || fail 'Установка QuietFrame не найдена.'
sha256sum --status -c "$manifest" || fail 'Есть изменения в файлах установки. Автоматическое удаление отменено.'
cfg="${XDG_CONFIG_HOME:-$HOME/.config}/hypr/hyprlock.conf"
if [[ -e $cfg || -L $cfg ]]; then
    [[ -r $cfg && -f $cfg ]] || fail 'Не удалось проверить hyprlock.conf.'
    state=$("$bin/quietframe" --status)
    if [[ $state == enabled ]]; then "$bin/quietframe" --disable; fi
    if grep -q 'quietframe-frame' "$cfg"; then fail 'В hyprlock.conf осталась ссылка на QuietFrame. Проверьте конфиг.'; fi
fi
autostart="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/io.github.Oreo1488.QuietFrame.desktop"
if [[ -f $autostart && ! -L $autostart ]] && grep -Fxq 'X-QuietFrame-Managed=true' "$autostart"; then
    rm -- "$autostart"
fi
rm -- "$bin/quietframe" "$bin/quietframe-frame" "$apps/io.github.Oreo1488.QuietFrame.desktop" \
    "$HOME/.local/share/icons/hicolor/scalable/apps/quietframe.svg" "$manifest"
rmdir -- "$meta" 2>/dev/null || true
if command -v update-desktop-database >/dev/null; then update-desktop-database "$apps" || true; fi
printf '%s\n' 'QuietFrame удалён. Настройки, резервная копия и журнал сохранены.'
