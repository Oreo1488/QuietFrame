"""Collect license notices from precisely the crates resolved for Linux."""
import json
import subprocess
from pathlib import Path

metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version", "1", "--locked", "--offline",
    "--filter-platform", "x86_64-unknown-linux-gnu",
]))
for pkg in metadata["packages"]:
    if not pkg["source"]:
        continue
    print(f"{pkg['name']} {pkg['version']}  {pkg['license'] or ''}")
    print(pkg["repository"] or f"https://crates.io/crates/{pkg['name']}")
    base = Path(pkg["manifest_path"]).parent
    for path in sorted(base.iterdir()):
        if path.is_file() and path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")):
            print(path.name)
            print(path.read_text(encoding="utf-8", errors="replace"))
    print()
