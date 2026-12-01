# RAZDA4A ENGINE — Developer & Source Branch (`dev`) · formerly RAZDA4A XEN

**RAZDA4A ENGINE is the continuation of RAZDA4A XEN under a new name.** This `dev` branch holds 100% of the open-source **Wave 14 (Stage 3.8, `4af821b`)** Rust runtime, `.NET 8 WPF` launcher source code, tests, CI, and safe default launch scripts matching the prebuilt release on [`main`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/main).

[Русская версия (README.ru.md)](README.ru.md)

## Repository branches

- **[`main`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/main) — Stable ready-to-run release (Wave 14 · Stage 3.8 + safe tuned defaults):** prebuilt runtime (`RAZDA4A_XEN.exe`), `.NET 8 WPF` launcher, Agility SDK, FidelityFX DLLs, and presets.
- **[`dev`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/dev) — Matching open-source code (this branch):** full Wave 14 (Stage 3.8) Rust runtime + WPF launcher sources, safe default launch scripts (`VICTORY_FILE_PHYSICAL=0`, `VICTORY_STAGING_BAR=0`; Safe Mode enables `VICTORY_FILE_PHYSICAL=1`), unit tests, and `xtask` policy guards.
- **[`v2-clean`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/v2-clean) — v2 overview and roadmap:** the next runtime for budget and mid-range PCs; all active v2 development is currently local.

---

## Why `dev` and `main` are aligned on Wave 14 (Stage 3.8)

Both `main` and `dev` now match the **Wave 14 (Stage 3.8, `4af821b`)** codebase:
- **Exact source-to-binary parity:** anyone who does not trust unsigned prebuilt binaries on `main` can inspect and compile the exact matching Wave 14 runtime and launcher directly from this branch.
- **No post-Wave 14 mesh deformation regressions:** predates the experimental descriptor changes that introduced character mesh/face stretching in later Wave 15/16 builds.
- **Safe default profiles:** both `RAZDA4A XEN.bat` and `tools/launcher/Services/EnvCatalog.cs` default to `VICTORY_FILE_PHYSICAL=0` and `VICTORY_STAGING_BAR=0` in the Main profile for broader Windows 10 WDDM 2.7 and non-ReBAR stability, while Safe Mode enables `VICTORY_FILE_PHYSICAL=1` and tighter VRAM budgets.

---

## Repository layout

| Path | Role |
|---|---|
| `apps/victory/` | Main runtime executable (`victory.exe`, shipped on `main` as `RAZDA4A_XEN.exe`) |
| `crates/victory-gpu/` | D3D12 translation layer, command-list workers (`thin`), `ro_tex_epoch` / `FreshTable`, `SharedShadowPool`, FSR 3.1.6 FG & FSR 4.1.2 ML, HUD/banner |
| `crates/victory-hle/` | Runtime HLE (`xmem`, `gameinput`, `bink` skip-intro hook, `dsp`, threading & affinity virtualization) |
| `crates/victory-formats/` | Texture & buffer format layouts |
| `crates/victory-shader/` | Shader decoder & lowering pipeline |
| `tools/launcher/` | `.NET 8 WPF` GUI launcher (`Razda4aLauncher.csproj` → `RAZDA4A XEN Launcher.exe`, zero external NuGet dependencies) |
| `xtask/` | Build & CI guards: `agility` (D3D12 Agility SDK), `policy` (asset/trademark guard), `switches` (doc/code switch sync) |
| `presets/`, `RAZDA4A XEN.bat`, `launcher_ui.ps1` | Zero-prerequisite fallback batch/PowerShell launcher & profiles |
| `docs/` | Architecture notes, asset policy, launcher spec, and engineering documentation |

---

## Building from source (Wave 14 · Stage 3.8)

### Prerequisites
- **Windows 10 or 11 (64-bit)**
- **Rust MSVC toolchain** (`1.98.1`, see `rust-toolchain.toml` — never use `-gnu`)
- **`.NET 8 SDK`** (only required if building `RAZDA4A XEN Launcher.exe`)

### 1. Build the D3D12 runtime (`victory.exe` → `RAZDA4A_XEN.exe`)

```powershell
# Fetch Windows 10 D3D12 Agility SDK (once per fresh checkout)
cargo xtask agility

# Portable x86-64-v3 release build (AMD Zen 2–5 & Intel Haswell–Arrow Lake)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --release --locked -p victory --bin victory
```

Output binary: `target\release\victory.exe` (shipped on `main` as `RAZDA4A_XEN.exe`).

### 2. Build the `.NET 8 WPF` GUI launcher (`RAZDA4A XEN Launcher.exe`)

```powershell
dotnet publish tools\launcher\Razda4aLauncher.csproj `
  -c Release -r win-x64 --self-contained false `
  -p:PublishSingleFile=true
```

### 3. Verification checks

```powershell
# Asset policy + switch documentation sync
cargo test --offline --locked -p xtask
cargo xtask policy

# Targeted unit tests
cargo test --offline --locked -p victory-formats --lib texture::
cargo test --offline --locked -p victory-hle --lib -- xmem:: gameinput::
```

---

## What we are building next (`v2-clean`)

**All active v2 development is currently local.** We are rebuilding the runtime from scratch for budget and mid-range PCs, aiming for steadier frame times, lower memory pressure on 16 GB RAM, and predictable behaviour. See [`v2-clean`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/v2-clean) for the current status and roadmap.

## License

Distributed under **[GPL-3.0-or-later](LICENSE)**. Supply your own target executable and content; this repository contains no game data or proprietary assets.
