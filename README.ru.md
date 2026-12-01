# RAZDA4A ENGINE — ветка исходного кода (`dev`) · ранее RAZDA4A XEN

**RAZDA4A ENGINE — продолжение проекта RAZDA4A XEN под новым названием.** Ветка `dev` содержит 100% открытых исходников **Wave 14 (Stage 3.8, `4af821b`)** — Rust-рантайм, `.NET 8 WPF` лаунчер, тесты, CI и безопасные скрипты запуска, соответствующие готовому стабильному релизу на ветке [`main`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/main).

[English version (README.md)](README.md)

## Ветки репозитория

- **[`main`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/main) — Стабильный готовый релиз (Wave 14 · Stage 3.8 + доработанные безопасные параметры):** готовый бинарник (`RAZDA4A_XEN.exe`), `.NET 8 WPF` лаунчер, Agility SDK, FidelityFX DLL и пресеты.
- **[`dev`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/dev) — Соответствующий открытый код (текущая ветка):** полные исходники Wave 14 (Stage 3.8) Rust-рантайма и WPF-лаунчера, безопасные параметры по умолчанию (`VICTORY_FILE_PHYSICAL=0`, `VICTORY_STAGING_BAR=0`; в Safe Mode включается `VICTORY_FILE_PHYSICAL=1`), юнит-тесты и проверки `xtask`.
- **[`v2-clean`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/v2-clean) — Описание v2 и дорожная карта:** новый рантайм под бюджетные и средние ПК; вся активная разработка v2 сейчас ведётся локально.

---

## Почему `dev` и `main` синхронизированы на Wave 14 (Stage 3.8)

Обе ветки теперь соответствуют стабильной базе **Wave 14 (Stage 3.8, `4af821b`)**:
- **Полное соответствие исходников и бинарника:** если не хотите доверять неподписанным `.exe` из `main`, можно проверить код и собрать точно такой же рантайм и лаунчер Wave 14 напрямую из этой ветки.
- **Без регрессий деформации мешей:** эта база предшествует экспериментальным правкам дескрипторов Wave 15/16, вызывавшим стягивание геометрии лиц.
- **Безопасные дефолты запуска:** и `RAZDA4A XEN.bat`, и `tools/launcher/Services/EnvCatalog.cs` выставляют `VICTORY_FILE_PHYSICAL=0` и `VICTORY_STAGING_BAR=0` в профиле Main ради стабильности на Windows 10 WDDM 2.7 и системах без ReBAR, а Safe Mode включает `VICTORY_FILE_PHYSICAL=1` и сниженные лимиты VRAM.

---

## Структура репозитория

| Путь | Назначение |
|---|---|
| `apps/victory/` | Главный исполняемый модуль (`victory.exe`, в `main` публикуется как `RAZDA4A_XEN.exe`) |
| `crates/victory-gpu/` | Слой трансляции D3D12, рабочие потоки командных списков (`thin`), `ro_tex_epoch` / `FreshTable`, `SharedShadowPool`, FSR 3.1.6 FG и FSR 4.1.2 ML, HUD |
| `crates/victory-hle/` | Модули HLE (`xmem`, `gameinput`, пропуск заставок `bink`, `dsp`, виртуализация потоков и аффинности) |
| `crates/victory-formats/` | Раскладки текстур и буферов |
| `crates/victory-shader/` | Декодер и трансляция шейдеров |
| `tools/launcher/` | `.NET 8 WPF` GUI-лаунчер (`Razda4aLauncher.csproj` → `RAZDA4A XEN Launcher.exe`, ноль внешних NuGet-зависимостей) |
| `xtask/` | Инструменты сборки и CI: `agility` (D3D12 Agility SDK), `policy` (проверка ассетов и политики), `switches` (сверка флагов и документации) |
| `presets/`, `RAZDA4A XEN.bat`, `launcher_ui.ps1` | Резервный пакетный/PowerShell-лаунчер и пресеты |
| `docs/` | Архитектура, политика ассетов, спецификация лаунчера и инженерные заметки |

---

## Сборка из исходников (Wave 14 · Stage 3.8)

### Требования
- **Windows 10 или 11 (64-bit)**
- **Rust MSVC toolchain** (`1.98.1`, см. `rust-toolchain.toml` — не использовать `-gnu`)
- **`.NET 8 SDK`** (нужен только для сборки `RAZDA4A XEN Launcher.exe`)

### 1. Сборка D3D12-рантайма (`victory.exe` → `RAZDA4A_XEN.exe`)

```powershell
# Скачать Windows 10 D3D12 Agility SDK (один раз после клонирования)
cargo xtask agility

# Переносимая релизная сборка x86-64-v3 (AMD Zen 2–5 и Intel Haswell–Arrow Lake)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --release --locked -p victory --bin victory
```

Готовый файл: `target\release\victory.exe` (в `main` распространяется как `RAZDA4A_XEN.exe`).

### 2. Сборка `.NET 8 WPF` GUI-лаунчера (`RAZDA4A XEN Launcher.exe`)

```powershell
dotnet publish tools\launcher\Razda4aLauncher.csproj `
  -c Release -r win-x64 --self-contained false `
  -p:PublishSingleFile=true
```

### 3. Обязательные проверки

```powershell
# Политика ассетов и сверка документации флагов
cargo test --offline --locked -p xtask
cargo xtask policy

# Выборочные юнит-тесты
cargo test --offline --locked -p victory-formats --lib texture::
cargo test --offline --locked -p victory-hle --lib -- xmem:: gameinput::
```

---

## Над чем мы работаем сейчас (`v2-clean`)

**Вся активная разработка v2 сейчас ведётся локально.** Мы заново строим рантайм под бюджетные и средние ПК — ради более ровной подачи кадров, меньшего давления на 16 ГБ RAM и предсказуемой работы. Текущий статус и дорожная карта опубликованы в ветке [`v2-clean`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/v2-clean).

## Лицензия

Распространяется по лицензии **[GPL-3.0-or-later](LICENSE)**. Целевой исполняемый файл и контент пользователь предоставляет самостоятельно; репозиторий не содержит игровых данных и проприетарных ассетов.
