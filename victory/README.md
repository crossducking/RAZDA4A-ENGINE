> **Engine R P01** · [Build both executables and run P01](../README.md). The Wave instructions below describe the earlier upstream layout.

<p align="center">
  <b>English</b> · <a href="README.ru.md">Русский</a>
</p>

# RAZDA4A XEN — Active Release Source Branch (`release/stage38-main`, Wave 15)

> **Just want to play?** Ready-to-run binaries, the `.NET 8 WPF` GUI launcher, DLLs, and presets live on **[`main`](https://github.com/crossducking/RAZDA4A-XEN/tree/main)** ([Download `main.zip`](https://github.com/crossducking/RAZDA4A-XEN/archive/refs/heads/main.zip)).
> This **`release/stage38-main`** branch holds 100% of the open-source Rust runtime, WPF launcher source code, presets, telemetry, and tests backing the active **Wave 15** release on `main`.

## Repository Layout

| Path | Role |
|---|---|
| `apps/victory/` | Main runtime executable (`RAZDA4A_XEN.exe` / `victory.exe`) |
| `crates/victory-gpu/` | D3D12 translation layer, command-list workers (`thin`), `TemplateTable` / 128-bit `FreshTable` descriptor caching, `Deferred` upload pools, ARX `CARD_COMPARE`, FSR 3.1.6 FG & FSR 4.1.2 ML, HUD/banner & 120-column telemetry |
| `crates/victory-hle/` | Console HLE (`xmem` batched scatter mapping, `audio` XMA decoder, `gameinput`, `bink` skip-intro hook, virtualized thread affinity) |
| `crates/victory-formats/` | Console texture & buffer format layouts + `O(1)` 10-bit Huffman XMA VLC |
| `tools/launcher/` | `.NET 8 WPF` GUI launcher (`RAZDA4A XEN Launcher.exe`, zero external NuGet dependencies) |
| `xtask/` | Build & CI guards: `agility` (D3D12 Agility SDK), `policy` (asset/trademark guard), `switches` (doc/code switch sync) |
| `presets/`, `RAZDA4A XEN.bat`, `launcher_ui.ps1` | Clean Main presets (`1_Main_Native_Zero_Latency.bat`, `2_Main_FrameGen_2x_Smooth.bat`, `4_Safe_Mode_8GB_12GB_VRAM.bat`) & fallback PowerShell launcher |
| `docs/` | Architecture, asset policy, README governance (`docs/README-RULES.md`), and benchmark checkpoints (`docs/reports/`) |

## Building & Launching the Active Working Version (Wave 15)

### Prerequisites
- **Windows 10/11 x64**
- **Rust MSVC toolchain** (see `rust-toolchain.toml` — never use `-gnu`)
- **`.NET 8 SDK`** (only required if rebuilding `RAZDA4A XEN Launcher.exe`)

### 1. Build the D3D12 Runtime (`victory.exe` -> `RAZDA4A_XEN.exe`)

```powershell
# Fetch Windows 10 D3D12 Agility SDK (once per fresh checkout)
cargo xtask agility

# Portable x86-64-v3 release build (AMD Zen 2-5 & Intel Haswell-Arrow Lake)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --release --locked --bin victory
```

Output binary: `target\release\victory.exe`. Copy it into your release folder as `RAZDA4A_XEN.exe` alongside `D3D12\`, `fidelityfx\`, and `presets\`.

### 2. Build the `.NET 8 WPF` GUI Launcher (`RAZDA4A XEN Launcher.exe`)

```powershell
dotnet publish tools\launcher\Razda4aXen.Launcher.csproj `
  -c Release -r win-x64 --self-contained false `
  -p:PublishSingleFile=true
```

### 3. How to Launch (Active Main Profile)

1. Place `RAZDA4A_XEN.exe` (or `target\release\victory.exe` renamed to `RAZDA4A_XEN.exe`) in the bundle root next to `D3D12\`, `fidelityfx\`, `presets\`, `RAZDA4A XEN Launcher.exe`, and `RAZDA4A XEN.bat`.
2. Start **`RAZDA4A XEN Launcher.exe`** (or **`RAZDA4A XEN.bat`** if `.NET 8` is not installed) — never launch the unpacked title executable directly.
3. Select your unpacked title `.exe`, click **Warm Shaders** (or run `warm_shaders.bat`) once after your first brief boot, keep the default **Main** profile selected:
   - **Pure Native (default / `presets\1_Main_Native_Zero_Latency.bat`):** lowest input latency (`VICTORY_FIDELITYFX_FRAMEGEN=0`, `VICTORY_SUBMIT_FRAMES=2`, `VICTORY_THIN_THREADS=5`, 16 GB SAM + sparse NVMe backing).
   - **Smooth 2x FrameGen (check Frame Generation / `presets\2_Main_FrameGen_2x_Smooth.bat`):** FSR 3.1.6 HUDLess Frame Generation with host EMA frame pacing (`VICTORY_FIDELITYFX_FRAMEGEN=1`, `VICTORY_FRAMEGEN_EMA=1`, `VICTORY_SUBMIT_FRAMES=1`).
   - **8 GB VRAM Safe Mode (`presets\4_Safe_Mode_8GB_12GB_VRAM.bat`):** bounded residency profile for 8 GB cards.
4. Optional telemetry for profiling: set `VICTORY_PHASE2_PROFILE=1` and `VICTORY_FRAME_CSV=logs\frames.csv` to record the 120-column per-frame CSV + 5s `PHASE2_FLAGS` summaries.
5. In-game controls: **`F2`** or **`~`** toggles mouse-look (`Esc` unlocks cursor), **`F3`** toggles the dual `NATIVE / FG` HUD.

### 4. Mandatory Verification Checks

```powershell
# Asset policy + switch documentation sync (MUST pass before every commit/PR)
cargo test --offline --locked -p xtask
cargo xtask policy

# Targeted unit tests
cargo test --offline --locked -p victory-formats --lib xma::
cargo test --offline --locked -p victory-hle --lib -- xmem:: gameinput::
cargo test --offline --locked -p victory-gpu --lib -- the_wide_hash_is_the_plain_one record_hash_tests
```

## Development Workflow & Rules

- **One commit = one atomic change.** Never mix refactoring, optimization, and unrelated fixes in one commit.
- **Honest A/B benchmarking:** Always measure **Native FPS (FG OFF)** separately from **Displayed FPS (FSR FG 2x)** on identical warm-cache runs and record verdicts in `docs/reports/checkpoint-NN.md`.
- **Zero proprietary content:** Never commit game files, SDK headers, personal paths, or trademarked game/studio names — enforced by [`docs/asset-policy.md`](docs/asset-policy.md) and `cargo xtask policy`.
- **Separate `main` vs `dev` READMEs:** Never copy `dev` README onto `main` or vice-versa; every push to `main` must update the user-facing EN/RU READMEs, `WAVE.json`, `SHA256SUMS.txt`, and `docs/{en,ru}/`. Full rules: [`docs/README-RULES.md`](docs/README-RULES.md).
- **Agent engineering manual:** [`AGENTS.md`](AGENTS.md).

## Key Engineering Docs

- [`docs/architecture.md`](docs/architecture.md) — runtime & GPU pipeline architecture
- [`docs/asset-policy.md`](docs/asset-policy.md) — strict clean-room repository rules
- [`docs/README-RULES.md`](docs/README-RULES.md) — README governance for `main` and `dev`
- [`docs/GUI-LAUNCHER-SPEC.md`](docs/GUI-LAUNCHER-SPEC.md) — WPF launcher design & safety contract
- [`docs/reports/checkpoint-02.md`](docs/reports/checkpoint-02.md) — latest Wave 13 benchmarks & A/B verdicts

## License & Credits

Derived from [VIctory](https://github.com/Marvisak/VIctory) by Marvisak under **GPL-3.0-or-later** ([LICENSE](LICENSE)). Ready-to-run releases ship on [`main`](https://github.com/crossducking/RAZDA4A-XEN/tree/main).
