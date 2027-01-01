<p align="center">
  <img src="docs/images/quietframe.svg" alt="" width="80">
</p>
<h1 align="center">QuietFrame</h1>
<p align="center"><b>Слайд-шоу на рабочем столе и экране блокировки Windows 11</b></p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Oreo1488/QuietFrame?color=9c4435&amp;label=QuietFrame"></a>
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows_11-x64-2164b4">
  <img alt="Rust 1.88" src="https://img.shields.io/badge/Rust-1.88-b65027?logo=rust">
  <a href="https://github.com/Oreo1488/QuietFrame/actions/workflows/windows.yml"><img alt="Windows build" src="https://img.shields.io/github/actions/workflow/status/Oreo1488/QuietFrame/windows.yml?branch=main&amp;label=Windows%20x64"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-455667"></a>
</p>

<p align="center">
  <a href="https://github.com/Oreo1488/QuietFrame/releases/download/v1.1.0/QuietFrame-1.1.0-win64.zip"><b>Скачать QuietFrame 1.1.0 для Windows x64</b></a> ·
  <a href="docs/GUIDE.ru.md">Руководство</a> ·
  <a href="https://github.com/Oreo1488/QuietFrame/tree/linux/omarchy">Linux · Omarchy</a> ·
  <a href="README.en.md">English</a>
</p>

Соберите слайд-шоу из фотографий на компьютере. Например, оставьте семейные снимки на рабочем столе, а для экрана блокировки выберите пейзажи. У каждого режима свои фотографии, порядок, кадрирование и таймер. Все снимки обрабатываются локально.

[![QuietFrame 1.0.0 в тёмной теме. Сетка фотографий и предпросмотр обоев рабочего стола](docs/images/gallery.png)](docs/images/gallery.png)

## Что нового в 1.1.0

**Автопауза в полноэкранном режиме.** Когда игра, видео или браузер занимают весь экран, QuietFrame приостанавливает смену обоев. Вернитесь на рабочий стол, и таймер продолжит отсчёт с того же кадра. Если пауза застала переход «Размытие», на фоне останется последнее чёткое фото.

Функция включена по умолчанию. Чтобы её отключить, выберите **Рабочий стол**, нажмите на время под фото или клавишу <kbd>T</kbd> и выключите **Пауза в полноэкранном режиме**. Настройка не влияет на экран блокировки.

## Возможности

| [Показ](docs/images/playback.png) | [Таймер](docs/images/timer.png) | [Цвет и тема](docs/images/palette.png) |
|:---:|:---:|:---:|
| [![Выбор перехода и кадрирования в теме AMOLED](docs/images/playback.png)](docs/images/playback.png) | [![Таймер и питание с переключателем полноэкранной паузы](docs/images/timer.png)](docs/images/timer.png) | [![Бежевая тема с синей палитрой](docs/images/palette.png)](docs/images/palette.png) |

- **Галерея.** Добавляйте целые папки и отдельные фото из разных мест. Переключайтесь между сеткой и списком. Щелчок по снимку открывает предпросмотр, галочка включает его в показ.
- **Переходы на рабочем столе.** В меню **Показ** справа вверху выберите **Плавно**, **Размытие** или **Сразу**. Таймер и ручная смена обоев теперь используют тот же механизм, что и тест переходов.
- **Таймер под фото.** Нажмите **5 с** и задайте интервал от 5 секунд до часа отдельно для сети и батареи. При заряде 15% и ниже показ можно ставить на паузу.
- **Оформление в стиле Material 3 Expressive.** Выберите системную, тёмную, бежевую или AMOLED-тему. QuietFrame подберёт оттенки для кнопок, панелей и выделения по одному выбранному цвету.

## Первый запуск

1. Распакуйте [ZIP для Windows 11 x64](https://github.com/Oreo1488/QuietFrame/releases/download/v1.1.0/QuietFrame-1.1.0-win64.zip) в постоянную папку и запустите `QuietFrame.exe`. Подходит Windows 11 Home. Устанавливать Rust не нужно.
2. Выберите **Рабочий стол** или **Блокировка**. Перетащите папку или несколько файлов из Проводника. Поддерживаются JPEG, PNG, BMP и WebP на локальном диске.
3. Отметьте хотя бы два снимка. Треугольник под фото запустит предпросмотр. Для смены фона в Windows нажмите **Включить** внизу справа.

| Режим | Как пользоваться |
| --- | --- |
| **Рабочий стол** | Подтвердите замену обоев. Нажмите <kbd>F6</kbd> в главном окне, чтобы перейти к следующему снимку. Крестик скрывает окно в трей. В меню значка можно включить запуск при входе в Windows. |
| **Блокировка** | Сначала откройте **Фон Windows** и выберите **Фото** для экрана блокировки. При включении показа подтвердите создание задания в Планировщике. Проверьте результат через <kbd>Win</kbd> + <kbd>L</kbd>. |

> [!IMPORTANT]
> Фотографии на экране блокировки видны до ввода пароля. Пока сеанс заблокирован, показ на рабочем столе приостановлен. После разблокировки он продолжится.

## Полезно знать

<details>
<summary><b>Как проверить переходы и скопировать журнал?</b></summary>

Включите показ на рабочем столе и откройте **Журнал → Тест переходов**. QuietFrame скроет окно и покажет оба эффекта на обоях. Для обычного слайд-шоу запускать тест не нужно.

На одном мониторе QuietFrame использует системное слайд-шоу Windows. На нескольких мониторах появляется одно и то же фото, а плавность зависит от Windows. На экране блокировки переходами управляет сама Windows.

В журнале нажмите **Копировать файл** или <kbd>Ctrl</kbd> + <kbd>C</kbd>. Вставьте `journal.txt` через <kbd>Ctrl</kbd> + <kbd>V</kbd>. Перед отправкой проверьте, нет ли в нём личных путей.

</details>

<details>
<summary><b>Как обновиться до 1.1.0?</b></summary>

В меню трея выберите **Выйти из QuietFrame**. Замените `QuietFrame.exe` по прежнему пути и запустите его. Подборки и настройки сохранятся.

Программа без цифровой подписи. [Контрольные суммы SHA-256](https://github.com/Oreo1488/QuietFrame/releases/download/v1.1.0/SHA256SUMS.txt) · [Инструкция по обновлению](docs/GUIDE.ru.md) · [История версий](CHANGELOG.md)

</details>

## Linux

Для Omarchy x86_64 с Hyprland и Hyprlock доступна [отдельная бета 1.0.0-beta.1](https://github.com/Oreo1488/QuietFrame/releases/tag/linux-v1.0.0-beta.1). [Установка и настройка](https://github.com/Oreo1488/QuietFrame/blob/linux/omarchy/linux/README.md)

## Сборка для Windows

Понадобятся Rust 1.88 или новее, MSVC Build Tools и Windows SDK. В Developer PowerShell для x64 выполните

```powershell
cargo test --locked
cargo build --release --locked
```

Готовая программа появится в `target\release\quietframe.exe`.

[Разработка](CONTRIBUTING.md) · [Сообщить об ошибке](https://github.com/Oreo1488/QuietFrame/issues/new/choose) · [Лицензия MIT](LICENSE) · [Лицензии зависимостей](THIRD-PARTY-NOTICES.txt) · [Фотографии в примерах](docs/images/CREDITS.md)
