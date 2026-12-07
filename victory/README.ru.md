> **Engine R P01** · [Сборка обоих EXE и запуск P01](../README.ru.md). Ниже сохранена документация предыдущей версии Wave.

<p align="center">
  <a href="README.md">English</a> · <b>Русский</b>
</p>

# RAZDA4A XEN — Активная ветка исходников релиза (`release/stage38-main`, Wave 15)

> **Хочешь просто скачать и играть?** Готовая сборка с `.NET 8 WPF` GUI-лаунчером, DLL и пресетами лежит в ветке **[`main`](https://github.com/crossducking/RAZDA4A-XEN/tree/main)** ([скачать `main.zip`](https://github.com/crossducking/RAZDA4A-XEN/archive/refs/heads/main.zip)).
> Ветка **`release/stage38-main`** содержит 100% актуального исходного кода Rust-рантайма, WPF-лаунчера, чистых пресетов, телеметрии и тестов, из которых собран текущий рабочий релиз **Wave 15** в `main`.

## Структура репозитория

| Путь | Назначение |
|---|---|
| `apps/victory/` | Основной бинарь рантайма (`RAZDA4A_XEN.exe` / `victory.exe`) |
| `crates/victory-gpu/` | D3D12-слой трансляции, пулы записи команд (`thin`), кэширование дескрипторов `TemplateTable` / 128-бит `FreshTable`, пулы `Deferred`, ARX `CARD_COMPARE`, FSR 3.1.6 FG и FSR 4.1.2 ML, HUD/баннер и 120-колоночная телеметрия |
| `crates/victory-hle/` | HLE-модули (`xmem` батчинг scatter-страниц, `audio` декодер XMA, `gameinput`, `bink` пропуск интро, виртуализация аффинности потоков) |
| `crates/victory-formats/` | Консольные форматы текстур и буферов + `O(1)` 10-битный декодер Хаффмана XMA |
| `tools/launcher/` | `.NET 8 WPF` GUI-лаунчер (`RAZDA4A XEN Launcher.exe`, без внешних NuGet-зависимостей) |
| `xtask/` | Автопроверки: `agility` (D3D12 Agility SDK), `policy` (чистота ассетов/марок), `switches` (сверка флагов в доках) |
| `presets/`, `RAZDA4A XEN.bat`, `launcher_ui.ps1` | Чистые рабочие пресеты (`1_Main_Native_Zero_Latency.bat`, `2_Main_FrameGen_2x_Smooth.bat`, `4_Safe_Mode_8GB_12GB_VRAM.bat`) и резервный PowerShell-лаунчер |
| `docs/` | Архитектура, политика ассетов, правила README (`docs/README-RULES.md`) и отчёты замеров (`docs/reports/`) |

## Сборка и запуск актуальной рабочей версии (Wave 15)

### Требования
- **Windows 10/11 x64**
- **Rust MSVC toolchain** (см. `rust-toolchain.toml` — никогда не используйте `-gnu`)
- **`.NET 8 SDK`** (только для пересборки `RAZDA4A XEN Launcher.exe`)

### 1. Сборка D3D12-рантайма (`victory.exe` -> `RAZDA4A_XEN.exe`)

```powershell
# Скачать Windows 10 D3D12 Agility SDK (один раз после клонирования)
cargo xtask agility

# Портативная release-сборка x86-64-v3 (AMD Zen 2-5 и Intel Haswell-Arrow Lake)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --release --locked --bin victory
```

Готовый бинарь: `target\release\victory.exe`. Скопируйте его в папку релиза под именем `RAZDA4A_XEN.exe` рядом с `D3D12\`, `fidelityfx\` и `presets\`.

### 2. Сборка `.NET 8 WPF` GUI-лаунчера (`RAZDA4A XEN Launcher.exe`)

```powershell
dotnet publish tools\launcher\Razda4aXen.Launcher.csproj `
  -c Release -r win-x64 --self-contained false `
  -p:PublishSingleFile=true
```

### 3. Инструкция по запуску (активный профиль Main)

1. Положите собранный `RAZDA4A_XEN.exe` в корень сборки рядом с папками `D3D12\`, `fidelityfx\`, `presets\` и лаунчерами `RAZDA4A XEN Launcher.exe` / `RAZDA4A XEN.bat`.
2. Запустите **`RAZDA4A XEN Launcher.exe`** (или **`RAZDA4A XEN.bat`**, если не установлен `.NET 8 Desktop Runtime`) — **не** запускайте распакованный `.exe` игры напрямую.
3. Укажите путь к распакованному `.exe` игры, после первого короткого запуска один раз нажмите **Warm Shaders** (`warm_shaders.bat`) и используйте основной профиль **Main**:
   - **Чистый натив (по умолчанию / `presets\1_Main_Native_Zero_Latency.bat`):** минимальная задержка ввода (`VICTORY_FIDELITYFX_FRAMEGEN=0`, `VICTORY_SUBMIT_FRAMES=2`, `VICTORY_THIN_THREADS=5`, 16 ГБ SAM + разреженные NVMe-секции).
   - **Плавный 2x FrameGen (галка Frame Generation / `presets\2_Main_FrameGen_2x_Smooth.bat`):** FSR 3.1.6 HUDLess Frame Generation со сглаживанием тайминга EMA (`VICTORY_FIDELITYFX_FRAMEGEN=1`, `VICTORY_FRAMEGEN_EMA=1`, `VICTORY_SUBMIT_FRAMES=1`).
   - **Safe Mode для 8 ГБ VRAM (`presets\4_Safe_Mode_8GB_12GB_VRAM.bat`):** экономный профиль резидентности под карты на 8 ГБ.
4. Опциональная телеметрия кадра: задайте `VICTORY_PHASE2_PROFILE=1` и `VICTORY_FRAME_CSV=logs\frames.csv` для записи 120-колоночного по-кадрового CSV и сводок `PHASE2_FLAGS`.
5. Управление в игре: **`F2`** или **`~`** — захват мыши для обзора (`Esc` освобождает курсор), **`F3`** — двойной оверлей `NATIVE / FG`.

### 4. Обязательные проверки перед коммитом / PR

```powershell
# Политика ассетов + синхронизация флагов в документации (ДОЛЖНЫ быть зелёными)
cargo test --offline --locked -p xtask
cargo xtask policy

# Точечные юнит-тесты
cargo test --offline --locked -p victory-formats --lib xma::
cargo test --offline --locked -p victory-hle --lib -- xmem:: gameinput::
cargo test --offline --locked -p victory-gpu --lib -- the_wide_hash_is_the_plain_one record_hash_tests
```

## Процесс разработки и правила

- **Один коммит = одно атомарное изменение.** Не смешивайте рефакторинг, оптимизации и сторонние правки в одном коммите.
- **Честные A/B-замеры:** всегда меряйте **Нативный FPS (FG выкл.)** отдельно от **Отображаемого FPS (FSR FG 2x)** на прогретом кэше шейдеров и фиксируйте вердикты в `docs/reports/checkpoint-NN.md`.
- **Чистый open-source:** запрещено коммитить файлы игры, заголовки SDK, личные пути и торговые марки — проверяется [`docs/asset-policy.md`](docs/asset-policy.md) и `cargo xtask policy`.
- **Раздельные README для `main` и `dev`:** никогда не копируйте README из `dev` в `main` и обратно; каждый пуш в `main` обязан синхронно обновлять игрокские EN/RU README, `WAVE.json`, `SHA256SUMS.txt` и `docs/{en,ru}/`. Полные правила: [`docs/README-RULES.md`](docs/README-RULES.md).
- **Инженерный мануал агентов:** [`AGENTS.md`](AGENTS.md).

## Ключевая документация

- [`docs/architecture.md`](docs/architecture.md) — архитектура рантайма и GPU-конвейера
- [`docs/asset-policy.md`](docs/asset-policy.md) — правила чистоты репозитория
- [`docs/README-RULES.md`](docs/README-RULES.md) — правила ведения README в `main` и `dev`
- [`docs/GUI-LAUNCHER-SPEC.md`](docs/GUI-LAUNCHER-SPEC.md) — спецификация WPF-лаунчера
- [`docs/reports/checkpoint-02.md`](docs/reports/checkpoint-02.md) — актуальные замеры и A/B-вердикты Wave 13

## Лицензия и благодарности

Производный проект от [VIctory](https://github.com/Marvisak/VIctory) (Marvisak) под лицензией **GPL-3.0-or-later** ([LICENSE](LICENSE)). Готовые релизные сборки публикуются в ветке [`main`](https://github.com/crossducking/RAZDA4A-XEN/tree/main).
