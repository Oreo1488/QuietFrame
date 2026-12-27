<p align="center">
  <img src="docs/images/quietframe.svg" alt="" width="76">
</p>
<h1 align="center">QuietFrame</h1>
<p align="center"><b>Слайд-шоу для рабочего стола и экрана блокировки Omarchy</b> · Linux x86_64 · Hyprland + Hyprlock</p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/download/linux-v0.8.0-beta.1/QuietFrame-Omarchy-x86_64.tar.gz"><b>Скачать Linux-бету</b></a> ·
  <a href="linux/README.md">Установка и настройка</a> ·
  <a href="https://github.com/Oreo1488/QuietFrame/tree/main">Версия для Windows 11</a>
</p>

[![QuietFrame • Omarchy](linux/docs/folders.png)](linux/README.md)

## Версия для Windows 11

<p align="center"><b>Ваши фотографии на экране блокировки Windows 11</b></p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Oreo1488/QuietFrame?color=176856&amp;label=QuietFrame"></a>
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows_11-x64-2164b4">
  <img alt="Rust 1.88" src="https://img.shields.io/badge/Rust-1.88-b65027?logo=rust">
  <a href="https://github.com/Oreo1488/QuietFrame/actions/workflows/windows.yml"><img alt="Windows build" src="https://img.shields.io/github/actions/workflow/status/Oreo1488/QuietFrame/windows.yml?label=Windows%20x64"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-455667"></a>
</p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/latest/download/QuietFrame-win64.zip"><b>Скачать ZIP для Windows</b></a> ·
  <a href="docs/GUIDE.ru.md">Руководство</a> ·
  <a href="CHANGELOG.md">История версий</a> ·
  <a href="README.en.md">English</a>
</p>

Нажмите <kbd>Win</kbd> + <kbd>L</kbd>, и QuietFrame начнёт показывать снимки из выбранных папок по одному, без коллажей. При разблокировке показ завершится. Фотографии обрабатываются на компьютере.

[![Тёмная тема. Выбор фотографий в папке и предпросмотр кадра](docs/images/preview.jpg)](docs/images/preview.jpg)

| [Мои папки](docs/images/folders.jpg) | [Интервал и питание](docs/images/power.jpg) |
|:---:|:---:|
| [![Карточки папок в бежевой теме](docs/images/folders.jpg)](docs/images/folders.jpg) | [![Отдельное время для сети и батареи](docs/images/power.jpg)](docs/images/power.jpg) |

## Первый запуск

1. Скачайте **QuietFrame-win64.zip** из [последнего релиза](https://github.com/Oreo1488/QuietFrame/releases/latest). Распакуйте в постоянную локальную папку и запустите `QuietFrame.exe`. Устанавливать Rust не нужно.
2. Нажмите **Добавить папку**. Выберите несколько снимков и снимите галочки с тех, которые хотите пропустить.
3. Нажмите **Экран блокировки**. В открывшихся параметрах Windows выберите фон **Фото**.
4. Вернитесь в QuietFrame, нажмите **Включить** и подтвердите создание задания в Планировщике Windows. Заблокируйте компьютер на 20–30 секунд для проверки.

> [!IMPORTANT]
> Фотографии видны до ввода пароля. После отключения показа последний кадр останется фоном, пока вы не смените его в параметрах Windows.

## Настройка показа

- **Подборка.** Добавляйте локальные папки с JPG, PNG, BMP или WebP. Можно включить подпапки и перемешивание. Очередь сохраняется между блокировками.
- **Кадрирование.** Выберите «Умный», «Заполнение», «Вписать» или «Размытие». Предпросмотр учитывает пропорции основного экрана.
- **Питание.** По умолчанию кадр меняется каждые 5 секунд. Для сети и батареи можно отдельно задать 5–3600 секунд. При заряде до 15% включительно доступен режим одного кадра.
- **Трей.** Крестик скрывает окно. Левый щелчок по значку возвращает его, правый открывает меню. Запуск значка при входе в Windows включается отдельно. Для показа достаточно задания Планировщика.

## Что зависит от Windows

QuietFrame рассчитан на Windows 11 x64, включая Home. Сеанс должен быть заблокирован. После сна показ может продолжиться, если сеанс остался заблокированным. До первого входа в систему и при открытии крышки без блокировки показ не запускается. Переходы и фактическое время обновления фона контролирует Windows.

Сборка без цифровой подписи. [В руководстве](docs/GUIDE.ru.md) описаны проверка файла, обновление, диагностика и удаление.

## Разработка

Для сборки нужны Rust 1.88+, MSVC Build Tools и Windows SDK. Выполните следующие команды в Developer PowerShell для Windows x64.

```powershell
cargo test --locked
cargo build --release --locked
```

Готовая программа появится в `target\release\quietframe.exe`. См. [структуру проекта и выпуск версий](CONTRIBUTING.md) и [формы для сообщений об ошибках и предложений](https://github.com/Oreo1488/QuietFrame/issues/new/choose).

Код распространяется по [лицензии MIT](LICENSE). [Лицензии зависимостей](THIRD-PARTY-NOTICES.txt) · [Фотографии в примерах](docs/images/CREDITS.md)
