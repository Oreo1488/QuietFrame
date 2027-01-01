# История версий · Changelog

## 1.1.0-beta.1 · Linux / Omarchy

- Активное полноэкранное окно Hyprland приостанавливает таймер обоев на всех мониторах. Автопаузу можно отключить в окне «Таймер и питание».
- При прерывании перехода «Плавно» или «Размытие» возвращается исходное фото. Следующий снимок остаётся в очереди.

**English** · Desktop playback pauses by default while the focused Hyprland window is fullscreen. Interrupted transitions restore the previous photo and keep the next one in the queue.

## 0.7.0

- Поиск фотографий и проверка Планировщика начинаются после появления окна. В журнале видны отдельные замеры времени.
- Значок в трее открывает окно и меню управления. Крестик и сворачивание освобождают кэш предпросмотра.
- Можно отдельно включить запуск значка при входе в Windows. Сканирование папок в этом режиме отложено до открытия настроек.

**English** · The window opens before the photo scan and scheduler check. Startup timings are logged. Closing or minimizing releases preview images and hides the window in the tray. Optional tray startup at sign-in defers scanning until the window opens.

## 0.6.0

- Интервал от 5 до 3600 секунд отдельно для сети и батареи. По умолчанию обе настройки равны 5 секундам.
- В панели питания появились готовые значения и точный ввод с клавиатуры.

**English** · Independent AC and battery intervals with presets and direct input, from 5 to 3600 seconds. Both default to 5 seconds.

## 0.5.0

- На главном экране появились карточки папок. Внутри папки доступны список снимков, миниатюры и большой предпросмотр.
- Добавлены бежевая тема и отдельная нижняя панель настроек.

**English** · Folder cards, thumbnails, an expandable preview, a beige theme and a separate settings panel.

## 0.4.0

- Версия на Rust для Windows 11 с подборкой локальных фотографий, заданием при блокировке сеанса и обработкой событий питания.

**English** · Rust app for Windows 11 with local folders, a session-lock task and display power notifications.
