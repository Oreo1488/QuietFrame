# История версий · Changelog

## 1.0.0-beta.1 · Windows

- Новый интерфейс с сеткой и списком, крупным предпросмотром, переходами, четырьмя темами и выбором оттенка.
- Поддерживаются отдельные фото, выбор нескольких файлов и перенос из Проводника. Папки и отдельные файлы могут пересекаться. В общей очереди каждый путь появляется один раз.
- Время под фотографией открывает таймер для сети и батареи. «Показ» справа вверху открывает настройки переходов и кадрирования.
- Для нового профиля рабочего стола подборка создаётся пустой. Существующие подборки и интервалы 0.8.0 сохраняются.

**English** · Native gallery, individual photo selection, preview transitions, theme palette and per-power-source timing. Existing profiles are preserved.

## 0.8.0

- Добавлен режим «Рабочий стол». Его можно включать отдельно от показа при блокировке. Первая настройка копирует прежнюю подборку, затем настройки и очереди сохраняются независимо.
- Новые обои применяются через Windows. Кнопка «Следующее фото», F6 и меню трея переключают их вручную. Показ приостанавливается при блокировке, сне и выключении дисплея.
- Для запуска обоев при входе используйте пункт «Запускать в трее при входе в Windows». После обновления режим рабочего стола выключен.

**English** · Independent desktop and lock profiles, automatic pause and resume, next wallpaper from the window or tray, and optional desktop startup at sign-in. Desktop playback is opt-in.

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
