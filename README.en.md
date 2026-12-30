<p align="center">
  <img src="docs/images/quietframe.svg" alt="" width="76">
</p>
<h1 align="center">QuietFrame</h1>
<p align="center"><b>Local photo slideshows for the Windows 11 desktop and lock screen</b></p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Oreo1488/QuietFrame?color=176856&amp;label=QuietFrame"></a>
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows_11-x64-2164b4">
  <img alt="Rust 1.88" src="https://img.shields.io/badge/Rust-1.88-b65027?logo=rust">
  <a href="https://github.com/Oreo1488/QuietFrame/actions/workflows/windows.yml"><img alt="Windows build" src="https://img.shields.io/github/actions/workflow/status/Oreo1488/QuietFrame/windows.yml?label=Windows%20x64"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-455667"></a>
</p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/download/v1.0.0/QuietFrame-1.0.0-win64.zip"><b>Download for Windows</b></a> ·
  <a href="docs/GUIDE.en.md">User guide</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="README.md">Русский</a>
</p>

Choose photos for the desktop and lock screen independently. Enable either slideshow or both. Desktop playback pauses on <kbd>Win</kbd> + <kbd>L</kbd> and resumes on unlock. QuietFrame processes images locally. **The app interface is in Russian.** The English guide includes the exact labels to click.

[![Dark theme with a list of selected photos and a preview](docs/images/preview.jpg)](docs/images/preview.jpg)

| [Folders](docs/images/folders.jpg) | [Timing and power](docs/images/power.jpg) |
|:---:|:---:|
| [![Beige theme with album covers](docs/images/folders.jpg)](docs/images/folders.jpg) | [![Separate AC and battery settings](docs/images/power.jpg)](docs/images/power.jpg) |

## Getting started

1. Get **QuietFrame-1.0.0-win64.zip** from the [latest release](https://github.com/Oreo1488/QuietFrame/releases/latest). Extract the archive to a permanent local folder and run `QuietFrame.exe`. Rust is only needed to build from source.
2. Choose **Рабочий стол** (Desktop) or **Блокировка** (Lock screen). Click **Добавить фото** (Add photos) or **Добавить папку** (Add folder) and check the photos to include. The two profiles then keep separate folders, selections, framing and timers.
3. For the desktop, click **Включить** (Enable). Use the tray menu or <kbd>F6</kbd> in the main window to skip a frame. Leave the app running in the tray.
4. For the lock screen choose **Блокировка → Фон Windows** and set the background to **Picture**. Click **Включить** in QuietFrame and confirm the scheduled task. Press <kbd>Win</kbd> + <kbd>L</kbd> to test.

> [!IMPORTANT]
> Anyone near the computer can see your lock screen photos before sign-in. Disabling either mode leaves its last image in place until you change it in Windows Settings.

## Features

- **Selection.** Add local JPG, PNG, BMP and WebP files individually or by folder. Include subfolders, shuffle photos and resume the queue across lock sessions.
- **Framing.** Preview smart framing, fill, fit or a blurred background using the aspect ratio of the primary screen.
- **Timing.** Start at 5 seconds, then choose 5–3600 seconds independently for AC and battery. An optional single-frame mode saves power at 15% charge or below.
- **Tray.** Closing the window hides it. Left-click the icon to reopen it or right-click for controls. To start desktop playback after reboot, tick **Запускать в трее при входе в Windows**. The scheduled lock slideshow runs independently.

## Windows behavior

Designed for Windows 11 x64, including Home. All monitors share one image framed for the primary screen. Playback pauses on display-off and resumes according to session state after wake. Both modes require a signed-in user. Windows controls transitions and may delay visible updates.

Releases are unsigned. See the [user guide](docs/GUIDE.en.md) for checksum verification, upgrades, troubleshooting and removal.

## Build

Use Rust 1.88 or newer, MSVC Build Tools and the Windows SDK in an x64 Developer PowerShell.

```powershell
cargo test --locked
cargo build --release --locked
```

The executable is `target\release\quietframe.exe`. See [development and releases](CONTRIBUTING.md) or [report a bug or request a feature](https://github.com/Oreo1488/QuietFrame/issues/new/choose).

[MIT license](LICENSE) · [Dependency notices](THIRD-PARTY-NOTICES.txt) · [Sample photo credits](docs/images/CREDITS.md)
