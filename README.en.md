<p align="center">
  <img src="docs/images/quietframe.svg" alt="" width="80">
</p>
<h1 align="center">QuietFrame for Omarchy</h1>
<p align="center"><b>Local photo slideshows for the Hyprland desktop and Hyprlock</b></p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/tag/linux-v1.1.0-beta.1"><img alt="1.1.0-beta.1" src="https://img.shields.io/badge/Omarchy-1.1.0--beta.1-99483e"></a>
  <img alt="Linux x86_64" src="https://img.shields.io/badge/Linux-x86__64-275f58">
  <img alt="Rust 1.88" src="https://img.shields.io/badge/Rust-1.88-b65027?logo=rust">
  <a href="https://github.com/Oreo1488/QuietFrame/actions/workflows/linux.yml?query=branch%3Alinux%2Fomarchy"><img alt="Linux build" src="https://img.shields.io/github/actions/workflow/status/Oreo1488/QuietFrame/linux.yml?branch=linux%2Fomarchy&amp;label=Omarchy"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-455667"></a>
</p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/QuietFrame-1.1.0-beta.1-Omarchy-x86_64.tar.gz"><b>Download for Linux x86_64</b></a> ·
  <a href="https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/SHA256SUMS.txt">SHA-256</a> ·
  <a href="linux/README.md">Guide in Russian</a> ·
  <a href="https://github.com/Oreo1488/QuietFrame/tree/main">Windows 11</a> ·
  <a href="README.md">Русский</a>
</p>

Keep a separate photo selection, crop, order and timer for your desktop and lock screen. QuietFrame processes images locally and leaves the originals in place. The interface is in Russian.

[![Photo grid and wallpaper preview in dark mode](linux/docs/folders.png)](linux/docs/folders.png)

| List and preview | Color and theme |
|:---:|:---:|
| [![File list in the beige theme](linux/docs/preview.png)](linux/docs/preview.png) | [![Accent picker and matching shades](docs/images/omarchy-palette.png)](docs/images/omarchy-palette.png) |

## What's new in 1.1.0-beta.1

**Pause desktop playback in fullscreen.** When the focused app enters fullscreen, QuietFrame pauses the wallpaper timer. When you leave fullscreen, the countdown resumes where it stopped. If a fade or blur is interrupted, QuietFrame restores the original photo and keeps the next one in the queue. Maximized windows and Hyprlock playback are unaffected.

This setting defaults to on, including after an upgrade. To disable it, select **Рабочий стол** (Desktop), click **5 с** below the photo or press <kbd>T</kbd>, uncheck **Пауза в полноэкранном режиме** and click **Готово** (Done).

[![Fullscreen pause in the timer dialog](linux/docs/timer.png)](linux/docs/timer.png)

## Features

- **Gallery.** Drag folders and individual files into the app. Switch between a grid and a list. A photo added both ways appears once in the queue.
- **Transitions.** Open **Показ** (Playback) at the top right and choose **Плавно** (Fade), **Размытие** (Blur) or **Сразу** (Instant) for the desktop and preview. Hyprlock controls lock screen animations.
- **Timer.** Click **5 с** under the preview to set separate AC and battery intervals from 5 seconds to an hour. Playback can pause at 15% battery or below.
- **Appearance.** The Material 3 Expressive interface offers System, Dark, Beige and AMOLED themes. Use the slider or pick a preset to generate matching shades for controls, highlights and panels.
- **Log.** Click **Копировать файл** (Copy file) or press <kbd>Ctrl</kbd> + <kbd>C</kbd> in the log to copy `journal.log`. Check it for private paths before sharing.

## Install on Omarchy

You need Hyprland and `gtk3`. Desktop playback requires `gtk-layer-shell`. Lock screen playback requires Hyprlock with `background.reload_cmd` support and a regular `~/.config/hypr/hyprlock.conf` file with a single shared background.

If upgrading, quit QuietFrame from the tray first. Save the [archive](https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/QuietFrame-1.1.0-beta.1-Omarchy-x86_64.tar.gz) and [SHA256SUMS.txt](https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/SHA256SUMS.txt) in the same directory. Run these commands there as your regular user.

```bash
sha256sum -c SHA256SUMS.txt &&
tar -xzf QuietFrame-1.1.0-beta.1-Omarchy-x86_64.tar.gz &&
cd QuietFrame-Omarchy &&
./install.sh &&
~/.local/bin/quietframe --desktop
```

## Start a slideshow

1. Choose **Рабочий стол** (Desktop) or **Блокировка** (Lock screen). Add at least two different JPEG, PNG, BMP or WebP photos.
2. Check the photos to include. The play button under the image starts a preview. Click **Включить** (Enable) at the bottom right to change the background.
3. Keep QuietFrame running for desktop playback. Press <kbd>F6</kbd> in the main window to skip a photo. For automatic startup, open the timer and tick **Запускать в трее при входе** (Start in tray at sign-in). The tray icon needs Waybar's `tray` module and AppIndicator for GTK 3.

> [!IMPORTANT]
> Anyone near your device can see your Hyprlock photos before you enter your password. QuietFrame backs up the lock configuration when you enable this mode. Once configured, Hyprlock can change photos while the app is closed.

Desktop playback pauses while the session is locked or all displays are off. All monitors show the same photo. Disabling the desktop slideshow restores the current Omarchy wallpaper.

**Beta status.** Desktop playback and both transitions were tested on headless Wayland with Sway. The test simulates Hyprland's active window and display power responses. Fullscreen, lock and wake on a physical Omarchy laptop still need testing.

[Setup, build and recovery guide in Russian](linux/README.md) · [Release notes](linux/RELEASE.md) · [Report an issue](https://github.com/Oreo1488/QuietFrame/issues/new/choose) · [MIT](LICENSE) · [Photo credits](docs/images/CREDITS.md)
