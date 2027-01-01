#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
name=QuietFrame-Omarchy
archive="${QF_ARCHIVE:-$name-x86_64.tar.gz}"
dist="${QF_DIST:-dist}"
mkdir -p "$dist"
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
dest="$out/$name"
mkdir -p "$dest/docs"
bin="${CARGO_TARGET_DIR:-target}/release"
install -m 755 "$bin/quietframe" "$bin/quietframe-frame" install.sh uninstall.sh "$dest/"
install -m 644 README.md ../LICENSE ../docs/images/quietframe.svg "$dest/"
install -m 644 docs/*.png ../docs/images/CREDITS.md "$dest/docs/"
python3 notices.py >"$dest/THIRD-PARTY-NOTICES.txt"
tar -C "$out" -czf "$dist/$archive" "$name"
cd "$dist"
sha256sum "$archive" >SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
