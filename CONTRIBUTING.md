# Разработка QuietFrame · Contributing

Вопросы и предложения можно писать по-русски или по-английски. Скрывайте личные данные в журнале и на скриншотах.

Issues and pull requests are welcome in Russian or English. Use sample images and remove usernames, device identifiers and photo paths from logs.

## Project map

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Normal launch, `--tray` and the scheduled `--locked` worker |
| `src/ui.rs`, `src/ui/` | Win32 events, drawing, preview decoding and tray controls |
| `src/lib.rs` | Folder scan, image framing, playback queue and Task Scheduler XML |
| `src/desktop.rs`, `src/wallpaper.rs` | Independent profiles, desktop events and Windows wallpaper updates |
| `src/catalog.rs`, `src/gallery.rs` | Cancellable scans, album selection and navigation |
| `src/timing.rs` | Intervals, migration, battery policy and stop conditions |
| `src/win.rs`, `src/worker.rs` | Local storage, scheduled task, session state and Windows lock screen API |
| `build.rs` | Application icon and Windows resources |

## Build and test

Use an x64 Developer PowerShell with Rust 1.88, MSVC Build Tools and the Windows SDK. The SDK's `rc.exe` embeds the application icon. The GitHub workflow uses the MSVC target. The first v0.7.0 download was built with the GNU target.

```powershell
cargo fmt --all -- --check
cargo test --locked
cargo build --release --locked
.\target\release\quietframe.exe
```

Portable library tests also run with `cargo test --lib --locked` on Linux. Windows-specific behavior needs a Windows session. For UI changes, check both themes, display scaling and the tray. For slideshow changes, use a disposable photo folder with at least three different images. Check Win + L, sleep and wake with the session locked, and unlock. Verify that the worker stops after unlock. Disable the task and optional tray startup before removing a test build.

The ignored `desktop_windows` test temporarily changes wallpaper in a disposable session. Hosted Windows CI runs it against the release build and restores the original wallpaper. It sends simulated notifications only to the test window. If the session has no active desktop, the log reports an idle-only check.

## Releases

1. Update the package version in `Cargo.toml` and `Cargo.lock`, the UI version, both guides and `CHANGELOG.md`. Update `THIRD-PARTY-NOTICES.txt` if dependencies changed.
2. Run the build above, then `python scripts/package.py` with Python 3.11 or newer. For a cross-build, pass `--exe` and the executable path. Check the ZIP, the standalone EXE and `SHA256SUMS.txt` in `release/`. Keep generated files out of Git.
3. After a Windows smoke test and review, push an annotated tag in the form `vMAJOR.MINOR.PATCH` pointing to the approved commit. The tag must match the package version.
4. [Windows x64](.github/workflows/windows.yml) tests and packages pushes to `main`, pull requests, manual runs and version tags. Only a pushed version tag can publish a release. An existing release is preserved. Check the published SHA-256 values and download links.
