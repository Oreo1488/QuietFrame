**Первая бета QuietFrame для Omarchy (Arch Linux x86_64, Hyprland и Hyprlock).**

[Скачать готовый архив](https://github.com/Oreo1488/QuietFrame/releases/download/linux-v0.7.0-beta.1/QuietFrame-Omarchy-x86_64.tar.gz) · [SHA-256](https://github.com/Oreo1488/QuietFrame/releases/download/linux-v0.7.0-beta.1/SHA256SUMS.txt) · [Инструкция и скриншоты](https://github.com/Oreo1488/QuietFrame/blob/linux-v0.7.0-beta.1/linux/README.md)

- Локальные фото на настоящем экране блокировки. Показ работает с закрытым окном.
- Предпросмотр и выбор снимков, четыре режима кадрирования, плавные переходы, тёмная и бежевая темы.
- По умолчанию 5 секунд. Интервалы от сети и от батареи настраиваются отдельно.
- Резервная копия конфигурации Hyprlock и восстановление при отключении. Установка без прав администратора.

### Быстрый старт

Скачайте оба файла из Assets, откройте терминал в папке загрузки и выполните команды.

```bash
sha256sum -c SHA256SUMS.txt &&
tar -xzf QuietFrame-Omarchy-x86_64.tar.gz &&
cd QuietFrame-Omarchy &&
./install.sh &&
~/.local/bin/quietframe
```

Выберите папку с несколькими снимками и нажмите **Включить**. Фотографии будут видны до ввода пароля. Нужны GTK 3 и стандартный конфиг Omarchy с одним общим фоном Hyprlock.

**Важно.** Omarchy может гасить экран уже через 3 секунды. Для проверки с включённым дисплеем выполните `OMARCHY_LOCK_ONLY=true omarchy-system-lock`. Команда блокирует текущий сеанс. Для отката нажмите **Отключить**.

Проверены смена кадров и восстановление конфигурации в изолированном профиле Linux. Реальная блокировка, выход из сна и значок Waybar на Omarchy требуют проверки на устройстве.

---

**English.** First Omarchy x86_64 beta. Requires GTK 3 and the stock Hyprlock configuration. Extract the archive and run `./install.sh` as your regular user. The interface is in Russian. The stable Windows build remains [available here](https://github.com/Oreo1488/QuietFrame/releases/latest).
