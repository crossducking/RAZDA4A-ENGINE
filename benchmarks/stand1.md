# Test rig 1 memory test without playing

According to local inventory on December 5, 2026 (`V/stands/stand-1.md` and `V/probes/stand1-adapter/stand1-features.json`) there is Windows 11, Ryzen 7 2700, 16 GiB RAM and RX 5700 XT with 8 GiB VRAM. The driver reported `MeshShaderTier=0` and `SamplerFeedbackTier=0`. Test rig is suitable for testing Windows behavior and separately the backup rendering path. It is impossible to compare FPS on it, omissions of graphics commands or VRAM limits with [control test rig 2](README.md) without taking into account the differences in paths and equipment.

## What's prepared

[PowerShell script](../tools/stand1-memory.ps1) selects existing tests by fully qualified names. It doesn't need game data or saves.

| Group | Number | What checks |
|---|---:|---|
| victory-gpu | 17 | Free memory and commit thresholds, return after pressure, VRAM budgets, block reuse, re-accounting exclusion, reconciliation of intersecting CPU and GPU records, buffer boundaries. Test data is used. |
| victory-gpu, CPU-01 | 4 | [Unchanged range and writing at its edges](../victory/crates/victory-gpu/src/host.rs#L13307), [new mapping of the same memory](../victory/crates/victory-gpu/src/watch.rs#L5032), [visibility of recording at a different address](../victory/crates/victory-gpu/src/watch.rs#L5048) and [resetting the purity flag only for the affected block in all mappings](../victory/crates/victory-gpu/src/watch.rs#L5353). |
| victory-hle | 3 | Displaying the same pages at multiple addresses, unmapping, merging pages, and writing across Win32 allocation boundaries. |
| victory-pe | 4 | Parsing native Windows EXE, addresses, overflow and damaged IAT. These tests require a PE file. |
| WARP, optional | 1 | Preservation of the shared memory range after the mapping is released. Requires D3D12 WARP software adapter with Feature Level 12_0. The RX 5700 XT hardware path is tested separately. |

## Operator order

Test rigs are not polled or selected automatically. For test rig 1, use a separate working copy with the same Victory sources as in `c654066`. First check [status](../STATUS.md) and [general blocking rules](../victory/AGENTS.md). Viewing the plan from root in PowerShell does not launch Cargo.

```powershell
.\tools\stand1-memory.ps1
```

To execute, you need Rust installed according to `victory/rust-toolchain.toml`, MSVC x64 with Windows SDK and a dependency cache. Check that this is test rig 1, the general `CARGO_TARGET_DIR` is set, the path `heavy.lock` matches the other launchers and the game is closed. The `-RunOnStand1` key does not check the computer name. For a non-standard process name, pass `-OtherBusyNames` without extension. Execute only one of the commands on test rig 1 itself. The second includes the entire first group and WARP.

```powershell
.\tools\stand1-memory.ps1 -RunOnStand1
.\tools\stand1-memory.ps1 -RunOnStand1 -IncludeWarp
```

The script creates a general lock only for startup, does not remove someone else's and checks for busy processes. During tests, `VICTORY_FILE_PHYSICAL=0` disables its own XMem background files. The previous value is restored. Cargo works with `--locked --offline`. Groups are launched sequentially, with one test thread in each test process. If there is an error, omission, or lack of confirmation for any name, execution stops. Missing dependencies or WARP should be reported separately from the logic error.

Success - 24 memory checks and 4 PE checks, when selecting WARP one more. Transfer the revision, groups, numbers and the first deviation to the journal. Leave raw logs outside of Git. Even complete success does not answer the question of RAM consumption in the game. The next meaningful experience for memory is mapping the selection, all its mappings and the last reader in one process, see [MEM-01 and MEM-03](../research/hypotheses.md).

## What was tested locally on December 6

- All 29 tests were found in the source code. On Mac I passed `cargo check --offline --locked --target x86_64-pc-windows-msvc --tests -p victory-gpu -p victory-hle -p victory-pe --features blake3/pure` from the Victory catalog. There is no MSVC `ml64.exe` assembler locally, so the portable BLAKE3 was used for testing. Manifests and standard assembly settings have not changed.
- On Mac, 325 tests (15 + 51 + 32 + 227) were passed in the core, formats, pe and shader libraries, 7 were routinely skipped. All 4 errors are due to [reading native file](../victory/crates/victory-pe/src/image.rs#L445) in Mach-O format instead of PE. They are left in the Windows set without weakening the checks.
- PowerShell is missing on the audit machine. The results of running on Windows are shown below.

## Windows results December 6

`c654066` passed 28 out of 29 checks, including WARP. In the GPU group, 21 out of 22 were successful, 3 out of 3 HLE and 4 out of 4 PE passed separately. The test expected a budget of 2816 MiB; in the Series S profile, these inputs are set to 2560 MiB. Test waiting has been fixed in the experimental branch. In the profiles being checked, the volume is set as before.

The `codex/upload-reliability` branch contains the extended script and the corresponding sources. Version `c8073ce` passed 36 out of 36, version `6525f80` passed 48 out of 48 with WARP. To repeat, take the script and tests from the same revision. [Test data](../research/experiments.md) relates to fault behavior and PE parsing. The game's verification criteria are defined in [protocol](README.md).
