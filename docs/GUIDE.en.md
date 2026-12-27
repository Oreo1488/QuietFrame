# QuietFrame • Windows 11 x64

QuietFrame uses Windows to update the desktop and lock screen backgrounds with images from your local folders. The UI is in Russian. Use the labels below to find the corresponding controls.

## Install and verify

1. Download `QuietFrame-win64.zip` from https://github.com/Oreo1488/QuietFrame/releases/latest. The source archives do not contain a ready-to-run program.
2. To check the download in PowerShell, run `Get-FileHash .\QuietFrame-win64.zip -Algorithm SHA256` in the download folder. Compare the result with the ZIP entry in `SHA256SUMS.txt` attached to the release. A matching checksum verifies file integrity. The executable is unsigned.
3. Extract the archive to a permanent local folder. Open `QuietFrame.exe` as your usual Windows user. No installer or Rust toolchain is required.

## Choose one or both slideshows

The top **Включить** (Enable) and **Отключить** (Disable) buttons apply to the selected tab. Theme and log are shared. Each tab has independent folders, exclusions, framing, power settings and queue progress.

### Desktop

1. Select **Рабочий стол** (Desktop). The first visit copies lock settings once, without copying files. This mode is off by default. Use **Добавить папку** (folder with a plus sign) to add a folder.
2. Select your photos and click **Включить**. Confirm the change. All monitors receive the same picture, framed for the primary display. Click **Фон Windows** (Windows logo) to choose Picture if Spotlight or another wallpaper program interferes.
3. Click **Следующее фото** (Next photo), press F6 in the window, or use the tray menu to change the wallpaper immediately. Changes to desktop settings apply automatically. Use F5 after adding files to a folder with only one picture.
4. Leave QuietFrame running in the tray. To resume at sign-in, tick **Запускать в трее при входе в Windows**. Exiting stops desktop playback until you reopen the program. Disabling leaves the last frame in place. To restore a different wallpaper, choose it in Windows Settings.
5. Desktop playback pauses on session lock, suspend or display-off, and resumes on the active desktop. With low battery protection enabled, one photo remains until power returns or the battery rises above 15%.

### Lock screen

1. Choose **Блокировка** (Lock screen). Click **Добавить папку** (Add folder). Select a folder containing at least three photos that are safe for anyone near the computer to see. Uncheck individual files to exclude them. All checked photos across all folders participate.
2. Click **Фон Windows** or the Windows logo. Set **Personalize your lock screen** to **Picture** in Windows Settings.
3. Click **Включить** (Enable) in QuietFrame and confirm. Windows Task Scheduler will run QuietFrame for this user on session lock. The task survives a restart. It can replace a task from an older prototype.
4. Press Win + L. Leave the display on for 20–30 seconds and unlock. Open **Журнал** (Log) to see recent events. If only one picture appeared, check the troubleshooting section.

## Folders and controls

Open **Мои папки** (My folders) to see album covers. Choose an album to see the photo list and preview. **Папки** (Folders) returns to the overview. **Убрать папку** removes a folder from the selection and leaves its files on disk.

- **Включать подпапки** includes subfolders. Use **Обновить** (F5) to refresh. A new scan also runs when the slideshow starts and after a full cycle.
- **Перемешивать** shuffles the queue. QuietFrame remembers progress when you unlock. Changes to the file list or shuffle mode start a new cycle.
- **Выбрать все** and **Снять все** select or clear the current album. Space toggles the current item. Arrows change the preview. Enter expands it and Esc returns. Page Up and Page Down move one page.
- The sun and moon icons change between beige and dark themes. The setting affects the app only.

The app accepts JPEG, PNG, BMP and WebP on a local fixed disk. It skips symbolic links and placeholders requiring a download. The image size limits are 75 megapixels and 320 MB of decoded data.

## Framing and timing

Open **Показ** (Display). The preview uses the primary monitor's aspect ratio. Windows adds the clock, notifications and any transitions.

- **Умный** (Smart) fills the screen for similar aspect ratios and uses a blurred backdrop otherwise.
- **Заполнение** (Fill) crops around the center.
- **Вписать** (Fit) shows the entire image with black margins.
- **Размытие** (Blur) shows the entire image on a dimmed blurred background.

Open **Интервал и питание** (Interval and power). **От сети** means AC power and **От батареи** means battery. Both start at 5 seconds. Pick a preset, use + or −, or click a number, type 5–3600 and press Enter. Esc cancels editing. The desktop applies changes immediately. The next lock session uses the new lock settings.

![Timing panel in the beige theme](images/power.jpg)

The option **Один кадр при заряде 15% и ниже** shows just one image on battery at or below 15%. Windows can delay visible changes. The lock slideshow pauses on display-off and stops on unlock. After sleep it can resume if the session is locked. It does not prevent sleep, run before the first sign-in or cover an unlocked wake screen.

## Tray and startup

Closing or minimizing hides the window in the notification area. Check the arrow near the clock for hidden icons. Left-click the icon or launch the program again to restore it. Right-click opens the menu.

- **Запускать в трее при входе в Windows** adds or removes the optional per-user startup entry `QuietFrame Tray`. It starts disabled. With this option enabled, the settings app starts hidden and resumes desktop slides if enabled.
- **Выйти из QuietFrame** exits the settings app. The scheduled slideshow can still start without the icon.
- **Отключить** on the **Блокировка** tab disables the lock task. The last picture remains the background until you change it in Windows Settings.

## Troubleshooting

### Only one image

Make sure at least two different files are checked and the active interval is short enough. Check the battery threshold and the Windows background mode. In **Журнал** select **Открыть лог** (Open log). Look for **Сеанс заблокирован** (Session locked), followed by the interval, any pauses, skipped files and stop reasons. **Кадр принят Windows** means Windows accepted a frame. The visible background may update later.

### Slow startup

Exit through the tray and launch the app again. The log separates time to first paint (**Запуск**) from the two background operations, scanning photos (**Поиск фотографий**) and checking Task Scheduler (**Проверка Планировщика**). They overlap. The timer starts at process creation and excludes any earlier delay.

### Missing photos or failed startup

Try F5, a small local folder and a supported image. If you moved the executable, disable and re-enable the task and the optional tray startup from the new location. Keep the same executable path for future updates.

### Logs and privacy

Open `%LOCALAPPDATA%\QuietFrame` to find `journal.txt`, lock settings in `config.json`, desktop settings in `desktop.json`, queues and two cached wallpaper files. Desktop log entries start with **Рабочий стол**. Remove personal paths and names from any excerpts before opening a public issue. Do not upload the entire folder.

## Update or uninstall

Exit from the tray while Windows is unlocked and replace the EXE in place. Existing 0.6 and 0.7 preferences are preserved. Desktop rotation starts disabled. Legacy 0.4–0.5 default intervals of 15 seconds on AC and 30 on battery migrate to 5. You can select those values again.

Before moving or removing the program, disable both modes, set another Windows background and uncheck tray startup, then exit via the tray. Delete the extracted files. If you no longer need your local data, remove `%LOCALAPPDATA%\QuietFrame` after checking its contents. You can set another background in Windows Settings.
