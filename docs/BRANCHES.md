# Local branch map

This file describes the local research branches that were published with the sanitized history. Each branch is an independent experiment or a publication snapshot. Results belong in the research register and do not imply acceptance of the hypothesis.

| Branch | Sanitized tip | Purpose |
| --- | --- | --- |
| `codex/behind-wait-split` | `33693ecfaa13` · Split empty and nonempty submit-worker waits | Measure CPU/GPU wait categories and behind-submit behavior. |
| `codex/cbv-place-ab` | `2919e959bd5f` · Verify matched CBV warm provenance and document quality evidence | Compare constant-buffer placement policies. |
| `codex/command-readiness` | `0307cc25dcd3` · Trace thin command readiness through behind submission | Trace command readiness before submission. |
| `codex/cpu-refresh-allocations` | `ac5fca443e4c` · Reuse range storage in shadow refresh and direct sends | Audit CPU refresh allocations and early exits. |
| `codex/direct-read-ahead` | `b422f4cd93ff` · Gate direct upload prefetch and burst workers on sampled residency | Test direct upload prefetch and read-ahead. |
| `codex/dstorage-staging-stats` | `a3ffa45d463e` · Report DirectStorage staging charges in diagnostics | Measure DirectStorage staging behavior. |
| `codex/dstorage-worker-cap` | `9eecf31ff5c9` · Allow an opt-in DirectStorage worker cap | Test DirectStorage worker limits. |
| `codex/engineering-audit` | `04c7c95c2b29` · Record isolated upload results and add reproducible memory and route audits | Consolidated audit notes and reproducible analysis. |
| `codex/fill-trace` | `b6f0690ed442` · Hash only the declared bounds of raw DXBC containers | Trace fill and upload completion waits. |
| `codex/heap-spread-single-check` | `ac061a259cf7` · Validate spread heap candidates only once | Check heap spread and residency behavior. |
| `codex/host-code-lock` | `2a7d29ce3e0a` · Add opt-in residency for executable host PE pages | Test executable host-page residency. |
| `codex/journal-kept-ranges` | `b8168f9598bd` · Skip grouped refresh preparation for a kept write-watch journal | Test kept write-watch ranges in refresh preparation. |
| `codex/light-route-gate` | `85770a7655cd` · Keep route drop telemetry cumulative across meter windows | Reduce route-gate overhead during measurement. |
| `codex/listed-writeback` | `a6f0f95361ae` · Report exact listed update deltas and GPU test completion | Test listed writeback and upload reliability. |
| `codex/parallel-command-prep` | `b422f4cd93ff` · Gate direct upload prefetch and burst workers on sampled residency | Prepare command lists in parallel. |
| `codex/pso-speculative-cap` | `5209b527bb2c` · Measure and cap speculative early graphics pipelines | Test speculative pipeline creation limits. |
| `codex/publish-p01` | `fe243ebcef19` · Document local experiment branches | Published P01 and P01.1 launcher preparation. |
| `codex/raw-snapshot-templates` | `7b67cef547cd` · Release texture staging lock before logging idle sweep | Prepare raw-snapshot capture templates. |
| `codex/sparse-refresh` | `e85e86034a14` · Test opt-in sparse refresh of read-only direct uploads | Test opt-in sparse refresh. |
| `codex/submit-stalls` | `062cbdd7ddf2` · Correlate long submit and refresh spans with Windows scheduling events | Correlate long submits with scheduling events. |
| `codex/texture-scheduler` | `3ca9fa42e6ac` · Add an opt-in deadline index and event prioritization for texture retries | Test deadline-aware texture retries. |
| `codex/thin-direct-recording` | `c604ac4d3d6a` · Forward short thin recordings through typed host list calls | Forward short recordings through typed host calls. |
| `codex/thin-external-prefix` | `b7810c95d873` · Translate private setup prefixes at the external recording boundary | Translate private setup prefixes at recording boundary. |
| `codex/thin-external-prefix-decoder` | `7b37c4c9b060` · Decode complete private command prefixes before external recording | Decode complete private command prefixes. |
| `codex/title-image-residency` | `b529750ca535` · Add opt-in residency for executable title image pages | Test title image page residency. |
| `codex/upload-reliability` | `c20a74ddd3e4` · Verify upload failure handling and prepare matched route116 comparisons | Verify upload failure handling and matched routes. |
| `codex/victory-batch-pool` | `ad512cc41f7e` · Add per-frame batch allocation measurements | Test Victory batch pool behavior. |
| `codex/victory-xmem-buffer` | `480395c6112e` · Port V2 XMem section-range imports for read-only placed buffers | Test XMem buffer behavior. |
| `codex/window-memory-evidence` | `67d461e284b1` · Sample loose window backing during GPU memory heartbeat | Collect window-memory evidence. |
| `codex/xmem-range-reasons` | `3b5223534e90` · Report why XMem range imports fall back to copies | Classify XMem range reasons. |
| `codex/xmem-range-reasons-afce4bc` | `b597f6cbef35` · Report why XMem range imports fall back to copies | Follow-up XMem range classification. |
| `history/local-main` | `8e7608a90f4b` · Describe the Engine R project and its first rendering milestone | Local research snapshot. |
| `main` | `fe243ebcef19` · Document local experiment branches | Local research snapshot. |

The `main` branch points to the current P01.1 publication snapshot. The original local `main` tip is retained as `history/local-main` for traceability. Private game data, captures, saves, machine addresses and personal paths are excluded from the published branches.
