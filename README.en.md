<p align="center">
  <img src="docs/images/quietframe.svg" alt="" width="76">
</p>
<h1 align="center">QuietFrame</h1>
<p align="center"><b>Desktop and lock screen slideshows for Omarchy</b> · Linux x86_64 · Hyprland + Hyprlock</p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/download/linux-v0.8.0-beta.1/QuietFrame-Omarchy-x86_64.tar.gz"><b>Download the Linux beta</b></a> ·
  <a href="linux/README.md">Setup guide in Russian</a> ·
  <a href="https://github.com/Oreo1488/QuietFrame/tree/main">Windows 11 version</a>
</p>

[![QuietFrame • Omarchy](linux/docs/folders.png)](linux/README.md)

## Windows 11 version

<p align="center"><b>A local photo slideshow for the Windows 11 lock screen</b></p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Oreo1488/QuietFrame?color=176856&amp;label=QuietFrame"></a>
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows_11-x64-2164b4">
  <img alt="Rust 1.88" src="https://img.shields.io/badge/Rust-1.88-b65027?logo=rust">
  <a href="https://github.com/Oreo1488/QuietFrame/actions/workflows/windows.yml"><img alt="Windows build" src="https://img.shields.io/github/actions/workflow/status/Oreo1488/QuietFrame/windows.yml?label=Windows%20x64"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-455667"></a>
</p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/latest/download/QuietFrame-win64.zip"><b>Download for Windows</b></a> ·
  <a href="docs/GUIDE.en.md">User guide</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="README.md">Русский</a>
</p>

Press <kbd>Win</kbd> + <kbd>L</kbd> to see photos from your folders, one image at a time. QuietFrame processes images locally and stops the slideshow when you unlock Windows. **The app interface is in Russian.** The English guide includes the exact labels to click.

[![Dark theme with a list of selected photos and a preview](docs/images/preview.jpg)](docs/images/preview.jpg)

| [Folders](docs/images/folders.jpg) | [Timing and power](docs/images/power.jpg) |
|:---:|:---:|
| [![Beige theme with album covers](docs/images/folders.jpg)](docs/images/folders.jpg) | [![Separate AC and battery settings](docs/images/power.jpg)](docs/images/power.jpg) |

## Getting started

1. Get **QuietFrame-win64.zip** from the [latest release](https://github.com/Oreo1488/QuietFrame/releases/latest). Extract the archive to a permanent local folder and run `QuietFrame.exe`. Rust is only needed to build from source.
2. Choose **Добавить папку** (Add folder) and select photos. Uncheck any images you want to skip.
3. Click **Экран блокировки** (Lock screen). In Windows Settings, set your lock screen background to **Picture**.
4. Click **Включить** (Enable) in QuietFrame and confirm the per-user Task Scheduler entry. Lock your PC for 20–30 seconds to test.

> [!IMPORTANT]
> Anyone near your computer can see these photos before sign-in. The last image remains the background after you disable the slideshow until you change it in Windows Settings.

## Features

- **Selection.** Add local JPG, PNG, BMP and WebP files by folder. Include subfolders, shuffle photos and resume the queue across lock sessions.
- **Framing.** Preview smart framing, fill, fit or a blurred background using the aspect ratio of the primary screen.
- **Timing.** Start at 5 seconds, then choose 5–3600 seconds independently for AC and battery. An optional single-frame mode saves power at 15% charge or below.
- **Tray.** Closing the window hides it. Left-click the icon to reopen it or right-click for controls. Starting the tray icon at sign-in is optional. The scheduled slideshow works independently.

## Windows behavior

Designed for Windows 11 x64, including Home. The session must be locked. The slideshow can resume after sleep if Windows stays locked. It does not run before the first sign-in or on an unlocked wake screen. Windows controls transitions and may delay visible updates.

Releases are unsigned. See the [user guide](docs/GUIDE.en.md) for checksum verification, upgrades, troubleshooting and removal.

## Build

Use Rust 1.88 or newer, MSVC Build Tools and the Windows SDK in an x64 Developer PowerShell.

```powershell
cargo test --locked
cargo build --release --locked
```

The executable is `target\release\quietframe.exe`. See [development and releases](CONTRIBUTING.md) or [report a bug or request a feature](https://github.com/Oreo1488/QuietFrame/issues/new/choose).

[MIT license](LICENSE) · [Dependency notices](THIRD-PARTY-NOTICES.txt) · [Sample photo credits](docs/images/CREDITS.md)
