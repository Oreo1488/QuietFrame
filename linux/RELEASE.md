**QuietFrame 1.1.0-beta.1 для Omarchy · Linux x86_64**

[Скачать архив](https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/QuietFrame-1.1.0-beta.1-Omarchy-x86_64.tar.gz) · [SHA-256](https://github.com/Oreo1488/QuietFrame/releases/download/linux-v1.1.0-beta.1/SHA256SUMS.txt) · [Руководство](https://github.com/Oreo1488/QuietFrame/blob/linux-v1.1.0-beta.1/linux/README.md) · [English](https://github.com/Oreo1488/QuietFrame/blob/linux-v1.1.0-beta.1/README.en.md)

### Автопауза обоев в полноэкранном режиме

- Откройте игру или видео на весь экран, и QuietFrame приостановит смену обоев на всех мониторах. Когда активное окно выйдет из полного экрана или фокус перейдёт к обычному окну, таймер продолжит отсчёт. Простое разворачивание окна паузу не включает.
- Если пауза прервала «Плавно» или «Размытие», QuietFrame вернёт исходное фото и сохранит следующий снимок в очереди.
- Показ в Hyprlock работает независимо. QuietFrame запрашивает состояние активного окна через локальный сокет Hyprland. Названия окон в журнал не попадают.

**Автопауза включена по умолчанию**, в том числе при обновлении. Для отключения откройте **Рабочий стол** → **5 с** или нажмите **T**, снимите флажок **Пауза в полноэкранном режиме** и нажмите **Готово**. [Посмотреть настройку](https://github.com/Oreo1488/QuietFrame/blob/linux-v1.1.0-beta.1/linux/docs/timer.png)

**English** · The desktop slideshow now pauses by default while the focused Hyprland window is fullscreen. It resumes with the remaining time and keeps the photo queue intact. Hyprlock playback is independent.

### Установка и обновление

Нужны Omarchy x86_64, Hyprland и `gtk3`. Для обоев установите `gtk-layer-shell`. Для экрана блокировки нужен Hyprlock с поддержкой `background.reload_cmd`.

При обновлении завершите предыдущую версию через трей. Сохраните архив и `SHA256SUMS.txt` в одну папку. Откройте в ней терминал и выполните команды без `sudo`.

```bash
sha256sum -c SHA256SUMS.txt &&
tar -xzf QuietFrame-1.1.0-beta.1-Omarchy-x86_64.tar.gz &&
cd QuietFrame-Omarchy &&
./install.sh &&
~/.local/bin/quietframe --desktop
```

Для первого запуска выберите хотя бы два снимка и нажмите **Включить**. Если показ уже работает, сохраните изменения кнопкой **Применить**. Для смены обоев оставьте приложение запущенным.

**Важно.** Снимки Hyprlock видны до ввода пароля. Анимациями блокировки управляет Hyprlock. При включении QuietFrame сохраняет исходную конфигурацию.

**Статус беты.** Обои и оба перехода проверены в виртуальном сеансе Wayland с Sway. Тест имитирует ответы Hyprland об активном окне и питании дисплея. Полный экран, блокировку и пробуждение на реальном ноутбуке с Omarchy ещё предстоит проверить.
