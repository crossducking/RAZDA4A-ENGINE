# Map of sources and evidence

Cut to December 6, 2026 before the audit branch was created. Control for comparing sources - `c654066`. All conclusions about the composition of branches refer to this image. For the current task, open [status](../STATUS.md), for results - [registry of experiments](experiments.md).

## Where is the code

At the time of the cut, `main` (`2cea4d4`) contained only the initial description of the C++ project. The Victory Rust project was imported into `229d333`. The history before the control audit is linear.

```text
2cea4d4 → 229d333 → 9abfae5 → 29b44e9 → 14198c7 → a3831c1 → c95f39c
        → 037258f → 72b0a30 → afce4bc → f77dd32 → c654066
```

Below are all 23 legacy branches with the prefix `codex/`. Two heads enter the history of control, one coincides with it, nine continue it, eleven diverge from it. Base denotes the point from which changes are listed. The numbers **−/+** show the number of commits only in control and only in branch `git rev-list --left-right --count c654066...<branch>`. Git affinity does not confirm that the corresponding EXE was used in a particular experience.

| Branch without prefix | Base → head | −/+ | What makes a branch different |
|---|---|---:|---|
| victory-xmem-buffer | 229d333 → 9abfae5 | 9/0 | Importing XMem Ranges for Read Buffers |
| victory-batch-pool | 9abfae5 → c95f39c | 5/0 | UAV pool and measurements 29b44e9, 14198c7 |
| light-route-gate | afce4bc → c654066 | 0/0 | Control. Route qualification, cumulative pass counter |
| command-readiness | c654066 → 26e36bb | 0/1 | Relationship between records, tasks and team readiness |
| host-code-lock | c654066 → c2664ee | 0/1 | Host code pinning, separate pair |
| journal-kept-ranges | c654066 → c208bd3 | 0/1 | Early check of the log of changed pages |
| pso-speculative-cap | c654066 → e94017c | 0/1 | Early Graphics PSO Limit |
| raw-snapshot-templates | c654066 → 31849bd | 0/3 | Built-in CBVs, Snapshot Errors, Unblocking STAGING |
| title-image-residency | 31849bd → 8bc5b8f | 0/4 | Pinning the game code on top of the previous three changes |
| thin-direct-recording | c654066 → 5b20dac | 0/1 | Direct transmission of short recordings |
| thin-external-prefix | c654066 → 472faa7 | 0/1 | Synchronous prefix processing before external write |
| thin-external-prefix-decoder | 472faa7 → d653ee2 | 0/2 | Decoding the full private prefix |
| behind-wait-split | afce4bc → 64fa729 | 2/1 | Waiting for empty and non-empty queue |
| cbv-place-ab | afce4bc → a54ad7a | 2/10 | CBV placement and warm-up checks. We measured, in particular, the intermediate f40db4c |
| cpu-refresh-allocations | afce4bc → a59cdca | 2/1 | Reuse of ranges during refresh and send |
| dstorage-staging-stats | afce4bc → 40c4650 | 2/1 | DirectStorage temporary memory counters |
| dstorage-worker-cap | 64fa729 → 1bb2540 → 9b8640e | 2/3 | The same statistics on top of divided expectations, then the flow limit |
| fill-trace | afce4bc → 6da2d39 | 2/1 | DXBC hashing limit. Basic Fill tracing already in afce4bc |
| heap-spread-single-check | afce4bc → 6f0ae32 | 2/1 | One-time verification of descriptor candidates |
| listed-writeback | afce4bc → caf0dd6 | 2/2 | Reusing ListViews Entries, Counter Deltas, and GPU Checking |
| window-memory-evidence | afce4bc → e7d1cbd | 2/1 | Sampling window memory during periodic GPU measurements |
| xmem-range-reasons | 9abfae5 → ff80aab | 9/1 | Reasons for switching from XMem import to copying |
| xmem-range-reasons-afce4bc | afce4bc → efd4be5 | 2/1 | Same edit on a later base |

Checking `git show <sha> | git patch-id --stable` returned two matches. For `ff80aab` and `efd4be5` the identifier begins with `f04f08f0`, for `40c4650` and the intermediate `1bb2540` with `21ac330d`. Count each edit once. The databases and executable files of these branches are different. A branch with a later date cannot be automatically considered a merged build.

## What is inherited from the documentation

| Material | How to use in Engine R |
|---|---|
| `git show c654066:victory/AGENTS.md` and [old index](../victory/docs/research/INDEX.md) | Maintain requirements for test rig isolation, saves and checks. The photo does not have a remote configured. The recipe with `origin/dev` and the journal of only its own branch is outdated. |
| [Performance Status](../victory/docs/PERF_STATE.md) | 23 branches have three versions of the file. 2 have the last entry for November 30, 11 for December 5, 10 for December 6. In the control version, measuring the influence of the profiler is still expected; it is already in the archive. The mentioned `a59cdca` is in a separate thread. |
| [Test instructions](../victory/docs/TESTING-HANDOFF.md#L44), [plan Wave 13](../victory/docs/WAVE13-MASTER-PLAN.md#L3), [old analysis of FPS](../victory/docs/WAVE13-FPS.md), [corrections](../victory/docs/WAVE12-13-FIX-PLAN.md), [reports](../victory/docs/reports/checkpoint-02.md) | Sources of hypotheses. They change the processor, version, criteria and frame generation. The Wave 11 base with 7800X3D cannot be compared to the current run on the Ryzen 5 5600. |
| [Wave 15](../victory/WAVE.json), [release rules](../victory/docs/README-RULES.md), [sync](../victory/docs/upstream-sync-analysis.md), [integration PR](../victory/docs/integration-community-prs.md) | Describe the history and publication of the original project. The Wave number does not identify the local EXE. |
| [Material Policy](../victory/docs/asset-policy.md), [Victory Architecture](../victory/docs/architecture.md), [repeat GPU](../victory/docs/replay.md) | Git content restrictions remain. Check technical descriptions against the sources of a specific revision. |

## Local archive and tools

`V` means the external directory `<PRIVATE_ARCHIVE_ROOT>` next to the main working tree, `P` means `V/probes/batch-place-20261205/<PRIVATE_ARCHIVE>`. These are abbreviations in documents. For another workstation, request the location or use the copy provided. If the archive is not available, mark the result as unverified. Archived scripts can access test rigs and change configuration. You do not need to run these scripts to read the results.

| Problem | Where to look | Limit of applicability |
|---|---|---|
| Assembly and playback | [xtask](../victory/xtask/src/main.rs#L23), [launcher](../victory/tools/launcher/README.md), `victory/presets/`, `victory/apps/victory/tests/`, [replay](../victory/docs/replay.md#L43) | Match the exact executable file, Agility and the saved environment. Replaying a captured frame does not reproduce the input and streaming of the entire game. |
| Easy measurements | [intervals](../victory/crates/victory-gpu/src/host.rs#L11216), [route quality](../victory/crates/victory-gpu/src/route_gate.rs#L41), `P/route-120-v3.cs`, `P/stand2-run-120-pair-v3.ps1`, `P/profile-gate/`, `P/player-qualified-profile/` | Markers, focus, and input delivery support the script. The camera, coordinates and visibility of objects require separate verification. |
| Frames, pairings and order | `P/analyze-120.py`, `P/test-sustained-120.py`, `P/walk-comparison.py`, `P/day-throughput/analyze-ab-phases.py`, `P/readiness-results/analyze-static-prefix.py` | Check interval boundaries, clock offsets and phase selection rules. Analyzers have different definitions of sampling. |
| CPU, memory, GPU | [Phase 2](../victory/crates/victory-gpu/src/phase2_prof.rs#L20), [timeline](../victory/crates/victory-gpu/src/timeline.rs#L1), `P/readiness-cpu-observer/`, `P/readiness-page-faults-retained/`, `P/readiness-page-faults-symbols/`, `P/day-throughput/frame-submit-analysis.py` | Diagnostic routes and assemblies with profiling. Read only the actually saved window, check for losses and character matching. |
| Earlier measurements | `V/probes/city-20261205T125107Z/`, `V/probes/memory-path/`, `V/probes/victory-xmem-buffer-20261205/`, `V/probes/batch-place-20261205/` | Urban surveillance, microcopy testing, XMem import, UAV pool and Fill. Separate test rigs and scripts. |
| Technical materials | `V/analysis/`, `V/rea/`, `V/stands/` | Analysis of downloads and formats, local research materials and information about test rigs. Keep content outside of Git. |

36 `bench*` catalogs were found in `P`, including incomplete and repeated uploads. When identifying, check the time, variant, hash and `result.json`. Of the two names with the suffix `12012`, the CSV of both sides is in `bench120-left-v3-storage-ba-confirm-20261205T221310045Z-12012`. The number of directories does not specify the number of independent dimensions.
