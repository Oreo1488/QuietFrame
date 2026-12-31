# QuietFrame 1.1.0 for Windows 11 x64

Version 1.1.0 automatically pauses the desktop slideshow while a foreground game, video or browser fills a monitor.

## Install or upgrade

Extract the whole ZIP to a permanent folder on a fixed local drive. Run QuietFrame.exe as your regular Windows user. The executable is unsigned. No Rust installation is required. To check the extracted file, compare the result of this PowerShell command with SHA256.txt.

Get-FileHash .\QuietFrame.exe -Algorithm SHA256

To upgrade from an earlier version, exit the old app from its tray menu first. Back up the executable and %LOCALAPPDATA%\QuietFrame. Replace the EXE at its existing path. Both builds share the same settings directory. An already enabled desktop slideshow can resume immediately. If the path changes, turn off the existing lock task and tray startup, then enable them again from the new location.

## Photos and preview

The interface is in Russian. Select Рабочий стол (desktop) or Блокировка (lock screen) on the left. The two have independent sources, exclusions, queues and timers. Use Добавить фото for individual photos, including Ctrl or Shift multi-selection. Repeat for other folders. Добавить папку adds an entire folder. You can also drop files and folders from Explorer.

Supported local formats include JPEG, PNG, BMP and WebP. Network paths, links and cloud placeholders requiring a download are skipped. Моя подборка combines all sources and removes duplicate paths. Отдельные фото lists individual selections. Selecting a folder filters the preview. The actual slideshow uses all checked photos in the current profile. Removing a reference never deletes the original file. If a photo also belongs to an added folder, uncheck it to exclude it from playback. F5 refreshes the collection. Use Недоступно and Указать путь to locate moved individual files.

Switch between Сетка (grid) and Список (list). Click a photo to preview it. The triangle below the photo starts or pauses the preview. The top-right corner of the photo expands it. Use the arrows to step through photos, Space to toggle inclusion, Enter to expand, and Esc to close a panel. P toggles preview playback, T opens timing and O opens the photo picker.

## Timing and style

Click the current interval below the preview, initially 5 с. Select Сеть (AC) or Батарея (battery) and click a preset. Alternatively, enter 5 to 3600 whole seconds and press Применить (apply). Power saving pauses after one frame at 15% charge or less.

Показ at the top right controls desktop and preview transitions, framing, dimming, background blur, shuffle and subfolders. Попробовать previews a transition. Windows controls lock screen transitions. Оформление opens system, dark, beige and AMOLED themes, a hue slider, suggested colors and a reduced motion option. Press Применить to save or Отмена to cancel.

The first wallpaper appears without an effect. With at least two photos enabled, select Размытие (blur), Плавно (crossfade) or Сразу (instant). Press Готово and use F6 in the main window or Next from the tray. The effect also applies to automatic desktop changes. Попробовать affects only the preview.

Windows animation effects must be enabled and the app’s reduced motion option must be off. On a single monitor QuietFrame uses the Windows desktop slideshow. Windows controls the dissolve. Blur adds a softened blend of the current and incoming photos as an intermediate wallpaper. QuietFrame replaces the Windows background collection and temporarily sets the shell interval to one day with shuffle off, so that only the app advances the queue. A pause or normal exit pins the last sharp photo and restores the previous timer and shuffle settings. After a crash, restart QuietFrame and disable playback or choose Picture in Windows background settings. With multiple monitors or an unavailable slideshow service, QuietFrame sets the wallpaper directly. Transitions may appear abrupt.

Automatic playback, F6, tray controls and the diagnostic share one transition path. If Windows returns 0x80004001 while advancing, QuietFrame prepares the slideshow before every change and uses SetWallpaper for the remaining steps. The log shows совместимость until the next launch. Running the diagnostic is optional.

## Fullscreen pause

This option defaults to on, including after an upgrade. In Рабочий стол (desktop), click the interval below the preview or press T. Toggle Пауза в полноэкранном режиме (fullscreen pause). The change is saved immediately. Lock screen playback is independent.

The foreground window must cover its monitor, including the taskbar area. Borderless games and fullscreen videos qualify. A maximized window with the taskbar visible keeps the slideshow running. All monitors share the same queue. Switching to a normal window resumes the countdown if the session is unlocked and the display is on.

To test, set the timer to 5 seconds and press F11 in a browser. Wait 15 seconds, press F11 again and open Журнал (log). There should be no desktop frames between the pause and resume messages. QuietFrame does not record active window titles.

## Check both effects and copy the log

1. Enable the desktop slideshow with at least two different pictures. Select an effect and a 5-second interval. Minimize all windows and watch two automatic changes after the first photo appears.
2. Open Журнал or the tray menu and choose Тест переходов. The app hides its window, advances the queue to try both effects, and reopens the log. The selected effect and interval are preserved.
3. During this test only, the app compares colors at 12 exposed desktop points. It logs counts without storing images or color values. Similar pictures or overlapping windows can make this check inconclusive. A check mark after AdvanceSlideshow confirms the monitor’s selected file. SetWallpaper and SPI indicate direct changes.
4. Use Копировать файл or Ctrl+C in Журнал, or Копировать файл журнала in the tray. Paste journal.txt with Ctrl+V in Explorer or an app that accepts files. The clipboard points to the current log, which may keep growing. Check for sensitive paths before sharing.

## Enable a slideshow

Click Включить at the bottom right to enable the selected profile. Confirm the change. Отключить disables it. Windows keeps the last image until you change the background manually.

Desktop playback applies one photo to all monitors while the app is open or in the tray. Use F6 to switch immediately. Playback pauses during lock, display off and sleep.

For the lock screen, review all checked photos first. Anyone near the PC may see them before sign-in. In Windows Settings, select Personalization, Lock screen, Picture. Use Блокировка and Включить in QuietFrame to create a per-user task in Task Scheduler. Try three photos at five seconds each, press Win + L, and wait 20–30 seconds with the display on. This requires an actual locked session. Windows may defer refreshing a background after accepting it. Check Журнал (log) after unlocking.

## Tray and removal

Closing or minimizing the window hides it in the notification area, stops preview playback and releases cached photos. Reopen with the tray icon or run the same EXE again. Right-click the icon for Запускать в трее при входе в Windows (start in the tray at sign-in) and Выйти из QuietFrame (exit). Exiting stops desktop playback. The lock task runs separately.

Before removing the app, disable both profiles and tray startup, exit the app and reset your Windows backgrounds. Delete the extracted folder. Settings, queues, prepared wallpaper files and journal.txt remain in %LOCALAPPDATA%\QuietFrame. Delete that data only for a full reset.
