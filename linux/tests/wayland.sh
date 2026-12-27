#!/usr/bin/env bash
# This script always starts its own headless compositor and private session bus.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
export HOME="$root" XDG_RUNTIME_DIR="$root/run" XDG_CONFIG_HOME="$root/.config"
export XDG_CACHE_HOME="$root/.cache" XDG_DATA_HOME="$root/.local/share"
unset DBUS_SESSION_BUS_ADDRESS WAYLAND_DISPLAY SWAYSOCK DISPLAY HYPRLAND_INSTANCE_SIGNATURE
mkdir -m700 "$XDG_RUNTIME_DIR"
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_HEADLESS_OUTPUTS=1
export WLR_LIBINPUT_NO_DEVICES=1 GDK_BACKEND=wayland NO_AT_BRIDGE=1
dbus-run-session -- bash -euo pipefail <<'SESSION'
app="$PWD/target/release/quietframe"
mkdir -p "$HOME/photos"
cp docs/{folders,preview}.png "$HOME/photos/"
cd "$HOME"
mkdir -p .config/{quietframe,omarchy/current,hypr} bin
printf 'background {\n    path = ~/wall.jpg\n}\n' > original
cp original .config/hypr/hyprlock.conf
ln -s unchanged .config/omarchy/current/background
# Simulate Hyprland's DPMS query without touching a physical display.
cat > bin/hyprctl <<'HYPR'
#!/bin/sh
if [ -e "$HOME/off" ]; then
    echo '[{"dpmsStatus":false}]'
else
    echo '[{"dpmsStatus":true,"width":800,"height":500}]'
fi
HYPR
chmod +x bin/hyprctl
export PATH="$HOME/bin:$PATH"
python3 - <<'PY'
import json
from pathlib import Path
photos = dict(folders=[str(Path.home()/'photos')], random=False, timing_version=1, ac=5, battery=5)
Path('.config/quietframe/desktop.json').write_text(json.dumps(dict(enabled=True, prefs=dict(photos=photos, smooth=True))))
PY
printf 'xwayland disable\noutput * mode 800x500\n' > config
sway --config "$PWD/config" >sway.log 2>&1 &
compositor=$!
cleanup() {
    if (( $? )); then sha256sum *.ppm || true; tail -n 30 sway.log app.log bg.log .cache/quietframe/journal.log || true; fi
    for pid in ${ap:-} ${bg:-} "$compositor"; do kill "$pid" 2>/dev/null || true; done
    wait || true
}
trap cleanup EXIT
for i in {1..80}; do
    WAYLAND_DISPLAY=$(find "$XDG_RUNTIME_DIR" -type s -name 'wayland-*' -printf '%f\n' -quit)
    [[ -n $WAYLAND_DISPLAY ]] && break
    sleep .1
done
[[ -n $WAYLAND_DISPLAY ]]
export WAYLAND_DISPLAY
swaybg -c '#192631' >bg.log 2>&1 & bg=$!
sleep .6
grim -t ppm before.ppm
"$app" --tray >app.log 2>&1 & ap=$!
wait_for() {
    for i in {1..85}; do
        kill -0 "$ap"
        if [[ $(grep -c "$1" .cache/quietframe/journal.log 2>/dev/null || true) == "$2" ]]; then
            sleep .7
            return
        fi
        sleep .1
    done
    return 1
}
wait_for 'новый кадр' 1
grim -t ppm first.ppm
wait_for 'новый кадр' 2
grim -t ppm second.ppm
[[ $(sha256sum before.ppm first.ppm second.ppm | cut -d' ' -f1 | sort -u | wc -l) == 3 ]]
touch off
"$app" --next
wait_for 'Пауза • дисплей' 1
grim -t ppm paused.ppm
cmp second.ppm paused.ppm
rm off
wait_for 'новый кадр' 3
grim -t ppm resumed.ppm
cmp first.ppm resumed.ppm
"$app" --next
wait_for 'новый кадр' 4
grim -t ppm manual.ppm
cmp second.ppm manual.ppm
kill -0 "$bg"
[[ $(readlink .config/omarchy/current/background) == unchanged ]]
# Simulate omarchy-theme-bg-set replacing the symlink and restarting swaybg.
ln -nsf next-theme .config/omarchy/current/background
kill "$bg"
wait "$bg" || true
swaybg -c '#192631' >>bg.log 2>&1 & bg=$!
sleep 1.8
grim -t ppm themed.ppm
cmp manual.ppm themed.ppm
"$app" --desktop-disable
sleep .6
grim -t ppm after.ppm
kill -0 "$bg"
cmp before.ppm after.ppm
cmp original .config/hypr/hyprlock.conf
[[ $(readlink .config/omarchy/current/background) == next-theme ]]
cat .cache/quietframe/journal.log
echo "Wayland wallpaper, DPMS pause, resume, manual advance, theme change and restore passed."
SESSION
