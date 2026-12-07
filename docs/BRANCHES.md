# Local branch map

This file describes the local research branches that were published with the sanitized history. Each branch is an independent experiment or a publication snapshot. Results belong in the research register and do not imply acceptance of the hypothesis.

| Branch | Tip | Purpose |
| --- | --- | --- |
| `codex/behind-wait-split` | `64fa729` · Split empty and nonempty submit-worker waits | Measure CPU/GPU wait categories and behind-submit behavior. |
| `codex/cbv-place-ab` | `a54ad7a` · Verify matched CBV warm provenance and document quality evidence | Compare constant-buffer placement policies. |
| `codex/command-readiness` | `26e36bb` · Trace thin command readiness through behind submission | Trace command readiness before submission. |
| `codex/cpu-refresh-allocations` | `a59cdca` · Reuse range storage in shadow refresh and direct sends | Audit CPU refresh allocations and early exits. |
| `codex/direct-read-ahead` | `f471b9d` · Gate direct upload prefetch and burst workers on sampled residency | Test direct upload prefetch and read-ahead. |
| `codex/dstorage-staging-stats` | `40c4650` · Report DirectStorage staging charges in diagnostics | Measure DirectStorage staging behavior. |
| `codex/dstorage-worker-cap` | `9b8640e` · Allow an opt-in DirectStorage worker cap | Test DirectStorage worker limits. |
| `codex/engineering-audit` | `7edff6c` · Record isolated upload results and add reproducible memory and route audits | Consolidated audit notes and reproducible analysis. |
| `codex/fill-trace` | `6da2d39` · Hash only the declared bounds of raw DXBC containers | Trace fill and upload completion waits. |
| `codex/heap-spread-single-check` | `6f0ae32` · Validate spread heap candidates only once | Check heap spread and residency behavior. |
| `codex/host-code-lock` | `c2664ee` · Add opt-in residency for executable host PE pages | Test executable host-page residency. |
| `codex/journal-kept-ranges` | `c208bd3` · Skip grouped refresh preparation for a kept write-watch journal | Test kept write-watch ranges in refresh preparation. |
| `codex/light-route-gate` | `c654066` · Keep route drop telemetry cumulative across meter windows | Reduce route-gate overhead during measurement. |
| `codex/listed-writeback` | `caf0dd6` · Report exact listed update deltas and GPU test completion | Test listed writeback and upload reliability. |
| `codex/parallel-command-prep` | `f471b9d` · Gate direct upload prefetch and burst workers on sampled residency | Prepare command lists in parallel. |
| `codex/pso-speculative-cap` | `e94017c` · Measure and cap speculative early graphics pipelines | Test speculative pipeline creation limits. |
| `codex/publish-p01` | `0d526b3` · Prepare P01.1 shader warm-up in launcher | Published P01 and P01.1 launcher preparation. |
| `codex/raw-snapshot-templates` | `31849bd` · Release texture staging lock before logging idle sweep | Prepare raw-snapshot capture templates. |
| `codex/sparse-refresh` | `6d5acd3` · Test opt-in sparse refresh of read-only direct uploads | Test opt-in sparse refresh. |
| `codex/submit-stalls` | `7952976` · Correlate long submit and refresh spans with Windows scheduling events | Correlate long submits with scheduling events. |
| `codex/texture-scheduler` | `c13a8f2` · Add an opt-in deadline index and event prioritization for texture retries | Test deadline-aware texture retries. |
| `codex/thin-direct-recording` | `5b20dac` · Forward short thin recordings through typed host list calls | Forward short recordings through typed host calls. |
| `codex/thin-external-prefix` | `472faa7` · Translate private setup prefixes at the external recording boundary | Translate private setup prefixes at recording boundary. |
| `codex/thin-external-prefix-decoder` | `d653ee2` · Decode complete private command prefixes before external recording | Decode complete private command prefixes. |
| `codex/title-image-residency` | `8bc5b8f` · Add opt-in residency for executable title image pages | Test title image page residency. |
| `codex/upload-reliability` | `00fdc69` · Verify upload failure handling and prepare matched route116 comparisons | Verify upload failure handling and matched routes. |
| `codex/victory-batch-pool` | `c95f39c` · Add per-frame batch allocation measurements | Test Victory batch pool behavior. |
| `codex/victory-xmem-buffer` | `9abfae5` · Port V2 XMem section-range imports for read-only placed buffers | Test XMem buffer behavior. |
| `codex/window-memory-evidence` | `e7d1cbd` · Sample loose window backing during GPU memory heartbeat | Collect window-memory evidence. |
| `codex/xmem-range-reasons` | `ff80aab` · Report why XMem range imports fall back to copies | Classify XMem range reasons. |
| `codex/xmem-range-reasons-afce4bc` | `efd4be5` · Report why XMem range imports fall back to copies | Follow-up XMem range classification. |
| `main` | `2cea4d4` · Describe the Engine R project and its first rendering milestone | Local research snapshot. |

The `main` branch points to the current P01.1 publication snapshot. The original local `main` tip is retained as `history/local-main` for traceability. Private game data, captures, saves, machine addresses and personal paths are excluded from the published branches.
