<p align="center">
  <img src="docs/images/quietframe.svg" alt="" width="76">
</p>
<h1 align="center">QuietFrame</h1>
<p align="center"><b>Слайд-шоу на рабочем столе и экране блокировки Windows 11</b></p>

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

Выберите фотографии для рабочего стола и отдельно для экрана блокировки. Используйте один режим или включите оба. При <kbd>Win</kbd> + <kbd>L</kbd> обои рабочего стола встают на паузу, а после разблокировки снова меняются. Фотографии обрабатываются локально.

[![Тёмная тема. Выбор фотографий в папке и предпросмотр кадра](docs/images/preview.jpg)](docs/images/preview.jpg)

| [Мои папки](docs/images/folders.jpg) | [Интервал и питание](docs/images/power.jpg) |
|:---:|:---:|
| [![Карточки папок в бежевой теме](docs/images/folders.jpg)](docs/images/folders.jpg) | [![Отдельное время для сети и батареи](docs/images/power.jpg)](docs/images/power.jpg) |

## Первый запуск

1. Скачайте **QuietFrame-win64.zip** из [последнего релиза](https://github.com/Oreo1488/QuietFrame/releases/latest). Распакуйте в постоянную локальную папку и запустите `QuietFrame.exe`. Устанавливать Rust не нужно.
2. Выберите **Рабочий стол** или **Блокировка** сверху. Нажмите **Добавить папку** и отметьте нужные фото. При первом открытии рабочего стола QuietFrame один раз копирует текущую подборку блокировки. Дальше папки, отметки, интервалы и кадрирование сохраняются раздельно.
3. Для рабочего стола нажмите **Включить**. Кнопка **Следующее фото** или <kbd>F6</kbd> переключает обои сразу. Оставьте программу в трее.
4. Для показа при блокировке выберите **Блокировка → Фон Windows** и установите фон **Фото**. В QuietFrame нажмите **Включить** и подтвердите создание задания в Планировщике. Проверьте через <kbd>Win</kbd> + <kbd>L</kbd>.

> [!IMPORTANT]
> Снимки вкладки «Блокировка» видны до ввода пароля. После отключения любого режима его последний кадр останется фоном, пока вы не смените его в Windows.

## Настройка показа

- **Подборка.** Добавляйте локальные папки с JPG, PNG, BMP или WebP. Можно включить подпапки и перемешивание. Очередь сохраняется между блокировками.
- **Кадрирование.** Выберите «Умный», «Заполнение», «Вписать» или «Размытие». Предпросмотр учитывает пропорции основного экрана.
- **Питание.** По умолчанию кадр меняется каждые 5 секунд. Для сети и батареи можно отдельно задать 5–3600 секунд. При заряде до 15% включительно доступен режим одного кадра.
- **Трей.** Крестик скрывает окно. Левый щелчок по значку возвращает его, правый открывает меню. Для автоматической смены обоев после перезагрузки отметьте **Запускать в трее при входе в Windows**. Показ при блокировке запускается через Планировщик независимо от трея.

## Что зависит от Windows

QuietFrame рассчитан на Windows 11 x64, включая Home. Все мониторы получают один кадр в пропорциях основного дисплея. При отключении дисплея обработка приостанавливается. После сна показ зависит от состояния сеанса. До первого входа в систему оба режима не запускаются. Переходы и фактическое время обновления фона контролирует Windows.

Сборка без цифровой подписи. [В руководстве](docs/GUIDE.ru.md) описаны проверка файла, обновление, диагностика и удаление.

## Разработка

Для сборки нужны Rust 1.88+, MSVC Build Tools и Windows SDK. Выполните следующие команды в Developer PowerShell для Windows x64.

```powershell
cargo test --locked
cargo build --release --locked
```

Готовая программа появится в `target\release\quietframe.exe`. См. [структуру проекта и выпуск версий](CONTRIBUTING.md) и [формы для сообщений об ошибках и предложений](https://github.com/Oreo1488/QuietFrame/issues/new/choose).

Код распространяется по [лицензии MIT](LICENSE). [Лицензии зависимостей](THIRD-PARTY-NOTICES.txt) · [Фотографии в примерах](docs/images/CREDITS.md)
