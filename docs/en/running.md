# Engine R P01 · 2026-12-07

Extract the [P01 release](https://github.com/crossducking/RAZDA4A-ENGINE/releases/tag/engine-r-p01.1) into a new folder or use [Start-P01.cmd](../../Start-P01.cmd). Choose the title EXE, select Engine R P01, complete Warm Shaders and then click Launch. See the [P01.1 preparation notes](../../README.md#p011-shader-preparation-fix). Keep saves separate.

---

## Wave 14 · legacy instructions

# Running

1. Extract the full archive to a fast SSD directory (keep `D3D12\`, `fidelityfx\`, and `presets\` alongside the executables).
2. Run `RAZDA4A XEN Launcher.exe` or `RAZDA4A XEN.bat` and pick your target executable (or set `GAME_DIR` and `GAME_EXE` in `config.bat`).
3. Optional: run `warm_shaders.bat` to pre-warm cached pipelines before starting.

## Profiles and presets

- `presets\1_Main_Native_Zero_Latency.bat` — Stage 3.8 Main profile, pure native (`FG=0`, `VICTORY_FILE_PHYSICAL=0`, `VICTORY_STAGING_BAR=0`).
- `presets\2_Main_FrameGen_2x_Smooth.bat` — Stage 3.8 Main profile with FSR 3.1.6 HUDLess Frame Generation 2x (`SUBMIT_FRAMES=1`, EMA pacing).
- `presets\4_Safe_Mode_8GB_12GB_VRAM.bat` — Safe Mode for 8–12 GB VRAM / tight 16 GB RAM (`VICTORY_FILE_PHYSICAL=1`, `VICTORY_STAGING_BAR=0`, tighter texture/VRAM budgets).

On 16 GB RAM systems, a 32–48 GB SSD pagefile is recommended (`pagefile_16gb_ram.ps1`).
