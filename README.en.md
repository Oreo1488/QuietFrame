<p align="center">
  <img src="docs/images/quietframe.svg" alt="" width="80">
</p>
<h1 align="center">QuietFrame</h1>
<p align="center"><b>Local photo slideshows for the Windows 11 desktop and lock screen</b></p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Oreo1488/QuietFrame?color=9c4435&amp;label=QuietFrame"></a>
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows_11-x64-2164b4">
  <img alt="Rust 1.88" src="https://img.shields.io/badge/Rust-1.88-b65027?logo=rust">
  <a href="https://github.com/Oreo1488/QuietFrame/actions/workflows/windows.yml"><img alt="Windows build" src="https://img.shields.io/github/actions/workflow/status/Oreo1488/QuietFrame/windows.yml?branch=main&amp;label=Windows%20x64"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-455667"></a>
</p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/download/v1.1.0/QuietFrame-1.1.0-win64.zip"><b>Download QuietFrame 1.1.0 for Windows x64</b></a> ·
  <a href="docs/GUIDE.en.md">User guide</a> ·
  <a href="https://github.com/Oreo1488/QuietFrame/tree/linux/omarchy">Linux · Omarchy</a> ·
  <a href="README.md">Русский</a>
</p>

Keep family photos on your desktop and show landscapes on the lock screen. Each slideshow has its own selection, order, framing and timer. QuietFrame processes all photos locally. The Windows interface is in Russian.

[![QuietFrame 1.0.0 in dark mode with a photo grid and a desktop wallpaper preview](docs/images/gallery.png)](docs/images/gallery.png)

## What's new in 1.1.0

**Automatic fullscreen pause.** When a game, video or browser fills the screen, QuietFrame pauses the desktop slideshow. Return to the desktop and the countdown resumes from the same photo. If a blur transition is interrupted, QuietFrame restores the last sharp frame.

This option is on by default. To turn it off, select **Рабочий стол** (Desktop), click the interval below the photo or press <kbd>T</kbd>, then toggle **Пауза в полноэкранном режиме** (Fullscreen pause). Lock screen playback is independent.

## Features

| [Playback](docs/images/playback.png) | [Timer](docs/images/timer.png) | [Color and theme](docs/images/palette.png) |
|:---:|:---:|:---:|
| [![Transitions and framing in the AMOLED theme](docs/images/playback.png)](docs/images/playback.png) | [![Timer and power settings with the fullscreen pause switch](docs/images/timer.png)](docs/images/timer.png) | [![Beige theme with a blue palette](docs/images/palette.png)](docs/images/palette.png) |

- **Gallery.** Mix entire folders with individual photos from different locations. Switch between grid and list views. Click a photo to preview it and use its checkbox to include it in the slideshow.
- **Desktop transitions.** Open **Показ** (Playback) at the top right to choose **Плавно** (Fade), **Размытие** (Blur) or **Сразу** (Instant). Timed and manual changes now use the same playback method as the transition test.
- **Timer below the preview.** Click **5 с** to pick separate intervals for AC and battery, from 5 seconds to an hour. Playback can pause at 15% battery or below.
- **Material 3 Expressive styling.** Choose System, Dark, Beige or AMOLED under **Оформление** (Appearance). Pick a color and QuietFrame generates matching shades for buttons, panels and selections.

## Quick start

1. Extract the [Windows 11 x64 ZIP](https://github.com/Oreo1488/QuietFrame/releases/download/v1.1.0/QuietFrame-1.1.0-win64.zip) to a permanent folder and run `QuietFrame.exe`. Windows 11 Home is supported. Rust is only needed to build from source.
2. Choose **Рабочий стол** (Desktop) or **Блокировка** (Lock screen). Drag folders or individual photos from File Explorer. QuietFrame reads JPEG, PNG, BMP and WebP files on local drives.
3. Check at least two photos. The play button below the image starts a preview. Click **Включить** (Enable) at the bottom right to change the Windows background.

| Mode | How to use it |
| --- | --- |
| **Desktop** | Confirm the wallpaper change. Press <kbd>F6</kbd> in the main window to skip to the next photo. Closing the window sends the app to the tray. Use the tray menu to start QuietFrame at sign-in. |
| **Lock screen** | First open **Фон Windows** (Windows background) and set your lock screen background to **Picture**. When enabling playback, confirm the scheduled task. Press <kbd>Win</kbd> + <kbd>L</kbd> to try it. |

> [!IMPORTANT]
> Anyone near your computer can see lock screen photos before sign-in. Desktop playback pauses while your session is locked and resumes when you unlock it.

## Common questions

<details>
<summary><b>How do I test transitions and copy the log?</b></summary>

Enable desktop playback and open **Журнал → Тест переходов** (Log → Test transitions). QuietFrame hides its window and plays both effects on the desktop. Normal playback works without running the test.

On a single monitor, QuietFrame uses the Windows wallpaper slideshow. Multiple monitors share the same image and transition smoothness depends on Windows. Windows controls all lock screen transitions.

In the log, click **Копировать файл** (Copy file) or press <kbd>Ctrl</kbd> + <kbd>C</kbd>. Paste `journal.txt` with <kbd>Ctrl</kbd> + <kbd>V</kbd>. Check the file for private paths before sharing it.

</details>

<details>
<summary><b>How do I upgrade to 1.1.0?</b></summary>

Quit QuietFrame from the tray menu, replace `QuietFrame.exe` at the same path and launch it. Your photo collections and settings are preserved.

The executable is unsigned. [SHA-256 checksums](https://github.com/Oreo1488/QuietFrame/releases/download/v1.1.0/SHA256SUMS.txt) · [Upgrade instructions](docs/GUIDE.en.md) · [Changelog](CHANGELOG.md)

</details>

## Linux

Omarchy x86_64 with Hyprland and Hyprlock has a [separate 1.0.0-beta.1 release](https://github.com/Oreo1488/QuietFrame/releases/tag/linux-v1.0.0-beta.1). [Installation and setup](https://github.com/Oreo1488/QuietFrame/blob/linux/omarchy/linux/README.md)

## Build for Windows

Use Rust 1.88 or newer, MSVC Build Tools and the Windows SDK. Run these commands in an x64 Developer PowerShell.

```powershell
cargo test --locked
cargo build --release --locked
```

The executable is `target\release\quietframe.exe`.

[Contributing](CONTRIBUTING.md) · [Report an issue](https://github.com/Oreo1488/QuietFrame/issues/new/choose) · [MIT license](LICENSE) · [Dependency notices](THIRD-PARTY-NOTICES.txt) · [Sample photo credits](docs/images/CREDITS.md)
