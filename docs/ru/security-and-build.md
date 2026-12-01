# Безопасность, контрольные суммы и сборка из исходников

## Проверка бинарников

Не доверяйте неподписанным бинарникам на слово — сверяйте каждый `.exe` и `.dll` по [`SHA256SUMS.txt`](../../SHA256SUMS.txt):

```powershell
Get-FileHash .\RAZDA4A_XEN.exe -Algorithm SHA256
```

Метаданные релиза (`source_commit`: `4af821b`, Wave 14 Stage 3.8) зафиксированы в [`WAVE.json`](../../WAVE.json).

## Сборка из исходников

Исходный код опубликован в ветке [`dev`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/dev) (а независимая clean-room переписка — в [`v2-clean`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/v2-clean)):

```bash
git clone --branch dev https://github.com/crossducking/RAZDA4A-ENGINE.git
cd RAZDA4A-ENGINE
```

На Windows с MSVC Rust toolchain:
1. Выполните `cargo xtask agility` для подготовки `D3D12Core.dll`.
2. Установите `RUSTFLAGS=-C target-cpu=x86-64-v3` и соберите `cargo build --release --locked -p victory --bin victory`.
3. При необходимости опубликуйте `.NET 8 WPF` лаунчер из `tools/launcher/Razda4aLauncher.csproj`.

Распространяется по лицензии [GPL-3.0-or-later](../../LICENSE).
