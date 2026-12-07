# Engine R P01 · 2026-12-07

Если в списке нет профиля P01, откройте лаунчер внутри комплекта P01. Проверьте .NET 8 Desktop Runtime x64, [суммы](../../P01-SHA256SUMS.txt), свободное место и журнал logs/last_run.log. Не публикуйте исходные журналы.

---

## Wave 14 · архивная инструкция

# Решение проблем

- **Лаунчер не открывается:** установите .NET 8 Desktop Runtime или запускайте через `RAZDA4A XEN.bat` (PowerShell-интерфейс).
- **Нехватка памяти / чёрный экран на 8–12 ГБ VRAM или 16 ГБ RAM:** используйте `presets\4_Safe_Mode_8GB_12GB_VRAM.bat` (включает `VICTORY_FILE_PHYSICAL=1` и сниженные лимиты VRAM) и задайте файл подкачки 32–48 ГБ на SSD (`pagefile_16gb_ram.ps1`).
- **Почему `VICTORY_FILE_PHYSICAL` и `VICTORY_STAGING_BAR` выключены по умолчанию в `RAZDA4A XEN.bat`?** На Windows 10 WDDM 2.7 и системах без ReBAR куча GPU Upload BAR недоступна, а файловые физические секции могут вызывать задержки на более медленных дисках. В Main они отключены ради стабильности; Safe Mode включает `VICTORY_FILE_PHYSICAL=1` при нехватке RAM.
- **Ложное срабатывание Windows Defender:** неподписанные open-source бинарники часто вызывают ML-предупреждения. Проверьте хеши по [`SHA256SUMS.txt`](../../SHA256SUMS.txt) или соберите проект из ветки [`dev`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/dev).
- **Отчёты об ошибках:** запустите `collect_logs.bat` (автоматически скрывает имя пользователя и пути) и прикрепите файл в [GitHub Issues](https://github.com/crossducking/RAZDA4A-ENGINE/issues).
