#!/usr/bin/env bash
# Exercise only the extracted package inside a disposable profile.
set -euo pipefail
cd -- "${QF_DIST:-$(dirname -- "$0")/../dist}"
sha256sum --check SHA256SUMS.txt
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
export HOME="$root/test home"
unset XDG_CONFIG_HOME XDG_CACHE_HOME WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE
conf="$HOME/.config/hypr/hyprlock.conf"
mkdir -p "$(dirname "$conf")" "$HOME/Фото"
cat > "$root/before" <<'CONF'
background {
    path = ~/wall.jpg
    monitor =
}
animations {
    enabled = false
}
input-field {
    placeholder_text = Password
}
CONF
cp "$root/before" "$conf"
archive=$(awk 'NR==1 {print $2}' SHA256SUMS.txt)
tar -C "$root" -xzf "$archive"
cd "$root/QuietFrame-Omarchy"
cp docs/folders.png "$HOME/Фото/test.png"
./install.sh
./install.sh
desktop-file-validate "$HOME/.local/share/applications/io.github.Oreo1488.QuietFrame.desktop"
cmp "$root/before" "$conf"
bin="$HOME/.local/bin"
"$bin/quietframe" --enable "$HOME/Фото"
[[ $("$bin/quietframe" --status) == enabled ]]
[[ -s $("$bin/quietframe-frame") ]]
startup="$HOME/.config/autostart/io.github.Oreo1488.QuietFrame.desktop"
mkdir -p "$(dirname "$startup")"
echo 'X-QuietFrame-Managed=true' > "$startup"
./uninstall.sh
[[ ! -e $startup ]]
./install.sh
echo 'user-created' > "$startup"
./uninstall.sh
[[ $(cat "$startup") == user-created ]]
cmp "$root/before" "$conf"
[[ ! -e $bin/quietframe && ! -e $bin/quietframe-frame && -s $HOME/Фото/test.png ]]
echo "Install, update, enable and uninstall passed."
