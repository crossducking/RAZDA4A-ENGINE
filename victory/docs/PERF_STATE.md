# Engine R P01 December 7, 2026

[HW-06, manual walk](../../benchmarks/hw06-game.md) on P01 with pre-read and regular pool. In 155 s, 2447 frames, 15.79 FPS, p99 171.8 ms, 28 intervals over 150 ms were obtained. The 60-110 s section gave 15.78 FPS versus 15.38 for R01. Loading conditions varied. Separate evaluation of a switch requires a replay on a single EXE.

[HW-07](../../benchmarks/hw07.md) in host.rs and host/early_submit.rs checked for earlier group termination. In the first pair 15.87 → 15.10 FPS, in the reverse 14.65 → 12.18 FPS. Not accepted. The patch is available separately from the main code. The P01 profile is located in tools/launcher/Services/P01.cs.

# HW-06 · first reading of direct copies · 2026-12-07

Prototype from `7952976`. In `host/send.rs`, before allocating UPLOAD, module `host/send/cold.rs` checks up to 256 pages of already allocated full 64 KiB blocks. If the 16 minimum and the quarter sample minimum are missing, `VICTORY_DIRECT_PREFETCH=1` asks Windows to prepare these blocks. Independent `VICTORY_DIRECT_BURST=1` selects a pool of up to eight threads for direct copies to `land.rs`, taking into account the caller. With both flags turned off, there are no requests to Windows and no additional pool. Data versions, synchronization, and the set of bytes copied do not change.

Test rig 2, Ryzen 5 5600, 16 GiB RAM, RX 9060 XT. Isolated test `48BB63E8EFCB` from request to UPLOAD readiness, without playing or executing GPU commands. A - control, P - hint, B - pool, X - shared. Order APBX and XBPA, 12 measurements after warm-up in each direction for six scenarios. All 576 measurements were subject to data verification and constant replication. On the first 16 MiB reading, median A/P/B/X were 13.41/7.84/7.99/7.53 ms. When warmed up, the half is faster than P, 4.22 vs. 7.10 ms for A. When warmed up through another mapping, X is worse in both orders, 2.41 vs. 1.62 ms for A. In the first order, the maximum on the first reading is worse for X than A, 22.87 vs. 13.80 ms. There is no stable conclusion about rare pauses.

Leave both flags disabled. Compare A and P on the playback scene, check X separately if there is enough CPU available. In the diagnostic build, the `direct reads 15s coverage` summary shows the sample, number of missing pages, volume of hints accepted, and pool requests. To estimate actual disk input, independent read data is needed. Remove summary after game comparison. Game FPS and texture appearance times were not measured. Primary units - HW-06, series A1–A2, P1–P2, B1–B2, X1–X2.

# CPU submit while walking · 32 MiB · 2026-12-06

In two runs in forward and reverse order, the total interval of 60.75–115 s gave 13.01 and 12.92 native FPS. The medians of `sub_total` were 50.24 and 48.08 ms, `ref_front` 13.02 and 11.99 ms, `card_before` 9.97 and 9.13 ms, `run_def` 9.37 and 8.40 ms. This is the data of rows of 706 and 701 intervals matching the number, draws and frametime. The median `rf_plan` is about 1.1 ms, closed lists are already cached by the refresh plan. The operation time of individual threads, for example `rf_buf`, is not equal to the gain in frame duration.

In 5-second windows, `SEND_DIRECT` takes between 1.57 and 11.96 ms per frame and accounts for a noticeable portion of `CB_SEND_TAKE`'s growth when walking. In this thread, `send::take` reads game memory pages into the send buffer. The data doesn't allow you to separate higher send volume from expensive reads or waits for worker threads. There is no confirmed re-sending of the same bytes. The previous `a59cdca` removes intermediate allocation when splitting ranges and saves the reading volume. The next measurable step for this path is to compare the direct bytes, number of ranges, read time and wait of all jobs for one submit number. Separately distinguish between a complete update and an observed dirty page.

To benchmark profiler overhead, `VICTORY_ROUTE_GATE_FILE` provides a short CSV of Present. It contains observed draws, a successful Present flag, the presence of a recorded mesh command, calls to submit and PSO creation, discarded draws, and texture loading status. The mesh attribute means the command is written to a list; the resulting indirect call groups are determined by the GPU. A comparison on one EXE with one save and a warmed-up cache uses three modes: full Phase 2, Phase 2 without wide CSV and Phase 2 turned off. All three use one light gate and `VICTORY_FRAME_TIMES_FILE`, FG is turned off. Forward and reverse order required. GPU testing and overhead measurements are pending.

# Indirect-batch UAV · RX 5700 XT · 2026-12-05

Control `29b44e9` adds counters, fix `14198c7` returns buffers to the pool after the last execution of the fence list is completed. The assembly and two target Windows tests passed. On the RX 5700 XT, diagnostics A4 and B were compared with the same input schedule, settings and source shader cache. The geometry of the parking lot is comparable. B4 then repeated the movement using the landmarks of the umbrella and the house. The last press of L has been reduced from 4.8 to 2.2 seconds, and a pause of 35 seconds has been added before walking. In B the movement was directed towards the stairs, in A4 - towards the umbrella and the house.

| Phase | Full frames A4 → B → B4 | New batch UAV A4 → B → B4 | Loss when destroying list A4 → B → B4 | FPS A4 → B → B4 |
|---|---:|---:|---:|---:|
| Parking | 101 → 161 → 136 | 4391 → 0 → 0 | 4349 → 0 → 0 | 1.69 → 2.70 → 2.28 |
| Rotate | 17 → 23 → 18 | 907 → 0 → 0 | 904 → 0 → 0 | 1.47 → 1.92 → 1.63 |
| Walking | 29 → 22 → 35 | 1454 → 7 → 0 | 1460 → 0 → 0 | 1.36 → 1.03 → 1.65 |

| Phase | New batch UAV, MiB/frame A4 → B → B4 | Four way buffer, MiB/frame A4 → B → B4 |
|---|---:|---:|
| Parking | 10.87 → 0 → 0 | 127.03 → 109.21 → 117.87 |
| Rotate | 13.34 → 0 → 0 | 149.60 → 138.19 → 135.18 |
| Walking | 12.53 → 0.08 → 0 | 162.59 → 169.07 → 131.05 |

The total number of successful new batch UAVs in A4 and B was 6752 → 7. Cleaning and pool overflow in the measured phases are zero. `d3d_alloc_mb` considers the requested sizes of the four instrumented buffer paths before confirming success. The indicator covers part of D3D allocations and does not measure occupied VRAM. Flow indicators may fall into an adjacent frame. A4 had more black objects, B and B4 had more missed draws per 1000 draws. The entries for shaders A4 → B by phase were 15 → 0 / 0 → 5 / 0 → 30, in B4 - 0. Differences in angle and position, omissions and work with shaders do not allow us to attribute the change in FPS to a fix.

The initial A ended OOM, A2 started loading, A3 had a different starting scene and lost focus towards the end of the stop. They are not used as the main pair. B2 did not reach measurements due to input trace format.

# RDNA1 · RX 5700 XT · 2026-11-30

## 1. Goal, test rig and metrics

Branch `feat/rdna1-captured-pass-evidence`; code `c32e4af`, five commits from `e6ea477`. The goal is to reproduce the game pass, check the GPU result, and keep the data visible for the next reader. The benchmark for native 30 FPS is 33.33 ms between Present.

- Windows 11 Pro, build 26300 · Ryzen 7 2700 · RX 5700 XT 8 GiB, SM 6.6, MeshShaderTier=0, BarycentricsSupported=0 · RAM 16 GiB. Game on HDD, Series S profile, FG=0. Eight identical source profile files; There is no open world saving. The scene is an outdoor splash screen.
- `A` and `W` are anonymized archive roots for the historical captured-pass investigation. References below are relative evidence identifiers. Private machine paths and the source archives are not distributed.
- Functional base `bc4fa38`, frame 13965 - 2911 draw, 213.849 ms, mesh/PS pair with PS ending `7d524cf6` rejected. On `c32e4af`, frame 13475 - 2404 draw, 136.839 ms, this pair is sent to the queue. The amount of work differs between frames. [Checkpoint 03](reports/checkpoint-03.md).
- Current diagnostic slice `ours-09` - 495 consecutive intervals, p50 184.628 ms, p99 1141.917 ms, 0/495 within 33.33 ms. Capture and compilation included. There is no controlled measurement of FPS gain. Data - `A/evidence/ours-09-frames.csv`, `A/evidence/ours-09.json`.
- Archive pass 1480 was repeated at frame 20223: commands 679 → 683 → 685 → 825, then composition to target 156. The final target and frame matched all 518400 captured 960x540 RGB pixels. Check - `A/verify_live.py`, image - `A/RX5700XT-20223.png`.

## 2. Implemented changes and measured effect

| Revision | Files relative to repository root | What's checked |
|---|---|---|
| `d9fc7bd` | `crates/victory-hle/src/modules/xmem.rs`, `crates/victory-gpu/src/descriptor/host.rs` | The trace linked the game allocation in 1277 MiB with two counters in 1 KiB. In the repetition of frame 15119 these are two separate resources L0 of 64 KiB. `A/evidence/frame-15119-two-UAVs.txt`. |
| `dbcd550` | `crates/victory-shader/src/emit/mesh_expand.rs`, `crates/victory-gpu/src/indirect.rs`, `crates/victory-gpu/src/pipeline/host/mesh_fallback.rs` | Compute expands the mesh and limits indirect arguments. Six Dispatch/Draw pairs were tested, including null arguments and exceeding the limit. The real indirect call is frame 20223, command 2183. `A/evidence/frame-20223-commands.txt`. |
| `60c32be` | `crates/victory-shader/src/emit/lower.rs`, `crates/victory-shader/src/emit/valu_tests.rs` | Fixed byte literal sign in dot product. The first hardware vector before the change gave 1199580278 with the standard 1199587190; After the change the test passed. `A/evidence/dot-before.txt`, `A/evidence/dot-after.txt`. |
| `bc4fa38` | `crates/victory-shader/src/emit/rect.rs`, `crates/victory-gpu/src/pipeline/host.rs` | Passing triangle weights via GS. Two previously rejected pairs are created on RX; 8 + 5 draw in frame 13965. `A/evidence/barycentric-PSO.txt`. |
| `c32e4af` | `crates/victory-shader/src/io.rs` | Fixed accounting for rewrites with the same execution mask. For PS `f75dc79c7d524cf6`, excess vertex reads were reduced from 21 to 0; The driver received PSO, frame 13475, command 1314. `A/evidence/f75-replay-RX5700XT.txt`. |

## 3. Tested hypotheses and result boundaries

- Descriptor lookup hypothesis: at 11091 accesses, increasing the cache from 1024 to 8192 positions reduced accesses to the main table from 903 to 896. Frame time was not measured. `A/evidence/lookup-replay.txt`.
- Two counters in one DEFAULT buffer saved all 65536 bytes of the page, taking into account the expected reset. The forced path through the CPU added 2048 Bytes each way and one wait. With warm-up cleaning in two runs, the median Dispatch + UAV barrier is about 1.26 μs for both placements. `A/evidence/replay-15119.txt`, `A/evidence/comparison-480.txt`.
- `Step::Fill` reads 480 Bytes from guest memory for upload. In one window `ours-06`, five waits took a total of 35.7 ms/frame; last address `0x17cfd00`. The UAV spanned 174 MiB. The exact dynamic addresses of entries have not been established by this journal. `A/evidence/ours-06-waits.txt`.
- Standard `CARD_STEPS=1`, `ours-10`: 18.17 GPU fills per frame in one window; the dependent regular copy left one wait of 34.6 ms. Log - `W\ours-10\runtime.log`, window 14:21:00 UTC. A separate test stored all 120 words on the GPU before rewriting the source in each of seven cases. `A/evidence/480-bytes-on-RX.txt`.
- **Run `CARD_STEPS=2` (`ours-11`) was interrupted by the owner before the scene marker. It is invalid for outputs based on FPS and frame-time.** Confirmations - `W\ours-11\manifest.json`, `W\ours-11\finish.txt`, `W\ours-11\result.txt`; file `W\ours-11\frames\before-world-ops.txt` was missing when stopped.
- Separate prototype for **different** pair, mesh `857b2e13c9cc107f` + PS `63051e97862e7dad` (first frame skip 13475, command 2): same VS and six color targets, same vertex reading → `0x80070057`, attribute passing via GS → `S_OK`. Control triangle: **64/64 pixels, 21 values ​​and three weights, 0 errors**. Game PS is tested to create PSO; pixel verification used reference PS. The game runtime does not yet contain this replacement.
- Hardware protocol: `A/evidence/attribute-transfer-RX.txt`, lines 3–5.
- Sources and repetition: `A/rasterization-check/attribute-transfer/triangle.hlsl`, `A/rasterization-check/attribute-transfer/triangle-probe.cpp`, `A/rasterization-check/attribute-transfer/reproduce.ps1`.

## 4. Invariants

- GPU→GPU dependencies respect the order of writes and reads in queues. For the game, keep the visibility of the requested 80 B and 16 B in the guest memory. Maintain the version of constants until the last reader, including cases of rewriting from the CPU.
- Preserve signed byte weights, active track masks, three-vertex order, and limiting indirect arguments. The reference for the active path is command 1314 of frame 13475.
- On test rig there is one GPU owner by [AGENTS.md](../AGENTS.md). Same profile, route, warm-up and FG=0 for comparison; The time of loading the HDD and the first creation of PSO should be recorded separately. Store game materials according to [repository rules](asset-policy.md).

## 5. Next two steps

1. Complete `CARD_STEPS=2` on the EXE and the eight profile files from `W\ours-09\manifest.json` and `seed.csv`. Wait for the world marker. On the same warm-up period, compare with modes 0/1: the number of transfers of 480 B to the GPU, the reason and duration of residual waits, native p50/p99 and the spread of repetitions.
2. Transfer the transmission of TEXCOORD1.xyz and TEXCOORD4.xyzw from each of the three vertices to the translator and GS for adapters without hardware barycentrics. Repeat the 64/64 control, then check the submission of the previously rejected pair and its contribution to the game color goal. Separately measure the cost of replacement on the same route.
