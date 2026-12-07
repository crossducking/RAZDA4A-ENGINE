# How to check Engine R performance

[Memory check on test rig 1](stand1.md) · [Local parsing of five traces](../research/readiness.md) · [Cost of freshness checks](../research/refresh.md) · [Buffer lifetime](../research/buffer-lifetime.md)

## Control as of December 6, 2026

Ryzen 5 5600, RX 9060 XT 16 GiB, 16 GiB RAM, Windows x64, Series S. Code base `c654066`. Full source and EXE identifiers and the composition of the sample are recorded in [manifest](control.json). This is a record of origin from the launcher; there was no re-hashing of the binary on the test rig. Six different pairs, each with only the side with the game settings. The number corresponds to `global_t0_rank` to `P/walk-comparison.csv`. The designations V and P are defined in [inventory](../research/inventory.md).

RAW profile, 350ms texture recheck, 16ms base budget, 32MiB DirectStorage on-game temporary memory, Phase 2 and FG disabled. The initial save, input script, EXE, Agility, warm-up fingerprint and library match the manifests. #21 - Side A with [default budget](../victory/crates/victory-gpu/src/draw.rs#L3284). The 6 ms option was in B. Later experiments on code consolidation are not included in the sample.

## Re-calculation without test rig

Python 3.11+, no external libraries. From the project root, if the closed archive is located next to the working tree, execute

```sh
P=../<PRIVATE_ARCHIVE_ROOT>/probes/batch-place-20261205/<PRIVATE_ARCHIVE>
python3 -B tools/audit_walks.py "$P"
python3 -B tools/audit_memory.py "$P"
python3 -B -m unittest discover -s tools -p 'test_*.py'
```

[Reconciliation](../tools/audit_walks.py) complements the archive analyzer. It reads the source logs, checks each time pair and draws, and adds long interval times and UTC-synchronized RAM slices. Does not run archived scripts or record anything. An incomplete log, mismatched inputs, or an aborted route generate an error. In the absence of P, synthetic tests and the table below are available. Then it is impossible to check the runs themselves.

| No. | Running in pairs | Present | FPS | p50, ms | p99, ms | >150 ms, pcs. | Sum >150 ms, s | Draws/Present |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 9 | 1 | 504 | 9.29 | 68.69 | 534.11 | 81 | 25.51 | 7162 |
| 19 | 1 | 661 | 12.18 | 66.84 | 391.15 | 42 | 11.96 | 7632 |
| 21 | 1 | 471 | 8.68 | 70.48 | 771.81 | 59 | 24.96 | 8177 |
| 6 | 2 | 851 | 15.69 | 57.92 | 177.46 | 15 | 2.83 | 5456 |
| 14 | 2 | 789 | 14.54 | 54.72 | 373.12 | 40 | 10.88 | 6349 |
| 30 | 2 | 851 | 15.69 | 57.34 | 187.90 | 17 | 3.70 | 6455 |

**4127 intervals, median of six temps 13.36 FPS.** Median p50 across runs 62.38 ms, p99 - 382.13 ms. If in each recording we replace only intervals over 150 ms with 33⅓ ms and divide the previous number of frames by the new sum of durations, the median will be 16.17 FPS. This is an assessment of sensitivity to long intervals. A real game would have done a different job in the changed time.

The first runs gave a median of 9.29 FPS and 7632 draws/Present, the second 15.69 and 6349. [The available RAM](../architecture/memory.md) also varied. The location in the pair does not prove the state of the file cache. Such a sample cannot be used to attribute a result to a single setting.

To monitor integrity, `input_digests` stores one SHA-256 per launch. [The digest_arm](../tools/audit_walks.py#L42) function hashes the SHA-256 binary sequence of eight input files in a fixed order, including the second party route. The check records the bytes of the local archive at the time of the audit. The origin of files before this date is determined separately.

## Section 71–76 s and adjacent intervals

In each passage at 71–76 s there are at least two pauses over 150 ms. The summary below summarizes six passes, with 30 seconds of observation per line. In the time column, each pause is trimmed along the window boundaries; the end time of the interval is used for the number of pauses. The accuracy of the marks is about 1 ms. Draws/Present are calculated based on sums; loading and skip deltas are calculated based on adjacent values ​​of cumulative counters.

| Time, s | Present | >150ms | Amount of pauses, s | Draws/Present | With mesh | Skipped draws | Loading textures, MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| 66–71 | 373 | 26 | 6.68 | 8130 | 367 | 61323 | 509.8 |
| 71–76 | 362 | 30 | 7.69 | 7458 | 353 | 60047 | 378.2 |
| 76–81 | 347 | 25 | 8.29 | 7235 | 340 | 53570 | 566.1 |

Only in numbers 6 and 30 does the middle window lead in pause time among these three windows of its launch. In No. 14 the heaviest window is in front of it, in No. 9 and 21 - after it, in No. 19 - in front of it. Scan priority is a repeatable pause mechanism. The time after the start is not enough to select a frame. The value `tex_due` is the current queue, it cannot be summarized as completed downloads.

## Measurement limits

- Start of countdown - the start event of the route after the world appears. Hold the position for up to 60 seconds, turn for 0.75 seconds, then move. From `elapsed_s` and `t_s` subtract `start.pacing_s`. The ETW time can already be adjusted to the route. Check the scale using markers.
- Take intervals whose **end** falls into [60.75 s, 115 s). Compare pacing and successful Present in gate by time and draws. FPS = N / 54.25. The boundary interval is taken into account entirely in the sum of durations, so it may differ from the window width. To compare only completely nested intervals, give a separate line.
- p50 is the median of the intervals, p99 is the element with the number ceil(0.99 N) in ascending order, starting from one. For 1% low use 1000 / average of worst ceil(0.01 N) intervals in ms. Show the maximum, number and sum of intervals >150 ms, distribution by area and spread of repetitions. For groups, take the medians of the runs separately.
- The timing of the display, the uniqueness and completeness of the picture do not follow from a successful Present. We need comparable benchmarks, input, command composition, mesh, skip rate, PSO, loading and separate correctness check. If coordinates or visual verification are not available, limit inference to observation. Do not count the empty tail of a walk as acceleration.

## Surveillance modes and prices

The names below describe the purpose of the experience. These are not ready-made launcher flags.

| Mode | What to include and what to check |
|---|---|
| Play | Work profile with minimal entry. Do not change the installed assembly. |
| Benchmark | FG=0, Phase 2 off, light intervals and gate. Compare with Play on the same EXE to estimate your own recording price. |
| Diagnostic | Only the necessary counters. For Full, the additional price has already been observed in both orders. Reasons to isolate separately. |
| Trace | Short event ETW or timeline, actual coverage boundaries, lost events and observer costs. The result applies to the mechanism. |
| Validation | Checking the correctness of the data and image. Map inputs, outputs, and visibility of changes to the last reader. Photography is prohibited at drive-thrus. |

[Phase 2 and gate](../victory/crates/victory-gpu/src/lib.rs#L69) are included in the Windows build, regardless of the diagnostics Cargo function. When disabled, [span](../victory/crates/victory-gpu/src/phase2_prof.rs#L417) checks the flag and skips the timer, [counters](../victory/crates/victory-gpu/src/phase2_prof.rs#L485) check it before recording. [Gate](../victory/crates/victory-gpu/src/route_gate.rs#L15) leaves atomic reads even without a file. The cost of these checks has not been measured separately. Full/Off does not isolate the price of a wide CSV. Determine acceptable costs based on repeatability A/A for a specific mode, publish the difference and spread. For now, numerical admissions are open.

## Allow new comparison

1. Check the status of test rig. Record SHA code and EXE, settings, driver, Agility, save and cache copies, warm-up status, route source, input and background loads. Record the change and a way to verify that the mechanism actually turned on.
2. First A/A with the same inputs, then A/B and B/A with repetitions. Compare the first starts with the first, the subsequent ones with the subsequent ones. Check a real cold start and a long session separately. For causal inference, the coincidence of clicks is not enough.
3. Print both sides, number of usable frames, errors, OOM, interrupts, skips, scene load, available RAM and commit margin. Explain exceptions before interpretation. If the control fails, save the result as unsuitable for this test.
4. Accept the effect after checking the direction in both orders, repeatability relative to A/A, preservation of the amount of useful work and correctness. Leave conflicting results open. Changing the local counter is evidence of a mechanism. The player's gains are verified separately.

## MEM-05 · pairs on route 116 s

[Comparison of runs ](../tools/compare_uploads.py) works with isolated copies from `P/upload-qa-20261206`. From each catalog we need `env.json`, `preparation.json`, `qualification.json`, `save-input.json`, `result.json`, `route116.csv`, `pacing.csv`, `route-gate.csv` and `runtime.log`. For historical pairs with a route of 120 s, use [separate check](../tools/audit_walks.py).

Before the start of the series, secure in a closed archive a revision of the code, SHA-256 of the executable file and SHA-256 of the source `build-result.json` for each assembly. For control, the first two values ​​must match [manifest](control.json). After transferring each launch, check the hashes with the source and fill in `input_digest`. Function `compare_uploads.digest_arm` calculates the SHA-256 concatenation of binary SHA-256 files of nine files in the order `FILES`. This captures the state of the local archive.

In the example, replace the name and hash patterns with data from verified runs. For the first A/A calculation, leave only `builds.control` and the first pair.

```json
{
  "builds": {
    "control": {"revision": "c6540665c5557073e7817f56889316eaaa0e8c48", "exe_sha256": "3DEF221E90E3E9979A3C326B3ACFA209AFBFA3850D699B32571048AFBC1C49B6", "build_sha256": "CONTROL_BUILD_SHA256"},
    "candidate": {"revision": "6525f80d9e4b30662b46a57899f2f50390f0be8d", "exe_sha256": "CANDIDATE_EXE_SHA256", "build_sha256": "CANDIDATE_BUILD_SHA256"}
  },
  "pairs": [
    [{"path": "upload-qa-20261206/results/upload-qa-01", "type": "control", "input_digest": "RUN01_SHA256"}, {"path": "upload-qa-20261206/results/upload-qa-02", "type": "control", "input_digest": "RUN02_SHA256"}],
    [{"path": "upload-qa-20261206/results/upload-qa-03", "type": "control", "input_digest": "RUN03_SHA256"}, {"path": "upload-qa-20261206/results/upload-qa-04", "type": "candidate", "input_digest": "RUN04_SHA256"}],
    [{"path": "upload-qa-20261206/results/upload-qa-05", "type": "candidate", "input_digest": "RUN05_SHA256"}, {"path": "upload-qa-20261206/results/upload-qa-06", "type": "control", "input_digest": "RUN06_SHA256"}]
  ]
}
```

Keep original directory names from `preparation.run`. The chronology is specified by the process and route UTC tags. A/A is executed first, launches of one pair occur in a row. To calculate the control pair and then the entire series, execute the appropriate command from the root of the tree.

```sh
python3 -B tools/compare_uploads.py --aa-only "$P" "$P/upload-qa-20261206/aa-manifest.json"
python3 -B tools/compare_uploads.py "$P" "$P/upload-qa-20261206/comparison-manifest.json"
```

**Admission.** Requires regular closing with code 0, status `complete`, full route, window focus, PID and time match, consistent pacing and gate entries. The 250ms click tolerance corresponds to `route-readiness.cs`. The connections between manifests, warming up, saving, library, RAW350 Control settings with five broadcast streams, Phase 2 and FG turned off, are checked. Different isolated directory paths and different tested assemblies are allowed. Active PSOs, traces, repeated directives from one source in `VICTORY_LOG`, duplicate entries, breakage, zero scene work or an empty tail exclude the pair.

**Calculation.** In the window from 60.75 to 115 s, FPS, p50, p99, maximum, 1% low, number and duration of long intervals, sum of draws and number of frames with mesh are calculated. For memory, the number of heartbeat slices and the ranges `free_mb` and `private_mb` in MiB are indicated. Counter `tex_uploads_total` reflects downloads. The increase `tex_full_total` shows the number of passes with insufficient space for textures. `tex_upload_bytes_total` in bytes and `dropped_total_delta` in spaces are given separately. For `tex_due` the minimum, maximum and last value of the queue are given. Deltas are taken from the event before the first selected Present with a monotonicity check. Sections 66–71, 71–76, 76–81 and 110–115 s are shown separately, `uploads_mib` is given in MiB and `long_ms` in ms. Differences are calculated based on the same trigger positions; the difference between two controls is shown separately.

**Validation limits.** The analyzer verifies the launcher's evidence. If there is a copy of `build-result.json` in the launch directory, it also checks its SHA and control (`complete`) or candidate (`completed`, `hashes`) format fields. The commit system stock is fixed separately before the start and after the exit. Additional testing is needed to assess the comparability of the scene and the timing of the texture levels. The mere presence of draws and mesh is not enough for this.
