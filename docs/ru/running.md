# Engine R P01 · 2026-12-07

Распакуйте [релиз P01](https://github.com/crossducking/RAZDA4A-ENGINE/releases/tag/engine-r-p01) в новую папку или используйте [Start-P01.cmd](../../Start-P01.cmd). Выберите EXE игры, профиль Engine R P01 и нажмите Launch. Сохранения держите отдельно.

---

## Wave 14 · архивная инструкция

# Запуск

1. Распакуйте весь архив в папку на быстром SSD (держите `D3D12\`, `fidelityfx\` и `presets\` рядом с `.exe`).
2. Запустите `RAZDA4A XEN Launcher.exe` или `RAZDA4A XEN.bat` и выберите целевой исполняемый файл (или задайте `GAME_DIR` и `GAME_EXE` в `config.bat`).
3. Опционально: запустите `warm_shaders.bat` для предварительного прогрева кэша пайплайнов.

## Профили и пресеты

- `presets\1_Main_Native_Zero_Latency.bat` — профиль Main (Stage 3.8), чистый нативный рендер (`FG=0`, `VICTORY_FILE_PHYSICAL=0`, `VICTORY_STAGING_BAR=0`).
- `presets\2_Main_FrameGen_2x_Smooth.bat` — профиль Main с FSR 3.1.6 HUDLess Frame Generation 2x (`SUBMIT_FRAMES=1`, EMA-сглаживание).
- `presets\4_Safe_Mode_8GB_12GB_VRAM.bat` — безопасный режим для 8–12 ГБ VRAM / 16 ГБ RAM (`VICTORY_FILE_PHYSICAL=1`, `VICTORY_STAGING_BAR=0`, сниженные бюджеты текстур и VRAM).

Для систем с 16 ГБ RAM рекомендуется файл подкачки 32–48 ГБ на SSD (`pagefile_16gb_ram.ps1`).
