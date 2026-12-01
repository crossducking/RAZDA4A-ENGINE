# RAZDA4A ENGINE — formerly RAZDA4A XEN

**RAZDA4A ENGINE is the continuation of RAZDA4A XEN under a new name.** An open-source Win64 PE32+ and Direct3D 12 compatibility runtime with a graphical launcher, engineered for real-world performance on everyday hardware (6-core CPUs, 16 GB RAM, and AMD Radeon RDNA2+ GPUs). Supply your own target executable and content.

[Русская версия (README.ru.md)](README.ru.md)

## Repository branches

- **[`main`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/main) — Stable ready-to-run release (Wave 14 · Stage 3.8 + safe tuned defaults):** prebuilt runtime, `.NET 8 WPF` launcher, Agility SDK, FidelityFX DLLs, and presets.
- **[`dev`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/dev) — Full development source snapshot:** Rust runtime + launcher source code, tests, and build tooling.
- **[`v2-clean`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/v2-clean) — v2 overview and roadmap:** the next runtime for budget and mid-range PCs; active development is local.

---

## Why `main` is on Wave 14 (with upgraded launch defaults)

We intentionally rolled `main` back from experimental Wave 15/16 builds to **Wave 14 (Stage 3.8, `4af821b`)** and tuned its default launch parameters so users get the best combination of **visual stability** and **native FPS**:

- **No post-Wave 14 mesh deformation regressions:** later experimental descriptor changes introduced intermittent character mesh/face stretching. Wave 14 predates that regression completely.
- **Peak measured native FPS on 6-core / 16 GB RAM systems:** **17.8–19.9 native FPS** in open scenes (`p50` 52–56 ms, `p99` 78–92 ms) and **16.3–17.0 native FPS** in dense 10k-draw scenes on Ryzen 5 5600 + 16 GB DDR4 + RX 9060 XT (and **~31 native / 62–63 FG** on Ryzen 7 7800X3D).
- **Major memory & allocation wins:** `ro_tex_epoch` SRV invariance, `SharedShadowPool`, and `State::reset` buffer reuse reduce WDDM kernel allocations by **542×** and lower RAM working set by ~3.7 GB.
- **Upgraded safe script defaults (`RAZDA4A XEN.bat`):** `VICTORY_FILE_PHYSICAL=0` and `VICTORY_STAGING_BAR=0` are now off by default in the Main profile to eliminate crashes and stalls on Windows 10 WDDM 2.7 and non-ReBAR systems. Safe Mode (`presets\4_Safe_Mode_8GB_12GB_VRAM.bat`) enables `VICTORY_FILE_PHYSICAL=1` and tighter VRAM budgets for 8–12 GB GPUs.

---

## What we are building next (`v2-clean`)

**All active v2 development is currently local.** We are rebuilding the runtime for budget and mid-range PCs, aiming for steadier frame times, lower memory pressure, and more predictable behaviour.

As of 1 December 2026, the local prototype passes early startup, creates worker threads, and reaches the point where data loading needs to take over. Research for the next stages is documented, and individual experiments have shown promising results. Integration and hardware checks still have open issues; a complete rendered run and an overall FPS gain have not yet been demonstrated by this milestone.

We have learned that a 16 GB target must account for the whole system, and that isolated improvements need to prove useful in real runs. The current priority is to close startup gaps and open checks, then connect the next stages and reach first frames. Stability, budget-PC validation, and public testing follow.

The public [`v2-clean`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/v2-clean) branch contains only the overview, current progress, and roadmap. Use `main` for the ready-to-run Wave 14 package. No v2 release date or specific performance gain is promised.

---

## Requirements

Windows 10 or 11 (64-bit), an `x86-64-v3` CPU (AVX2), an AMD Radeon RDNA2 or newer GPU with DirectX 12 Ultimate mesh shader support (8–16 GB VRAM), 16 GB RAM, and an SSD. The graphical launcher requires the **.NET 8 Desktop Runtime**.

## Quick start

1. Download and extract the entire `main` package into one SSD folder (keep `D3D12\`, `fidelityfx\`, and `presets\` intact).
2. Run `RAZDA4A XEN Launcher.exe` (or `RAZDA4A XEN.bat`) and select your target executable (or edit `config.bat`).
3. Optional: run `warm_shaders.bat` before launching to pre-warm cached pipelines.
4. Always verify binaries against [`SHA256SUMS.txt`](SHA256SUMS.txt).

Detailed docs: [Running](docs/en/running.md) · [Performance](docs/en/performance.md) · [Changelog](docs/en/changelog.md) · [Troubleshooting](docs/en/faq-and-troubleshooting.md) · [Security & Build](docs/en/security-and-build.md).

Distributed under [GPL-3.0-or-later](LICENSE). Third-party runtime DLLs may carry separate license terms.

## FAQ and troubleshooting

**The launcher does not open.** Install the .NET 8 Desktop Runtime, or launch via `RAZDA4A XEN.bat` (PowerShell UI fallback). Keep all extracted files together in the same folder.

**The executable is not found.** Use Browse in the launcher to select your target executable, or set `GAME_DIR` and `GAME_EXE` in `config.bat`.

**Windows Defender flags the ZIP or `.exe`.** Unsigned open-source archives frequently trigger ML false positives. Verify hashes against [`SHA256SUMS.txt`](SHA256SUMS.txt) or build from [`dev`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/dev).

**I run out of memory or see a black screen on 8–12 GB VRAM / 16 GB RAM.** Use `presets\4_Safe_Mode_8GB_12GB_VRAM.bat` (enables `VICTORY_FILE_PHYSICAL=1` and tighter VRAM budgets). On 16 GB RAM systems, a 32–48 GB SSD pagefile is recommended for the Wave 14 runtime (`pagefile_16gb_ram.ps1`).

**Which GPUs are supported?** AMD Radeon RDNA2 or newer with DirectX 12 Ultimate mesh shader support. GPUs with less than 8 GB VRAM are not supported.

**Where can I report a bug?** Run `collect_logs.bat` (automatically redacts local usernames and paths) and attach the report to a [GitHub Issue](https://github.com/crossducking/RAZDA4A-ENGINE/issues).
