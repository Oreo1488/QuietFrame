<p align="center">
  <img src="docs/images/quietframe.svg" alt="" width="80">
</p>
<h1 align="center">QuietFrame для Omarchy</h1>
<p align="center"><b>Слайд-шоу из локальных фотографий для рабочего стола Hyprland и экрана блокировки Hyprlock</b></p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/tag/linux-v1.1.0-beta.1"><img alt="1.1.0-beta.1" src="https://img.shields.io/badge/Omarchy-1.1.0--beta.1-99483e"></a>
  <img alt="Linux x86_64" src="https://img.shields.io/badge/Linux-x86__64-275f58">
  <img alt="Rust 1.88" src="https://img.shields.io/badge/Rust-1.88-b65027?logo=rust">
  <a href="https://github.com/Oreo1488/QuietFrame/actions/workflows/linux.yml?query=branch%3Alinux%2Fomarchy"><img alt="Linux build" src="https://img.shields.io/github/actions/workflow/status/Oreo1488/QuietFrame/linux.yml?branch=linux%2Fomarchy&amp;label=Omarchy"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-455667"></a>
</p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/QuietFrame-1.1.0-beta.1-Omarchy-x86_64.tar.gz"><b>Скачать для Linux x86_64</b></a> ·
  <a href="https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/SHA256SUMS.txt">SHA-256</a> ·
  <a href="linux/README.md">Руководство</a> ·
  <a href="https://github.com/Oreo1488/QuietFrame/tree/main">Windows 11</a> ·
  <a href="README.en.md">English</a>
</p>

Соберите один альбом для рабочего стола и другой для экрана блокировки. Для каждого можно отдельно выбрать фотографии, кадрирование, порядок и время показа. QuietFrame обрабатывает снимки на компьютере и оставляет оригиналы на месте.

[![Сетка фотографий и предпросмотр обоев в тёмной теме](linux/docs/folders.png)](linux/docs/folders.png)

| Список и предпросмотр | Цвет и тема |
|:---:|:---:|
| [![Бежевая тема со списком файлов](linux/docs/preview.png)](linux/docs/preview.png) | [![Выбор оттенка и палитра интерфейса](docs/images/omarchy-palette.png)](docs/images/omarchy-palette.png) |

## Что нового в 1.1.0-beta.1

**Автопауза в полноэкранном режиме.** Когда активная игра, видео или другое приложение занимает весь экран, QuietFrame останавливает таймер обоев. После выхода из полного экрана отсчёт продолжается с оставшегося времени. Если пауза прервала «Плавно» или «Размытие», на экране останется исходное фото, а следующий снимок сохранит своё место в очереди. Обычное разворачивание окна и показ в Hyprlock работают как раньше.

Автопауза включена по умолчанию, в том числе после обновления. Чтобы её отключить, откройте **Рабочий стол**, нажмите **5 с** под фото или <kbd>T</kbd>, снимите флажок **Пауза в полноэкранном режиме** и нажмите **Готово**.

[![Автопауза в окне «Таймер и питание»](linux/docs/timer.png)](linux/docs/timer.png)

## Возможности

- **Галерея.** Добавляйте целые папки и отдельные фото из разных мест. Можно перетаскивать файлы в окно. Снимок, добавленный двумя способами, попадёт в очередь один раз.
- **Переходы.** В меню **Показ** справа вверху выберите **Плавно**, **Размытие** или **Сразу** для рабочего стола и предпросмотра. Анимациями экрана блокировки управляет Hyprlock.
- **Таймер.** Нажмите **5 с** под снимком и задайте интервал от 5 секунд до часа отдельно для сети и батареи. При заряде 15% и ниже можно ставить показ на паузу.
- **Оформление.** В интерфейсе в стиле Material 3 Expressive доступны системная, тёмная, бежевая и AMOLED-темы. Выберите цвет ползунком или нажмите на один из шести образцов. QuietFrame подберёт оттенки для кнопок, выделения и панелей.
- **Журнал.** Кнопка **Копировать файл** или <kbd>Ctrl</kbd> + <kbd>C</kbd> в журнале копирует `journal.log`. Перед отправкой проверьте, нет ли в нём личных путей.

## Установка в Omarchy

Нужны Hyprland и `gtk3`. Для рабочего стола установите `gtk-layer-shell`. Для блокировки потребуется Hyprlock с поддержкой `background.reload_cmd` и стандартным файлом `~/.config/hypr/hyprlock.conf` с одним общим фоном.

При обновлении сначала завершите QuietFrame через трей. Сохраните [архив](https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/QuietFrame-1.1.0-beta.1-Omarchy-x86_64.tar.gz) и [SHA256SUMS.txt](https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/SHA256SUMS.txt) в одну папку. Откройте в ней терминал и выполните команды без `sudo`.

```bash
sha256sum -c SHA256SUMS.txt &&
tar -xzf QuietFrame-1.1.0-beta.1-Omarchy-x86_64.tar.gz &&
cd QuietFrame-Omarchy &&
./install.sh &&
~/.local/bin/quietframe --desktop
```

## Первый показ

1. Выберите **Рабочий стол** или **Блокировка**. Добавьте хотя бы два разных снимка. Поддерживаются JPEG, PNG, BMP и WebP.
2. Отметьте фотографии галочками. Кнопка воспроизведения под снимком запускает предпросмотр. Чтобы сменить фон, нажмите **Включить** внизу справа.
3. Для смены обоев оставьте приложение запущенным. <kbd>F6</kbd> в главном окне переключает обои сразу. Для автозапуска откройте таймер и отметьте **Запускать в трее при входе**. Для значка нужны модуль `tray` в Waybar и AppIndicator для GTK 3.

> [!IMPORTANT]
> Снимки для Hyprlock видны до ввода пароля. При включении этого режима QuietFrame сохраняет резервную копию конфигурации. После настройки Hyprlock может менять снимки и при закрытом приложении.

Во время блокировки или отключения дисплеев показ на рабочем столе приостанавливается. На всех мониторах отображается один снимок. При отключении показа возвращаются обои текущей темы Omarchy.

**Статус беты.** Обои и оба перехода проверены в виртуальном сеансе Wayland с Sway. Тест имитирует ответы Hyprland об активном окне и питании дисплея. Полный экран, блокировку и пробуждение на реальном ноутбуке с Omarchy ещё предстоит проверить.

[Установка, сборка и восстановление](linux/README.md) · [Описание выпуска](linux/RELEASE.md) · [Сообщить об ошибке](https://github.com/Oreo1488/QuietFrame/issues/new/choose) · [MIT](LICENSE) · [Фотографии в примерах](docs/images/CREDITS.md)
