# RAZDA4A ENGINE · Engine R P01.1

**[Download P01.1 with the Windows x64 launcher](https://github.com/crossducking/RAZDA4A-ENGINE/releases/download/engine-r-p01.1/RAZDA4A-ENGINE-P01.1-win-x64.zip)** · [Release and checksums](https://github.com/crossducking/RAZDA4A-ENGINE/releases/tag/engine-r-p01.1) · [Source ZIP](https://github.com/crossducking/RAZDA4A-ENGINE/archive/refs/heads/main.zip)

Engine R runs a supported console title on Windows x64. Victory loads the PE image, handles memory and system calls, and translates graphics commands to Direct3D 12. Supply your own complete unpacked game. No game content is distributed.

**P01 is the recommended starting point for development.** `main` contains the [runtime source](victory/), [WPF launcher](victory/tools/launcher/), build script and research. Use the `engine-r-p01` tag to reproduce this snapshot. Legacy Wave 14 executables have been removed from the current tree because the old runtime embedded a private build path. Use P01 through the launcher below. Older BAT files are historical. [dev](https://github.com/crossducking/RAZDA4A-ENGINE/tree/dev) and [v2-clean](https://github.com/crossducking/RAZDA4A-ENGINE/tree/v2-clean) have separate histories.

## Quick start

1. Extract the **complete P01.1 ZIP** to a fresh, writable SSD folder. From a source checkout, [Start-P01.cmd](Start-P01.cmd) downloads the pinned release, verifies SHA-256 and installs it in `dist\P01.1`. Later launches work offline.
2. Open `RAZDA4A XEN Launcher.exe` **inside P01.1**. Use **Browse** to select your unpacked title EXE in a separate folder with `MicrosoftGame.config` and all game data. Keep `D3D12` and `fidelityfx` next to the runtime.
3. Select **Engine R P01**, open **Warm Shaders** and wait for both stages to finish. Keep **Recorded pipelines only** unchecked for the full scan. Then press **Launch**. F2 or ~ toggles mouse look and F3 toggles frame statistics. The launcher may select Safe Mode for low VRAM. The results below apply to P01.

Use 64-bit Windows 10/11, an AVX2 CPU, AMD RDNA2+ with D3D12 Mesh Shaders, SSD storage and the [.NET 8 Desktop Runtime x64](https://dotnet.microsoft.com/download/dotnet/8.0). Tested on a Ryzen 5 5600, 16 GiB RAM, RX 9060 XT 16 GiB and Windows 10 build 19045. Leave free space for physical memory backing, caches and logs. These results have not been validated on 8 GiB GPUs.

Back up `data` before updating. Each copy keeps its own `cache`, `physical` and `logs`. The optional pagefile helper changes Windows settings and is unnecessary for startup. Verify against [P01 SHA-256](P01-SHA256SUMS.txt). [Dependency checksums](SHA256SUMS.txt) cover the shared runtime DLLs.

## P01.1 shader preparation fix

P01.1 updates the launcher only. The runtime EXE and four native DLLs are byte-identical to P01. The Windows x64 launcher was cross-built with .NET 8. A quick isolated Windows check passed the launcher smoke check, scanned 335 files with no I/O gaps and warmed three recorded pipelines. No gameplay route or full performance run was made.

The old button ran only `warm --used --jobs 6` with a separate environment. It omitted `VICTORY_PORT_CBV=1`, which contributes to the P01 shader-cache key. The new button uses the selected launch profile for both stages.

1. `shaders --jobs <logical processors> <game folder>` scans the title files and caches shader translations using all CPU threads available to the launcher. Existing compatible entries are reused.
2. `warm --jobs <workers>` prepares every recorded pipeline, with previously drawn pipelines first. It resumes recorded work and retains the existing driver/translator fingerprint and crash exclusions. Pipeline concurrency uses up to every available logical processor, reduced when free physical memory or commit is limited. The scheduling estimate reserves 1 GiB and budgets 512 MiB per process. This estimate has not been measured. The runtime's child-worker priority is unchanged.

With no recorded pipeline history, complete the shader scan, play once and exit normally. Then select **Recorded pipelines only** to warm newly recorded states without repeating the file scan. Warnings identify missing history, incomplete scans and reported failures. The game cannot be launched from this launcher during preparation. Cancel and closing the launcher wait for the warm-up process to exit.

Keep the same profile and cache folder between preparation and play. Updating to a fresh folder starts with a fresh cache. If desired, copy your previous P01 `cache` into the new installation while both are closed. Back up saves separately. Cache files contain game-derived data and must remain private.

Offline preparation cannot discover all future runtime pipeline states. Compressed or unreadable shader data, files larger than the scanner's 2 GiB limit, unsupported translations, new states, driver-cache eviction and driver changes can leave compilation during play. The compilation banner alone does not establish a cache miss. This update makes no FPS or zero-stutter claim. See [SH-01](research/experiments.md#sh-01--launcher-shader-preparation).

## Why P01

The player reported that stalls on almost every step had subsided. The active walk produced **2,447 frames in 155 s, 15.79 native FPS and 28 frames over 150 ms**. The two longest intervals were 2.24 and 1.23 seconds. Sustained 30 native FPS remains a goal.

| Manual walk and window, s | Native FPS | FG | p50 / p99, ms | >150 ms, count / total s | Textures, MiB |
|---|---:|---|---:|---:|---:|
| R01 without prefetch, 10–110 | 12.02 | off | 59.9 / 526.2 | 91 / 31.61 | 4,436 |
| N01 also without XMem file backing, 10–110 | 8.96 | off | 62.3 / 879.0 | 162 / 56.59 | 2,450 |
| P01, 10–110 | 18.84 | off | 50.9 / 142.6 | 15 / 5.38 | 1,383 |
| P01, 60–215 | 15.79 | off | 57.5 / 171.8 | 28 / 10.98 | 4,386 |

P01 loaded much less texture data at first. Over the shared 60–110 s window, P01 reached 15.78 FPS and R01 15.38. Available RAM, route and tracing also differed. This comparison cannot isolate the gain from prefetch. Texture detail arrival and scene completeness still need verification. [Method and limitations](benchmarks/hw06-game.md) · [Frame data](benchmarks/hw06-game.csv) · [Queue data](benchmarks/hw06-queue.csv).

The [P01 profile](victory/tools/launcher/Services/P01.cs) pins the 104 measured switches, maps paths locally and sets log filtering. Series S, `VICTORY_DIRECT_PREFETCH=1`, `VICTORY_DIRECT_BURST=0`, `VICTORY_FILE_PHYSICAL=1`, `VICTORY_THIN_THREADS=5`, `VICTORY_FIDELITYFX_FRAMEGEN=0`. Custom overrides are disabled. Outside the launcher, direct prefetch is opt-in.

The [direct copy plan](victory/crates/victory-gpu/src/host/send.rs) already identifies the requested ranges. [cold.rs](victory/crates/victory-gpu/src/host/send/cold.rs) samples the first page of up to 256 complete 64 KiB blocks. With at least 16 missing pages covering at least a quarter of the sample, it coalesces adjacent selected blocks and calls `PrefetchVirtualMemory`. Copy ordering, freshness checks and completion waits stay in place. No deferred texture queue is introduced. The XMem file backs emulated physical memory. The game still reads its own assets separately.

## Build both executables

Install Git, Visual Studio Build Tools with x64 C++ and Windows SDK, rustup with MSVC and the .NET 8 SDK. [rust-toolchain.toml](victory/rust-toolchain.toml) pins Rust 1.98.1. Close the game and open x64 Developer PowerShell. The first build needs access to Cargo and NuGet dependencies.

```powershell
git clone --branch engine-r-p01.1 https://github.com/crossducking/RAZDA4A-ENGINE.git
cd RAZDA4A-ENGINE
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build-P01.ps1
& '.\dist\P01.1\RAZDA4A XEN Launcher.exe'
```

[Build-P01.ps1](Build-P01.ps1) checks four DLLs, places `D3D12Core.dll` in `target\diag\D3D12` **before compilation**, runs the two build commands below from `victory` and copies `target\diag\victory.exe` as `RAZDA4A_XEN.exe`. It verifies SDK 620 with `config` and runs `--check-p01` without the game. It honors `CARGO_TARGET_DIR`. For another build choose a fresh `-OutputDir`. Use `-Offline` only after restoring dependencies.

```powershell
cd victory
cargo build --locked --profile diag -p victory --features diagnostics
dotnet publish tools\launcher\Razda4aLauncher.csproj -c Release -r win-x64 --self-contained false
cargo test --offline --locked -p xtask
cargo xtask policy
cd ..
python -B -m unittest discover -s tools
python -B -m unittest discover -s tools/hw04
```

The two compiler commands alone do not package dependencies. The public executables were rebuilt with compiler path remapping. In-game measurements used the lab executable from `f471b9d`. Runtime sources match, binary hashes differ. Diagnostics write `logs\pacing.csv`, `logs\route-gate.csv` and `logs\last_run.log`. Monitor free space and publish only anonymized aggregates.

## Findings and next steps

| Experiment | Measured result and decision |
|---|---|
| [HW-01 · CPU, GPU and buses](benchmarks/hw01.md) | Detiling 16 MiB of BC7 from UPLOAD on GPU took about 2.00 ms vs 2.62 on CPU. No benefit at 64 KiB. Test large jobs under rendering load. |
| [HW-02 · memory](benchmarks/hw02.md) | A 64 MiB VRAM copy through CPU completion reached 87–88 GB/s on COPY and about 125 on DIRECT. Timings depend on the queue. Keep queue selection unchanged. |
| [HW-03 · waits](benchmarks/hw03.md) | The submitter waited 1.29 ms for GPU data in a 146.77 ms slow frame. Fence waits explain little of this stall. |
| [HW-04 · replay without a game](benchmarks/hw04.md) | Copy preparation and refresh took 44.79 vs 15.01 ms/frame. First access to pages can delay either stage. |
| [HW-05 · split refresh](benchmarks/hw05.md) | Few redundant copies remained after freshness checks. S01 still stalled. |
| [HW-06 · prefetch](benchmarks/hw06.md) | First access to 16 MiB saved 5.88 of 13.41 ms. Data warmed through an adjacent mapping cost 0.79 ms extra. Use selective prefetch and the existing pool. |
| [HW-07 · early submit](benchmarks/hw07.md) | A1 → B1 gave 15.87 → 15.10 FPS, B2 → A2 gave 14.65 → 12.18. The effect reversed. The [patch](experiments/hw07-early-submit.patch) remains separate. |

P01 reported median GPU 3D activity of 50.8%. Across 2,412 matched frames, one queue was empty for an estimated 29.12 ms/frame, including 17.22 ms of submitter work. This fence-based estimate covers one queue. Investigate what work is ready before `refresh`. To replay HW-07 on a separate branch run `git apply experiments/hw07-early-submit.patch` at the root, then rebuild. Set `VICTORY_EARLY_SUBMIT` in an exported BAT. The launcher clears inherited switches.

**Start with the [A/A → A/P → P/A plan](STATUS.md)**. [Architecture](architecture/overview.md) · [Hypotheses](research/hypotheses.md) · [Experiment log](research/experiments.md) · [Protocol](benchmarks/README.md) · [Analysis and benchmarks](tools/) · [Build and checks](docs/en/security-and-build.md). Historical IDs identify local revisions. Raw traces, private lab automation, saves and game data are excluded.

[English documentation and privacy audit](docs/en/documentation-audit.md).

Built on Victory and contributions to RAZDA4A XEN. [GPL-3.0-or-later](LICENSE). Third-party DLLs have separate license terms. [Asset policy](victory/docs/asset-policy.md).
