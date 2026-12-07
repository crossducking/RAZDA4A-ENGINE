# HW-06 · manual walk with prefetch

December 7, 2026 · Test rig 2 · P01 · [Frames and resources](hw06-game.csv) · [Queue and preparation time](hw06-queue.csv) · [Isolated copies](hw06.md)

**The walk was noticeably smoother than earlier runs.** The owner reported that the repeated drops on almost every step had disappeared, with occasional spikes remaining. The active 155-second window contained 2447 frames, averaging 15.79 FPS, with 28 frame intervals above 150 ms. The two longest intervals were 2.24 and 1.23 s. The last 55 s contained two intervals above 150 ms, with 16.31 FPS and p99 115.6 ms. One walk cannot isolate the contribution of prefetch.

## What were compared

P01 - `codex/direct-read-ahead` to `f471b9d` from `7952976`, EXE `8B01FAAF5609`. Series S, FG off, `VICTORY_DIRECT_PREFETCH=1`, `VICTORY_DIRECT_BURST=0`, `VICTORY_FILE_PHYSICAL=1`. The same 110 parameters as in the R01 manual control after replacing the copy roots, plus two new switches. The original test save, warm-up fingerprint, driver library, and 5048 compiled pipelines match. Before launch, 10764 MiB of RAM is free versus 10524 MiB for R01. One copy of the game, no input injection. P01 is recorded with light engine counters and system second sampling, without WPR. In R01 and N01 there was also a system trace. Overhead costs were not measured separately.

The reference point for manual walks are the first of six consecutive successful Presents with mesh and a minimum of 3000 draws. In P01 it is 92.287 s from the start of pacing, in R01 - 95.613 s, in N01 - 85.481 s. The full 100 s were taken using the same method from the 10th to the 110th second. Separately from the 60th second, the number of draws and the loading volume increased. Therefore, we also show the active segment up to 215 s. The character's actual position was not recorded. The start time of the last automatic S01 is determined by its route marker, another reference point.

| Manual walk and window, s | FPS | Frames >150ms/total | Sum >150 ms, s | p50 / p99, ms | Game CPU / GPU 3D, % | Textures, MiB |
|---|---:|---:|---:|---:|---:|---:|
| R01, 10–110, without prefetch | 12.02 | 91 / 1202 | 31.61 | 59.9 / 526.2 | 58.1 / 33.6 | 4436 |
| N01, 10–110, XMem file also disabled | 8.96 | 162 / 896 | 56.59 | 62.3 / 879.0 | 35.6 / 17.9 | 2450 |
| P01, 10–110 | 18.84 | 15 / 1884 | 5.38 | 50.9 / 142.6 | 66.1 / 51.2 | 1383 |
| P01, 60–160 | 15.50 | 26 / 1550 | 10.18 | 56.2 / 198.5 | 74.2 / 49.4 | 2858 |
| P01, 60–215 | 15.79 | 28 / 2447 | 10.98 | 57.5 / 171.8 | 76.0 / 50.8 | 4386 |

In the first 50 seconds of the general window, P01 ran at 21.9 FPS without heavy frames. During this period, 132 MiB of textures were loaded versus 1324 MiB in R01. For the second 50 s the difference is much less. R01 and P01 have 15.38 and 15.78 FPS, respectively, 22 and 15 heavy frames with a total duration of 5.46 and 5.38 seconds. Over the same 50 s, the `take` time per frame was 5.43 and 6.94 ms according to full reports. The increase on average over the first 100 s cannot be attributed to the switch. The P01 had higher available RAM in this window, with medians of 3823 and 1318 MiB.

**Comparison with the latest S01 run.** Both runs were evaluated over [60.75 s, 115 s). P01 achieved 15.91 FPS with 16 long frames totaling 5.72 s. S01 achieved 5.47 FPS with 70 long frames totaling 39.09 s. Average draws per frame were 6221 and 7320, and texture volumes were 1458 and 314 MiB. S01 used the HW-05 split plan and an automated route. This comparison therefore provides context for the subjective walking experience, without isolating the prefetch effect.

P01 for 60–215 s maintained focus in 301 measurements, all Presents were successful, there were no active PSOs in the slices. Mesh recorded in 2381 frames, 39 frames with zero draws. The increase in the skip counter was 375651. These indicators do not confirm the completeness of the visual scene. The volume of textures is a difference in counters; the time for the appearance of the required level of detail has not been established. The medians over 154 system samples are 2412 MiB of available RAM, 12321 MiB of dedicated and 2929 MiB of shared GPU memory. Minimum free RAM 1815 MiB.

## Where the GPU is left without commands

The counter `CARD_CLOCK_US` in `victory-gpu/src/host.rs` rests on the Victory queue fence. It estimates the time from detecting the completion of the last send to the next one. This is an estimate for a single queue with observer wake-up delay. The total occupancy of the video card cannot be determined using this counter. The table shows the weighted average milliseconds per frame for full reports, the boundaries of which were unambiguously restored. Times intersect. The “of them” column is the part of the empty queue time with the submitter thread running.

| P01, with | Frames | Frame | Queue empty | Of these, the sender works | Preparing copies | Update | The sender is waiting for the GPU |
|---|---:|---:|---:|---:|---:|---:|---:|
| 60–215 | 2412 | 63.55 | 29.12 | 17.22 | 9.09 | 9.45 | 2.08 |
| 65–80 | 153 | 91.20 | 56.39 | 36.71 | 19.03 | 20.03 | 2.52 |
| 90–105 | 277 | 52.22 | 21.45 | 13.84 | 7.06 | 8.25 | 1.50 |

The priority for a normal frame is to check whether the finished part of the list can be sent while the CPU prepares data for later instructions. Start with the boundaries of dependencies and the moment of the first reading of the updated data, use the existing refresh plan. Do not transfer via write to the same range, resource conflict, or mandatory wait. Measure queue emptyness, CPU cost per frame, number of sends, and result match. The empty queue time is not equal to the achievable speedup. If there is an increase in unnecessary sendings, texture delays, or the empty queue is not being reduced, abandon this division.

## Why are there any peaks left?

Of the 10.98 s of heavy intervals in the active window, 3.95 s intersected with long submits, 3.32 s with `send_take` or `refresh` on the sender. Another 7.03 s lie outside the registered long submits. Sections from 2 ms are taken into account, short operations, execution of other threads and waits outside these labels are not classified.

| End of frame from the appearance of the world, with | Frame, ms | In long submit, ms | In send_take, ms | In refresh, ms |
|---|---:|---:|---:|---:|
| 134.478 | 2244.2 | 23.2 | 0.0 | 0.0 |
| 73.202 | 1227.9 | 1175.7 | 0.0 | 1162.4 |
| 148.279 | 740.3 | 56.4 | 26.9 | 3.1 |
| 77.018 | 693.7 | 42.2 | 12.7 | 2.0 |
| 73.736 | 534.4 | 525.6 | 306.6 | 204.5 |

In nine full reporting periods within 60–215 s (135.08 s), Windows accepted 322.625 MiB of hints with 55415 MiB of direct copies. This is about 0.58% by volume. Of the 759029 samples, 33774 were missing and there were no additional pool requests. The tips really work. The small volume may be on particularly expensive pages; physical input is not measured by this counter. In 65–80 s there is not a single period that completely falls within the period; it is impossible to attach the number of clues to this peak.

## Reproduction and solution

[Frame parsing](../tools/hw06/walk.py) accepts a label, a run directory, a second samples file or a hyphen for an autorun, then pairs of boundaries. For the peak table use `60 215 --worst 6`. [Parsing queue](../tools/hw06/queue_meter.py) gets label, directory and bound pairs. Uses recovery of full reports for HW-03. Both scripts were executed on test rig. Checked frame boundaries, counters, lost tags, single sender, and QPC binding remainder for 60-215 s in P01 to 0.0006 ms. The units of all 12 P01 windows are replayed. External review compared series and limits.

P01 completed by owner signal, exit code 0. The installed game and saves have not been changed. Leave P as a candidate. To evaluate the preliminary reading, you need control A on the same EXE and a comparable section, then the reverse order. Compare loading volume, first heavy calls, available memory, scene composition and detail lag. The reasons for the peak at 2.24 s should be investigated separately.
