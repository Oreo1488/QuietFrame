"""Package a Windows x64 build without copying local application state."""

import argparse
from hashlib import sha256
from pathlib import Path
import re
import struct
import tomllib
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "release"


def read_guide(lang: str) -> bytes:
    text = (ROOT / "docs" / f"GUIDE.{lang}.md").read_text(encoding="utf-8")
    text = re.sub(r"^!\[.*?\]\(images/.*?\)\n\n", "", text, flags=re.M)
    text = re.sub(r"^#+ ", "", text, flags=re.M)
    text = text.replace("**", "").replace("`", "")
    return text.replace("\n", "\r\n").encode("utf-8-sig")


def check_build(exe: bytes) -> None:
    if len(exe) < 64 or exe[:2] != b"MZ":
        raise ValueError("Not a Windows executable")
    pe = struct.unpack_from("<I", exe, 0x3C)[0]
    if exe[pe : pe + 6] != b"PE\0\0\x64\x86":
        raise ValueError("Expected a Windows x64 build")
    if struct.unpack_from("<H", exe, pe + 24 + 68)[0] != 2:
        raise ValueError("Expected the Windows GUI subsystem")


def package(path: Path, tag: str | None) -> None:
    version = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]["version"]
    # The exact tested Windows build was promoted unchanged to v1.0.0.
    promoted = (version, tag) == ("1.0.0-beta.1+fix.4", "v1.0.0")
    if tag is not None and tag != "v" + version and not promoted:
        raise ValueError(f"Expected v{version}, got {tag!r}")
    binary = path.read_bytes()
    check_build(binary)
    notices = (ROOT / "THIRD-PARTY-NOTICES.txt").read_bytes()
    for crate in tomllib.loads((ROOT / "Cargo.lock").read_text("utf-8"))["package"]:
        label = f"{crate['name']}-{crate['version']} "
        if "source" in crate and label.encode() not in notices:
            raise ValueError(f"Update the dependency notices for {label}")
    checksum = f"{sha256(binary).hexdigest()}  QuietFrame.exe\n"
    files = {
        "QuietFrame.exe": binary,
        "README.txt": read_guide("ru"),
        "README.en.txt": read_guide("en"),
        "SHA256.txt": checksum.encode("ascii"),
        "LICENSE.txt": (ROOT / "LICENSE").read_bytes(),
        "Licenses.txt": notices,
    }
    OUT.mkdir(exist_ok=True)
    archive = OUT / "QuietFrame-win64.zip"
    with ZipFile(archive, "w") as bundle:
        for name, data in files.items():
            bundle.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED, compresslevel=9)
    with ZipFile(archive) as bundle:
        if bundle.namelist() != list(files) or any(bundle.read(k) != v for k, v in files.items()):
            raise ValueError("Archive validation failed")
    (OUT / "QuietFrame.exe").write_bytes(binary)
    checksum += f"{sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n"
    (OUT / "SHA256SUMS.txt").write_bytes(checksum.encode("ascii"))
    print(f"QuietFrame v{version}\n{checksum}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=ROOT / "target/release/quietframe.exe")
    parser.add_argument("--tag", help="Require the tag to match Cargo.toml")
    args = parser.parse_args()
    package(args.exe, args.tag)
