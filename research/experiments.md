# What has already been checked

Register of measurements December 5–7, 2026. [Map of branches, tools and paths V and P](inventory.md). The species ID `15632/B` denotes option B in `P/bench*-15632/`. From `12012`, take the catalog with the full date 20261205. For each pair, the original certificates are `result.json`, `env.json`, `route120.csv` or `route116.csv`, `pacing.csv`, where available - `route-gate.csv`, `frames.csv` and `runtime.log`.

Unless otherwise noted, the tables describe walking on test rig 2, Ryzen 5 5600, RX 9060 XT 16 GiB, 16 GiB RAM, Series S, without frame generation. For full walks below, FPS are recalculated from CSV. `pacing_s` of the route line `start` is subtracted from `elapsed_s`. The number of intervals ending in [60.75 s, 115 s) is divided by 54.25 s. The arrow indicates chronological order. The first launch in a pair does not guarantee a cold Windows cache. The Present number does not confirm the uniqueness of the frames or the accuracy of the image.

## SH-01 · launcher shader preparation

December 7, 2026. Source inspection found that the launcher used `warm --used --jobs 6`, omitted the P01 `VICTORY_PORT_CBV` cache-key setting, and never called the existing `shaders` command. These are implementation findings. They do not measure their contribution to the owner's gameplay stutters.

P01.1 passes the selected launch environment to both compilation stages, scans the game sources using all available logical CPUs, and warms all recorded pipelines with early pipelines first. It checks free memory before selecting concurrent pipeline processes. The reserve and per-process budgets are estimates. Warnings retain incomplete coverage and refusal counts. Launch is disabled until preparation and pipe draining finish. Closing cancels and waits.

Alternative explanations include new runtime states, incomplete source scanning, host-pipeline object creation on a driver cache hit, or driver cache eviction. Refutation requires an A/A baseline and matched cold/warm runs with the same profile, route, cache snapshot, visuals and driver, comparing actual translation misses, PSO time and native p99. No performance verdict is assigned.

The owner requested a fast stand check. An isolated Windows copy passed `--check-p01`, scanned 335 files with zero walk, metadata or read errors, and warmed three recorded pipelines in 3 seconds. The run did not launch the game or use the installed copy. No full automated suite, gameplay route or FPS measurement was performed. The launcher was cross-built for Windows x64 with .NET 8. Runtime and native DLLs are preserved from the original release. Windows interaction beyond the smoke check and the gameplay effect remain unverified.


## HW-07 Ready group earlier than normal border

[Four launches of ](../benchmarks/hw07.md) on one EXE `D937F4909CEC` with preliminary reading. A1 → B1 gave 15.87 → 15.10 FPS and 20 → 37 heavy frames. B2 → A2 gave 14.65 → 12.18 FPS and 38 → 49 heavy frames. The volume of textures and the pressure on memory differ. We do not include the new mode in P01. [Units](../benchmarks/hw07.csv).

## HW-06 P01 manual comparison with preliminary reading

December 7, test rig 2. [Manual walk and analysis of two peaks](../benchmarks/hw06-game.md), [frames](../benchmarks/hw06-game.csv), [queue](../benchmarks/hw06-queue.csv). `f471b9d`, EXE `8B01FAAF5609`, P only. R01 settings plus two new flags. The 10-110 s window gives 18.84 FPS and 15 long intervals versus 12.02 and 91 in R01. The first 50 s vary significantly in texture. In 60–110 with 15.78 and 15.38 FPS, heavy frames took 5.38 and 5.46 seconds, respectively. The last automatic S01 was distinguished by its route and experimental branch.

At 60–215 s, P01 recorded 2447 frames and 28 intervals longer than 150 ms. Accepted hints correspond to 0.58% of straight bytes in full periods. At 65–80 s, out of 91.2 ms, on average per frame, the Victory queue is empty for 56.4 ms, of which 36.7 ms is while the sender is running. In a frame 1.23 seconds long, refresh took almost all the time. In a 2.24 s frame, only 23 ms of long submits were recorded. Parsing has been independently verified. Manual exit by owner signal, code 0, recording stopped. The flag's effect requires a benchmark comparison on the same EXE.

## HW-06 selective pre-read and additional threads

December 7, test rig 2 without game. Branch `codex/direct-read-ahead`, `f471b9d` from `7952976`. [Method and limitations](../benchmarks/hw06.md), [measurements by series](../benchmarks/hw06.csv). Eight APBX and XBPA processes, 576 measurements after warm-up. Passed the UPLOAD, zero replay and subsequent pass access checks. In the first 16 MiB reading, median A/P/B/X were 13.41/7.84/7.99/7.53 ms. On the heated half, P is ahead in both orders. When warmed up through another mapping, all modifications are more expensive, X has a loss of 0.79 ms. Rare delays depend on the series; four exceedances of 30 ms in the control on the first reading occurred in A2.

A separate diagnostic EXE `8B01FAAF5609` is built and tested via config. Acceptance based on FPS, textures and heavy frames was not carried out. Aggregates and code were reviewed independently. For the first game comparison, select P after repeatable control, if there is enough CPU reserve, check X. Leave both options disabled.

## HW-05 · separate reading of buffer sections in Victory

December 7, test rig 2. Thread `codex/sparse-refresh`, `6d5acd3` from `7952976`. [Full report](../benchmarks/hw05.md) · [ABBA](../benchmarks/hw05.csv) · [Game](../benchmarks/hw05-game.csv) · [Intersections QPC](../benchmarks/hw05-spans.csv). In 336 measurements on a single EXE, the median of the first cold request decreased from 14.01–14.63 to 4.57–4.70 ms. When immediately accessing the remaining 12 MiB, the total median increased in both pairs. New tests and byte verification passed, two previous crashes of the host group were reproduced on the original version. The order and aggregates were verified independently.

Game EXE `7D619F52744E`. C01, control at 327 frames, 6.03 FPS. With 377.81 MiB of gaps covered, dirty reached 1.45 MiB. C02 missed the start of the route 215 s. S01, separate function check with 244 s start tolerance, 297 frames, 5.47 FPS. The intersection with dirty is zero. The composition of frames and the volume of loading vary. A/A failed, acceleration estimate is not valid. Inside frames longer than 150 ms, outside the marked submit from 2 ms there were 25.49 and 27.24 s. The profile remains the same. All three games ended with code 0, the tracing system was not turned on. C and D checked, test rig released.

## HW-04 · checkpoint 6, preparing copies and updating buffers

December 7, test rig 2. [Method and data](../benchmarks/hw04.md) · [Test](../tools/hw04/hw04.rs) · [Analysis of archives](../tools/hw04/walk.py). Five files of revision `7952976` were verified. Standard Victory functions with test buffers, real D3D12 UPLOAD and synthetic data. One operator, shared lock and C/D mutex. The game didn't start. In R01, from the fast to the slow window, the increase in preparation of copies and updates was 29.78 ms/frame, including 14.97 ms in take and 12.34 ms in refresh. In N01, the collection of changes and the recording of commands are additionally noticeable.

Series A01/B01, 1008 measurements. 16 MiB direct preparation time increased from 1.21–1.22 to 14.01–14.28 ms when moving from warm to cold pages. In T01/T02, almost all of the recorded waits for the leading thread on the cold 16 MiB coincided with the HardFault of the process. For a 4 MiB query with gaps, the direct split path reduced p95 from 14.86–15.20 to 4.82–4.86 ms. In G01/G02, when requesting gaps immediately, the total median deteriorated by 1.21–1.50 ms. Changing the number of threads and reading hint did not give a universal gain on p95. We need the frequency of excess copying in a real game. Four analysis tests were completed, the results of the main and additional series were verified independently. Raw system traces and exports have been deleted, the test rig has been released.

## HW-03 · checkpoint 5, waiting for sender

December 7, test rig 2. [Method, map of expectations and limitations](../benchmarks/hw03.md) · [175 summaries](../benchmarks/hw03.csv) · [Calculation](../tools/audit_gpu_waits.py). Archives R01 and N01 on `7952976`. One statement, shared lock and C/D mutex, no game launch. Full R01 reports received 199 completed data return waits in 1178 frames, 2.64 ms/frame. In N01 - 142 for 878, 2.14 ms/frame. All keys indicate that the temporary buffer is full after a plan failure in copy order. The first marked Fill is not associated with a specific rejected pair. There is no confirmed safe removal.

In the slow sections R01 and N01, the total sender waiting time per frame is less than in the fast sections, 1.29 versus 3.48 ms and 0.64 versus 3.54 ms. Both entries show the opposite pattern for preparing copies and updating buffers. In R01, 2121 ms and 158 ms of waits for reading XMem pages on subsamples with the scene filter are collected on coincident boundaries. Removing synchronization as a way to eliminate major drawdowns was rejected. The re-calculation was confirmed by independent reconciliation and four tests. A connection is needed between the producer and the first consumer of the value to select changes to Fill.

## HW-02 · cost of copies and volumes of R01

December 7, test rig 2, without starting the game. [Protocol and next checks](../benchmarks/hw02.md) · [Units](../benchmarks/hw02.csv). One statement, lock and mutex C/D, isolated directory `hw02-20261207`. L01/L02 compared local copies up to 256 MiB and separate queue labels. B01 is rejected due to the accuracy of the 4 KiB CPU hot copy timer. After normalizing for small copies of B02/B03, 17.06–17.11 ms per circle was confirmed with 64 MiB in each direction and dependency through the fence. Of the 1202 R01 intervals, only in one the sum of texture counter increments reached 64 MiB. P01/P02 at 16 MiB showed 1.915–1.922 ms for one region and 1.933 ms for 256 neighboring regions on COPY with a common expectation. A global change of queues or repacking of adjacent regions is not justified. Bytes and aggregates are checked, output boundaries are independently revised. Fast mode HW-01 repeated successfully.

## HW-01 · loading without playing

December 6, test rig 2. On behalf of the owner, exchange delays, page counting prices, and competition with GPUs were checked. [Method, review all 22 sentences and repeat](../benchmarks/hw01.md) · [Units F04 and R04](../benchmarks/hw01.csv). Test tree `hw01-20261206`, game layout from `7952976`. One statement, common lock and C/D mutex, synthetic inputs, no game or system traces.

We compared the CPU and two GPU paths to the finished texture and checked the bytes by reverse reading. Each final run contains 156 series, 7526 measurements. At 16 MiB with zlib unpacking on the CPU, the direct compute branch saves 0.57–0.65 ms; at 4 MiB the gain is not reproduced. Separate issuance and waiting for 64 lists of 64 KiB each took 4.38–5.50 ms, a package with 64 regions took 0.374–0.375 ms. The presence of such separate expectations in the game is not established. Complete replacement of subsystems is not justified. The time for a short check after assembly is 0.86-0.88 s, with assembly via a local launcher - 3.35 s. The method and limitations were independently verified. Test rig released.

## MEM-07 · disabling XMem files

On behalf of the owner, `VICTORY_FILE_PHYSICAL` was turned off in test rig 2 in a separate copy of N01. Control - previous [manual R01](#r01-repeat-with-recording-on-d). Assembly `7952976`, EXE `512BAC49CC35`. After changing the paths of the test copies, out of 110 environmental parameters, only this flag differs. Verified library, five translation streams, Series S, 5048 compiled pipelines, warm-up and frame generation turned off. In both cases, a balanced diet. Before launch, 10524 and 11012 MiB of RAM are available in R01 and N01, respectively. The work profile has not changed.

All four N01 sections (220, 297, 185, 3977 MiB) contain `file_backed=false`. Victory temporary files are missing. In `victory-hle/src/modules/xmem.rs`, with this flag, a reserved Windows section is created with provision through system swapping. The XMem section and its mappings are preserved. The presence of system paging does not in itself prove reading from it in a specific frame.

[10, 110) are compared with the beginning of six consecutive Presents with mesh and at least 3000 draws. The beginning of the scene according to pacing is 95.613 s for R01 and 85.481 s for N01. Within 100 s, focus in all slices, all Presents are successful, the counter of active PSOs is zero. The number of frames is determined by the right boundaries. For a threshold strictly greater than 150 ms, the original pacing durations were used, since two intervals are lost based on the rounded time stamps in N01. System and process metrics are medians of 100 second samples. The transferred bytes are taken from the difference in texture loading counters.

| Indicator | R01 · 1 | N01 · 0 |
|---|---:|---:|
| FPS | 12.02 | 8.96 |
| Long shots / all | 91 / 1202 | 162 / 896 |
| Sum of durations of long frames, s | 31.61 | 56.59 |
| Median / p99, ms | 59.9 / 526.2 | 62.3 / 879.0 |
| Process CPU / GPU 3D, % | 58.0 / 33.6 | 35.6 / 17.9 |
| Available RAM, MiB | 1317.5 | 536 |
| Working set/private commit, MiB | 9385 / 22949 | 10441 / 22132 |
| Process GPU dedicated/shared memory, MiB | 12321.8 / 3501.9 | 12102.5 / 3082.8 |
| Average draws | 4098.7 | 4123.1 |
| Textures transferred, MiB | 4436.41 | 2450.15 |

In pre-selected windows [40, 60) s and [90, 110) s, the tempo is 6.95 → 4.75 and 16.45 → 17.55 FPS, respectively. The number of long frames is 28 → 40 and 5 → 6. In the second window N01 there are an average of 3227 draws versus 3754. Comparison with 6000–8999 draws within a total of 100 s gives in R01 31 long frames out of 174, in N01 63 out of 166. Average frame time 137.51 → 199.89 ms. On the same thread, the intersection of waits with HardFault in the marked copy and update buffer operations decreased from 21.14 to 13.46 ms per frame. All files were taken into account without transferring keys between runs.

System record N01 on D lasted 207.533 s. There were 23183696 switches, 11706311 wakeups and 209317 HardFaults recorded across the system. There are no losses or breaks on 12 logical CPUs. Owners of seven threads and 247 QPC anchors were verified, p99 deviation 0.746 ms. In a total hundred seconds, the send thread executed for 24.144 seconds and was blocked for 72.397 seconds. Of the latter, 12.505 s coincided with HardFault on this thread, 3.029 s coincided with reading in the guest mapping range. Wait code 37 took 58.808 seconds. Categories may overlap. In frame 58932 with a length of 1608 ms, code 37 accounts for 1523 ms, and all page reads on the thread account for 55 ms. It is not yet possible to determine the reason by the wait code.

**Output.** The result does not support disabling the native file for the sake of smoothness. The causal effect is not isolated from the manual route, run order, available RAM, and loading differences. The time until parts appear is not measured. Outside the general window in N01 there were three intervals with active PSO. The owner gave the end signal, the exit was confirmed with code 0. After checking 1120 selected intervals, the ETL and full CSV with a total length of 1352209793 bytes were removed. On test rig 2 there were `victory-submit-20261206/N01-v-R01.json`, sections `R01-mem08-snapshots` and `N01-mem08-snapshots`, as well as `selected`, `frames-selected`, `extra`, `compare` in `upload-qa-20261206T192044403Z-15320`. Raw ETL cannot be re-exported.

## MEM-06 · expectations file

**D01.** For the send thread in 129 intervals over 150 ms, one key accounted for 6267.402 out of 6390.147 ms (98.08%) of HardFault blocking intersections within the measured copy preparation and refresh operations. The total duration of these frames is 32.756 s. When checking eight keys, no named events were found in the original system trace. Regardless of frame selection, all 6393 events of this key on seven TID tags fell into the guest physical memory mapping area. Maximum read end 3969.5 MiB. Of the four successful XMem file sections (220, 297, 185 and 3977 MiB), only the last one accommodates such an offset. The NTFS log verified the creation and deletion of `victory-physical-21248-3.bin` by checking the parent directory ID. The name for key D01 was recovered with high confidence based on a set of characteristics.

**F01.** Same EXE `512BAC49CC35`, separate manual copy. To test alternatives (swap file, archive, image), names and events of Windows file operations were added. Within one record, a key with 11421 events on seven TIDs has the creation of `victory-physical-11952-3.bin` before the first read and the same inventory name after the last. Old deletion of another file precedes creation. There is no renaming or substitution within the interval. There were 280784 read associations received through FileObject. The swap file has a separate key. All 11421 addresses fall into the guest mapping area, with a maximum read end of 3976.95 MiB. Six independent samples of GetMappedFileName yielded 3119 unique addresses with no inconsistencies. Numeric keys were not matched between runs.

From `victory-hle/src/modules/xmem.rs` to `7952976` the path goes through `XMemAllocatePhysicalPages` and `create_physical_section`. With `VICTORY_FILE_PHYSICAL=1`, a temporary file is created for game memory pages. The suffix is ​​highlighted before opening. Alone it does not determine size. Which part of the data belongs to textures, what was the source or destination, and why the page was not in RAM cannot be determined by name.

There is no ETW loss in F01, but only 23 intervals were in focus in the usable portion of the recording. Immediately after returning to the game, the merging of the route on C began. In the next 45 seconds, pacing yielded 3.4 FPS, 86 intervals over 150 ms, the median of available RAM was 361 MiB. There are no focus measurements in this window; the handler was waiting for WPR to complete. The launch ended with code `0xC000013A`, status `invalid`. Used for identification purposes only. The contribution of the diagnosis itself to deterioration has not been measured separately.

**Owner-mandated cleanup.** After checking the compact uploads, two ETLs and two expanded CSVs were removed from D01 and F01. From five completed copies of A01, A02, M01, D01, F01, 24020 duplicate shader cache entries and ten copies of binary caches were removed. Selected common relative names with the same size, no references, checking directories and process terminations. A total of 5659.27 MiB of files. What remains are the original engine logs, summaries `D01-strict2`, `mem06post01`, selections `inspect01`, `fmaps01` and NTFS check `ntfs01` in `cpu03-submit-20261206`. Full replay of legacy ETL exports is no longer available. At launch, R01 has 26728 MiB free on C and about 97.7 GiB on a separate SSD D.

### R01 repeat with recording on D

Test rig 2, manual control, `7952976`, EXE `512BAC49CC35`, game conditions and input caches as in D01. An active balanced power supply was tested before starting. Separate SSD D for time and final traces, lightweight D01 profile without full file I/O. WPR launched at the first dense frames. The ETL merge started after the process was completed. Measured 140.148 s, 16055849 switchovers, 8163680 wakeups and 156858 HardFaults on the system. There are no losses or disruptions. Seven TID owners verified, 182 QPC reference points, p99 deviation 0.455 ms. Of the 1270 total intervals, 711 passed the filter of focus, mesh, present, zero PSO and a minimum of 3000 draws. Of these, 95 are longer than 150 ms.

Comparison of two segments of one walk. Counting from 95.613 with pacing, the first six in a row Present with mesh and a minimum of 3000 draws. FPS and the number of long frames are calculated at all intervals at the end of the frame. Process load, GPU 3D and available RAM - median of 20 slices in each window. In both areas the game window is in focus. The volume is taken based on the increment of `tex_upload_bytes_total`, the delay in the appearance of parts was not measured.

| Segment, with | FPS | >150ms | CPU/GPU 3D | Available RAM, MiB | Texture downloads, MiB | HardFault of XMem key on sender | Waiting for XMem in copies and refresh, ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| [40, 60) | 6.95 | 28 of 139 | 35.8 / 17.8% | 503 | 512 | 410 | 2252 |
| [90, 110) | 16.45 | 5 of 329 | 69.2 / 40.7% | 1369 | 1225 | 10 | 169 |

The average number of draws in the common windows is different, 5587 and 3754. For 6000–8999 draws, 38 and 54 intervals are obtained, with an average of 7560 and 7482 draws. The number of long frames in this slice is 16 and 1. The time at which the wait intersects with reading pages of the allocated section in the measured operations averages 30.38 and 0.82 ms per frame. The average duration of the frames themselves is 275.33 and 77.97 ms. The difference in forward expectancy explains part of the gap. Moving the entry to D did not eliminate the drawdown. The run does not isolate the effects of cleaning, changing disks, or warming up.

For all 95 long frames with a filter, out of 7531.935 ms of intersection, one key accounted for 7057.515 ms (93.70%). In R01, the name for it was restored according to the same criteria as in D01. All 6436 events on seven TIDs in the guest mapping area, end of read up to 3973.85 MiB. Three GetMappedFileName samples at 2551 unique addresses point to `victory-physical-21072-3.bin` of size 3977 MiB. 300 address observations out of 6436 matched. The direct connection between the key and the name in ETW is established only in F01.

In frame 33263 of 1313 ms, the send thread waited about 1202 ms to read this section. In frame 33511 out of 1873 ms, it accounted for 61 ms. Another 1761 ms is spent waiting with code 37, in frame 33165 the same as 1547 out of 1617 ms. In ReadyThread unloading, the ID of the awakened thread is −1. We need separate data about what kind of work the sender was expecting. Indirect memory influence through other threads remains possible.

At 22:11:24 local time, the operator requested to close the test copy. `close_requested=true`, `manual-complete`, code 0. For this launch, there are no matches in the application log for events 1000, 1001, 1002. Test rig is free. Summaries `selected`, `frames-selected`, `windows`, `extra`, `wake`, `interval-40`, `interval-90` are stored in `victory-submit-20261206/upload-qa-20261206T190734053Z-20608`. After verification, the ETL and full CSV with a total length of 938949377 bytes were removed. The full export cannot be repeated.

## CPU-03 · preparing copies and updating buffers

After manual M01, the owner allowed me to check these two stages on test rig 2. A separate branch `codex/submit-stalls` from `c654066`. The texture work queue is initial. The question is why the time inside the submission has increased. Alternatives include CPU computation, worker waits, memory, ready thread preemption, and pauses outside of the dispatch itself.

Periodic M01 summaries do not contain TIDs or individual transaction boundaries. Detailed timeline changes the pace. In the diagnostics assembly with `VICTORY_SUBMIT_PROBE=1`, QPC and TID operations from 2 ms, the connection of the wide group with its tasks, as well as reference pairs of QPC and pacing time once per second are recorded. There is a price for reading hours, queuing up to 4096 events, and a separate output stream. When switching off, the mode check remains; without diagnostics, empty functions are used. The counter is intended for this test; do not transfer it to the working assembly. Windows recording is time limited, no stacks. It augments the markers with CSwitch, ReadyThread and HardFault events. A direct comparison of speed with M01 is not applicable.

On test rig 2 in MSVC diag, two label tests passed. In the `host::` group, the branch and the clean base had 121 successful tests, 18 missed tests, and two failures. In `views_off_their_elements_get_a_copy_of_their_bytes` a width of 4096 was obtained instead of 256, in `only_what_differs_goes_up` two adjacent ranges were obtained instead of one with the same coverage. Tests and behavior were not changed for the bypass. A short test of the `smoke02` record without playing gave 70506 switches across 12 logical CPUs, without losses or out of sequence.

### D01 · manual entry December 6

Branch `7952976`, package before commit `c654066+cpu03-A1E0DC020A83`, EXE `512BAC49CC35`, Series S RAW350, five translators, Phase 2 and FG disabled. 11 xtask tests passed, materials policy checked 333 files. Only diagnostic marks on top of the previous profile are turned on, library loading and warming up of 5048 are checked. Manual control. Sources for test rig 2 - `upload-qa-20261206T184036987Z-18004`, subdirectory `submit-etw`, final recalculation `cpu03-submit-20261206/strict2.py D01` and `D01-strict2.txt`. Preliminary `joined.json` includes one incomplete interval at the start; use strict recalculation for results. Power status was not separately checked during recording.

In 150.098 ETW, 14727591 switches, 7522555 wakeups, and 96400 HardFault events were collected across the system. All 12 logical CPUs, no losses or sequence breaks detected. For seven TID tags, ownership and absence of change of ownership were verified. Engine and Windows events are mapped over QPC 10 MHz. The pacing offset is taken at the median of 265 anchors, p99 deviation 2.41 ms. CSV times are rounded to the nearest millisecond. Durations, sequence, draws and successful Presents are checked, there are no active PSOs. Of the 2064 fully nested intervals, 1636 have mesh, focus in slices, and at least 3000 draws.

For each sender operation from 2 ms on one TID, four intervals are crossed - operation boundaries, frame, waiting from CSwitch in the Wait to ReadyThread state, and reading the page by HardFault from start to completion. Preemption of a finished thread is counted separately. The nested stages are combined in time; employees are not included in the sender’s amount. Lines with a draws limit are included in the general ones.

| Intervals | Number | Total duration, s | Copies and refresh, with | Of these, waiting, with | Including HardFault, with | With intersection ≥20 / ≥100 ms |
|---|---:|---:|---:|---:|---:|---:|
| >150ms | 129 | 32.756 | 11.542 | 10.767 | 6.390 | 59 / 22 |
| 40–<100 ms | 1299 | 80.581 | 9.056 | 5.016 | 2.220 | 37 / 0 |
| >150 ms, 6000–8999 draws | 49 | 12.690 | 4.349 | 4.082 | 2.921 | 20 / 11 |
| 40–<100ms, 6000–8999 draws | 589 | 35.948 | 3.542 | 1.895 | 0.709 | 11 / 0 |

In the pacing interval [177.836, 207.836) s, 8.03 FPS and 69 frames longer than 150 ms were obtained. Median CPU load of the process is 45.8%, GPU 3D 28.2%, available RAM 806 MiB. Of the 191 `send::take` calls that completely fell into the window from 2 ms, a total of 4.887 s, of which 0.135 s of execution, 4.721 s of waiting and 0.031 s of readiness without a CPU. Locks with HardFault took 3.418 s. 300 refresh operations out of 4.051 with the same method allocated 1.470 s. Operation times less than 2 ms were not evaluated.

Frame 51871 lasted 942.846 ms, the sender was blocked from reading pages in these 846.002 ms stages. In one refresh packet of 492.77 ms, its intersection with HardFault was about 426 ms. The last marked worker completed 0.009 ms before the end of the group and was also waiting to be read. It is impossible to sum up their delays. In frame 51864 of length 798.779 ms, the intersection is zero. In 42 of the 129 long frames, the measured copies and refresh cover less than 20 ms.

**Conclusion.** Reading pages missing from RAM blocks the sender in terms of drawdowns. 6.267 out of 6.390 s occurred with one non-zero FileKey. The re-export matched byte by byte. There are no names for eight keys in the D01 route itself. Additional verification is described in [MEM-06](#mem-06--expectations-file). `send::take` has multiple sources and a destination area. In the next experiment, associate the event address with the current copy range and selection type. Separately check the intervals before issuing commands. This is one diagnostic walk, scene parity, the reason for the FPS ceiling and the benefit of eliminating expectations are not proven. The game closed normally with code 0. Data collection is completed, the test rig is free.

## IO-02 texture planner

The owner chose the first hypothesis and allowed test rig 2. Separate branch `codex/texture-scheduler` from `c654066`, RAW350, five translators, FG and Phase 2 disabled. [Test #6](../benchmarks/README.md) gave 15.69 FPS and 15 intervals greater than 150 ms per walk. No. 30 of the same version has 15.69 FPS and 17 intervals. These are the best simultaneous results in the matched six. The number of renderings varies; a separate FPS peak of another version does not confirm its smoothness advantages.

The selection of textures in `descriptor/host.rs`, `descriptor/host/texture_schedule.rs` and `draw.rs` inside `victory-gpu/src` is changing. Assumption - repeated traversal of all slots and sorting interferes with the preparation of new textures. The alternatives are page evictions, translator delays, and expensive single downloads. Mode `VICTORY_TEXTURE_SCHEDULER=indexed` reproduces the control procedure. In `events`, two of the three positions in competition are given to new records and notifications. The readiness of physical memory based on one notification is unknown. Recheck deadlines and budgets remain the same. Mandatory passes, table reads, and version change rules are preserved. In the absence of a switch, the initial selection works.

After a soft stop, tasks, session, lock and mutex were checked. The interfering application `larp` occupied 96% of the 3D engine; after it was closed, remote access remained. The warm-up file, which was missing during the first preparation, was restored from backup storage in a separate folder, 554212 bytes, SHA-256 matched. Original producer's inspections and copies have been retained. Launch A01 at 21:10:46 Moscow time lost focus at 62.980 s. Regular closure requested, code 0, status invalid, not included in calculation. The copy of the script only added the name of the focus owner to the error after it was detected.

First assembly. On MSVC x64 diag with diagnostics, three index tests passed, from the texture group 41 passed, 5 were skipped. An independent review found two extreme cases. When frames are missed, the order now changes by output on each heap. The mandatory pass maintains the original order even when BAKE_EXACT is turned off. A repeated check of the code did not reveal any blockers. The first build wrapper lost the Cargo exit code. Repeating with waiting for the process returned 0, exports and Agility 620 were checked, a separate EXE `670335C3E327` to `io02-scheduler-20261206/package02`.

Microtest `micro01` on test rig 2 compares the original queue methods without D3D, contention and system clock. Four repetitions in forward and reverse order, 20 warm-up cycles and 101 measured. On 30000 slots with an initial deadline for everyone, 72 notifications and up to 1800 re-arrangements per pass, the median of the full cycle is 0.709 ms in control, 0.540 in indexed, 0.537 in events. On 3000 slots with a maximum of 1400 re-sets, 0.059, 0.180 and 0.181 ms, respectively. The difference depends on the number of updates and the size of the queue. This test does not show winning the game.

In `micro02` with 7000 slots in three load modes, the full cycle medians in ms were 0.199 / 0.207 / 0.194 in the control and 0.256 / 0.344 / 0.383 in `events`. For 12000 slots, 0.339 and 0.359 ms were obtained. The speedup of one selection is sometimes lost in maintaining the index. The verified sources `c13a8f2` matched the three assembly files byte byte. 11 xtask tests passed, materials policy checked 333 files.

### Hand Walk M01 · December 6

A02 on the control lost focus again after 62.865 s, the owner of the window at the time of the test was the Windows Window Manager. Normal close requested, code 0. Both automatic starts are excluded. At the request of the owner of M01 on `events`, I went through it manually, without simulating input and closing when changing focus. Source on test rig 2 - `upload-qa-20261206T182210384Z-2088`. Summary with hashes of ten inputs - `io02-scheduler-20261206/M01-analysis.json`, SHA-256 starts with `e68da97f1fa33de4`. The launcher specified the package revision before the commit, EXE `670335C3E327`. The mode is confirmed by env and runtime. The last known power supply was from a generator; the source was not tested separately during the walk.

Zero is the first of six consecutive successful Presents with mesh and at least 3000 draws, 112.396 s pacing, around 21:24:24 Moscow time. The exact moment the movement began is unknown. The windows are half open at the end of the frame. The common plot of the two CSVs is checked for numbers, times, durations and draws. Outside the selected 105 s at the end of gate there are another 23 lines without a pair in pacing. There are no unsuccessful Presents or active PSOs in all selected windows; focus was observed during each survey. Windows data is compared by pacing creation time and mid-second measurements. CPU is the process's share of the entire machine, 3D is the process engine, both columns give medians. Holding the `VICTORY_CARD_AWAKE=1` frequency makes Compute 0 an unusable render load metric. The survey is additional; the cost of observing the game was not measured separately.

| Seconds | Present | FPS | p50 / p99, ms | >150 ms, pcs. /s | CPU/3D, % | Textures, MiB | Draws/Present | With mesh |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 0–105 | 1357 | 12.92 | 56.4 / 497.9 | 102 / 31.31 | 68.2 / 42.8 | 2694.27 | 5719 | 1301 |
| 25–45 | 122 | 6.10 | 79.7 / 695.9 | 38 / 14.33 | 27.4 / 12.9 | 255.38 | 6570 | 117 |
| 40–45 | 18 | 3.60 | 189.4 / 695.9 | 11 / 4.57 | 15.8 / 11.4 | 57.79 | 5114 | 16 |
| 50–55 | 78 | 15.60 | 62.6 / 142.4 | 0 / 0 | 69.3 / 46.1 | 165.19 | 5301 | 71 |
| 50–85 | 505 | 14.43 | 61.4 / 257.2 | 20 / 4.92 | 74.2 / 46.0 | 1503.07 | 5764 | 481 |
| 85–105 | 382 | 19.10 | 51.0 / 77.3 | 1 / 0.16 | 74.8 / 54.8 | 154.69 | 5924 | 382 |

Sub-windows are selected after browsing. Maximum for 105 s - 1097 ms, 1% low - 1.45 FPS. The counter for running out of space for textures has not increased. The last summary was delayed twice due to lack of pages displayed (`flip_unmap_req`), both increases later than the heaviest section. Visibility of a specific mip and wait time for it were not measured.

In windows 40–45 and 50–55 s, the median of three and five periodic reports `CARD_CLOCK` gave 368.6 and 31.0 ms without taking into account graphics work per frame. When the sender is working - 322.5 and 19.2 ms, waiting for the card - 0.0 and 4.3 ms. In `victory-gpu/src/host.rs`, `SPLIT[4]` (preparing copies, including declaration of records, possible waiting and `card_before`) has 100.7 and 10.1 ms. `SPLIT[6]` (updates in lists) has 71.4 and 10.2 ms. In the last 20 seconds, the median of the frame is 51.0 ms; according to 19 reports, the median of the observed queue’s downtime is 21.1 ms, of which, according to a separate median, 12.9 when the sender is working. These are separate UTC reports and cannot be combined or assigned to one frame. Waiting for OS within a stage can be counted as work. This timer does not measure a separate COPY queue.

**Conclusion:** Prioritizing new notifications did not eliminate the drawdown. Enablement is rejected by default. There is no control manual pair, FPS comparison between versions is impossible. Load volume alone does not explain well the two selected drawdowns and recoveries. The next check when resuming is to correlate delayed dispatches with thread state, memory events, readiness of the last update worker, and copy dependencies. The scene and the moment of appearance of details should be assessed separately. The manual copy was closed by command with code 0, the task was completed, the shared lock and mutex were free.

## Control profile settings

| Test and source | Observation | Decision and condition of revision |
|---|---|---|
| DirectStorage, temporary memory. `15632`, `12012` | 256 → 32 MiB gives 5.14 → 13.01 FPS. In reverse order, 32 → 256 gives 12.92 → 5.44. One EXE hash for four options. | Save an effective 32 MiB for this profile. Environment B states `VICTORY_DSTORAGE_STAGING_MB=0` for the game limit. Reconsider if queue or memory consumption changes. The reason for the win has not yet been identified. |
| Phase 2 profiler on `c654066`. `11472`, `13668` | Full → Off gives 8.31 → 12.15. Off → Full gives 13.01 → 10.18. For Off in the repeat, p99 was 244 ms versus 486 ms. | In the final measurement, disable deep diagnostics. The impact of the entire package has been tested. To evaluate the price separately CSV requires a third configuration. |
| Shader constants with PLACE=0. `15528`, `14352` | Legacy → raw gives 10.56 → 14.40. Raw → legacy gives 16.31 → 14.73. `PORT_CBV` and `STAGE3_INPLACE_TABLES` were changed at the same time. | Save combination raw. The contribution of one switch is not set. When changing the ABI, check the values ​​on the GPU and command omissions. |
| Rechecking textures. `14668`, `4496`, `14080` | 0 → 350 ms gives 15.19 → 15.69 and 12.37 → 15.69. In reverse order, 350 → 0 gives 12.18 → 14.34. At 71–76 s, 350 ms had 10, 4, 4 pauses longer than 150 ms versus 0, 2, 2. | 350 ms - control setting. A stable FPS gain has not been established. Compare the time it takes for the desired level of textures to appear with the same camera. |

You cannot add increments from different rows. For example, the Phase 2 trial was conducted with the previous ABI. The effect of the profiler on the current raw 350 may vary.

## What not to transfer to the game assembly according to this data

| Test and source | What was measured | Why withdrawal is limited and when to repeat |
|---|---|---|
| DirectStorage streams. `16056` | 12 → 8 threads gave 11.67 → 10.23 FPS. The average issuance wait for `dstorage-workers-120.json` increased from 34.85 to 74.84 ms. | One pair, the number and volume of requests varied. Leave it at 12 until there is a comparison at equal load. |
| Direct CBV placement, `f40db4c`. `9836` | PLACE=0 → 1 gave 14.62 → 12.72 when reducing the number of fills on the CPU. Median draws increased from 5395 to 8010. | The mechanism change has been confirmed. Frame inference requires similar geometry and repetition in a different order. Three reads in `P/cbv-place-build/windows-readback-agility/readback.stdout.log` were examined separately. |
| Window size. `18512`, `984` | 4096 → 1024 KiB gave 6.14 → 13.77. Reverse 3.52 → 11.71. According to `window-grid-120.json`, the total size of living windows on a fine grid is higher in both orders. | The second process is faster every time. Leave 4096 KiB. Repetition is justified when changing the rules for holding and releasing windows. |
| Loading budget. `14028` | 16 → 6 ms gave 8.68 → 14.56 FPS. For `texture-repeat-comparison.json`, the median queue of mature requests increased from 870 to 2189 slots. | Cutting back on work now may delay texture reveal. Reverse pairing and loading quality control are needed. |
| Early removal of STAGING, `31849bd`. `15496`, `5920` | Off → on gave 13.75 → 15.21. Return 10.99 → 14.51. | The result changes sign. Repeat if there is a hold and wait duration for the same cleaning operations. |
| Built-in CBV on `31849bd`. `12628`, `17500` | B → C gave 8.52 → 16.22. C → B gave 9.03 → 15.98. In both B, the lock was removed earlier; in C, inline was additionally enabled. | Permutation changes the output. We need similar RAM and load, measuring the search price on a common boundary. |
| Release and assembly with diagnostic code, raw 350. `18624`, `5916` | Diag → Release gave 9.29 → 14.03. Back 13.24 → 14.54. | Distinguish between the presence of a diagnostic code and the inclusion of Phase 2. First, evaluate the repeatability of one EXE. |
| Fixing game pages, `8bc5b8f`. `7848`, `18732` | On → off gave 12.39 → 16.72. Back 9.40 → 15.02. | Repeat with fewer draws faster in each order. Check the eviction and return of game pages. |
| Early log check, `c208bd3`. `3620/journal-kept-ahead-analysis.json` | When alternating modes, 13.29 versus 13.38 FPS at full phases after clipping 1.05 s at the beginning and 0.05 s at the end. 10147 groups missed training in walking. | Group scoring does not measure gains over time. Test the site before sending on a repeatable sequence of records. |
| Translation streams. `13884/A`, `5624`, `18940` | Five streams gave 16.18 and 5.24 FPS, seven gave 15.96. A profile with five threads at 16.18 is closer to seven in terms of draws. | In `5624`, reassignment of cores is stopped until the first Set. The effect of a dedicated core has not been tested. Thread data in `P/day-throughput/stand2-day.md`, lines 67–87. |

## Dependencies and page faults

All directories below are located in `P/readiness-results/`, except for those explicitly indicated as `bench*`.

- **Repeat of the same EXE.** `12812/A,B` with ETW gave 6.78 and 14.05 FPS. In `first-repeat-raw350-join.json`, full intervals longer than 150 ms recorded approximately 1046 and 0.42 MiB of game DLL re-reads. Check the blocking duration of a particular thread and the frame position. The sum of bytes read does not measure latency.
- **Host code.** `faults-c654066-0927/retained-analysis.md` describes 0.818 seconds of stored events instead of the requested three seconds. Of the 521172 events, 519301 were transient page faults and 80 were hard page faults. You cannot count every event as a read from the drive. In `host-code-c2664ee-pair.csv`, pinning 3219 host pages gave 15.06 FPS versus 13.40 without it. According to CSV of walking, p50 increased from 52.9 to 54.4 ms, the total time in intervals over 150 ms decreased from 15.33 to 9.46 s. Available memory, texture size, order, and working set policy varied. We need a reverse pair and separate evaluation of quota and fixation. The experience with a detailed journal, which was cut short after it, should not be considered a continuation of the couple.
- **Direct commands.** In `thin-direct-5b20dac-0821/thin-direct-ab-summary.md`, after 103 seconds, draws and mesh almost disappeared. The reason is unknown, high FPS of the tail should be excluded. `472faa7` to `external-prefix-472faa7-0835/quick-analysis.md` have zero actual coverage.
- **Private prefix.** `d653ee2` has 513 waits registered in `external-prefix-d653ee2-static-pair/static-prefix-analysis.md` with a total duration of 19.963 seconds when the option is disabled and zero when enabled. For full On/Off report intervals they give 521/540, or 9.60/9.95 FPS. At the moment of the end of the interval in the original `external-prefix-on-d653ee2-0917` and `external-prefix-off-d653ee2-0922`, the result is 522/541, or 9.62/9.97. The first border crossing explains the difference. Frame acceleration has not been proven by any rule. Repetition requires the connection of expectation with a specific Present and comparable geometry.

## Failures and gaps that are important to preserve

- *XMem.* In `V/probes/victory-xmem-buffer-20261205/comparison.json`, B on `9abfae5` had 2865 requests, 0 opens, 0 reuses. Before measuring the import speed, confirm that the path worked and separate the reasons for failure.
- *UAV and Fill.* [Historical report RX 5700 XT](../victory/docs/PERF_STATE.md) and `V/probes/batch-place-20261205/comparison.json` show a decrease in new UAV from 6752 to 7 in A4/B at different scenes. The reduction in allocations is confirmed, the increase in FPS is not established. In the neighboring `fill-dependency-results.json` T1 failed, T2 stopped after OOM before phases, T3 was closed before measurements. Confirmation of execution on the GPU is required.
- *Input change.* In `P/pair-current/metrics-120.json`, to compare descriptor checks, the route correction in B must be taken into account. To repeat, confirm the same input and the number of affected checks. Observations on the old route should not be mixed with later pairs.
- *Selecting a memory source.* `13884/pagefile-arm-skipped.json` fixes skipping the option without file sections due to commit stock. In B, PLACE was actually switched; there was no full check of its operation. This is not a test of an alternative to XMem files.
- *PLACE and separate queue.* `11648/startup-only-evidence.json` fixes the stop in the menu. In `17756/place-upq-comparison.json` the pass is completed, but four states alternate in one process. The average 9.82 FPS applies to the entire pass. To infer one option, separate modes with a comparable scene are needed.
- *Prepared scripts.* Test plans found in `P/listed-writeback/` and `P/pso-speculative-cap/`. In the catalogs examined, `P/bench*` does not have a pair installed for these revisions. Before launching again, check external manifests. The presence of code, plan or local test in itself does not confirm the result in the test rig.

## Amendment to the selection of six control walks

In `P/day-throughput/victory-submit-throughput.md`, line 18, the value 6 ms is incorrectly assigned to #21. In `P/walk-comparison.csv`, lines 22–23, No. 21 - `14028/A`, No. 22 - `14028/B`. In the first `env.json` there is no parameter, [base value 16 ms](../victory/crates/victory-gpu/src/draw.rs#L3284). The second one is set to 6 ms. The same distribution is confirmed by `texture-repeat-comparison.json`. In the control set, leave No. 6, 9, 14, 19, **21**, 30. Each walk at 71–76 s has at least two pauses longer than 150 ms, 30 in total. The time after the start is repeated, the coincidence of the character’s position has not been proven.

## Local checks on December 6 after inventory

- **MEM-01.** [Map and addresses](memory-ownership.md) in one diagnostic session do not confirm the owner of any of the 82 bases of 64 MiB. Search for this journal is closed until the creator can be contacted. Observation logs do not prove ownership.
- **CPU-02 and MEM-02.** [Checking 66–81 with ](../benchmarks/README.md) on six original walks showed a difference between the number of pauses and the time in them. The average window is 71–76 with worse than both neighboring pauses in only two out of six cases. Abandon the assumption that a fixed second always defines one load. Next, compare the chains of events by ID within each launch.
- **CPU-02, diagnostic thread `26e36bb`.** [Five records and 60 intervals of ](readiness.md) yielded 523 and 1856 waits longer than 50 ms in files 190 and 205 and none in the other three. In the closest pair, the game intervals of 186 and 67 ms correspond to 67 and 65 ms between the host's Present. Until repeated observation with comparable work, do not change the issuance of commands for this sign.
- **Test rig 1, preparation without connection.** [Windows test plan](../benchmarks/stand1.md) includes 20 memory tests, 4 PE tests and an optional WARP. On Mac, the names and assembly are checked at level `cargo check`. Local libraries had 325 successes, 7 misses, and 4 native EXE format errors. This is the state before testing Windows, the results are shown below.
- **CPU-01, control `c654066`.** [Six walks and a separate profile CPU](refresh.md) gave a median early exit rate of 86.91% across 303 lines and 774 of 99469 process samples within the check. In 13 lines, the parallel counter exceeded the total counter. The cost of a successful pass in ms is unknown. In `a59cdca`, the cutting of direct readings is carried out behind a timer; there is no confirmed pair of runs. The filter is left unchanged. In [test riga 1](../benchmarks/stand1.md) set, 4 checks for relevance and repeated displays have been added. Before the first launch of Windows, the set included 24 memory tests, 4 PEs and an additional WARP.
- **MEM-03, control `c654066`.** [Area 4 MiB](buffer-lifetime.md) is visible in 53 of 56 reports. Across all six walks, the median across visible lines is 1.54 MB/frame. One address does not set the version. In a separate old experiment 18512 and 984 on a 4 MiB grid, the median overlaps were 424 and 426 MiB, on 1 MiB - 1905 and 1868 MiB. Leave 4 MiB. Eight isolated Rust checks passed. Two transmission failure risks have been moved to MEM-04. There was no access to test rigs and no modifications to the execution.

## Autonomous stage December 6

- **MEM-04, `c654066` → `c8073ce`.** [Parsing the source and completing copying ](upload-safety.md). For a non-empty plan without a snapshot, transmission of spoofed bytes is prohibited. Before issuing the list, it is permissible to continue on the graphic queue. An unknown termination after issuance requires stopping. Four checks with false refusals and a review of the source codes passed. Acceleration was not measured.
- **Test rig 1, control `c654066`.** GPU with WARP - 21 successes and one error, then separately HLE 3 out of 3 and PE 4 out of 4. The Series S profile test assumed 2816 MiB instead of the 2560 MiB specified in the control. No external requirement was found in the history for 2816. The wait in the candidate test was fixed, budgets were saved. The results are taken from the logs of child tests; the completion of the first SSH wrapper by timeout occurred after the tests were completed. The absence of test processes and the release of the general lock are verified.
- **Memory Inventory.** [Reconciliation of six walks](upload-safety.md) reproduces 21 memory slices and 62 summaries of free texture areas. The limit and traffic do not show how much memory the free slots of the two queues hold. It is impossible to estimate savings from the difference in the sizes of different pools.

- **Test rig 2 after power restoration.** Restart Windows at 14:00:58 UTC. The old PID is missing, the task is pending, there are no running test tasks, and there is no active QA mutex during inspection. `P/readiness-results/recovered-copystat-on-20261206-9aozmfnv` contains 17 files, 3760315 bytes. The first list differed in six files from the one received later. For the final copy, SHA-256 before and after transfer and hashes of local files were checked. In `result.json` there remains `running`, in route116 ​​only the header. Pacing covers 13079 intervals up to 40.049 s, gate - 13271 lines up to 43.249 s. The log included eight copystat groups and two individual messages `gpu memory heartbeat`. The last runtime recording accounts for 58.4 s after the start. The last memory group came at 42.7 s. In eight groups, the private commit grew from 6678 to 10491 MiB, the working set of the process from 4339 to 8076 MiB, the volume of live textures from 501 to 2910 MiB. Growth was observed when the stage was filled. Counters reflect different types of memory and may overlap. Separating by owner and checking for release requires a full session. Excluded from walk comparison.

- **Test rig 1, `c8073ce`.** There are 36 successful endings in the logs for full names. Of these, GPU and WARP - 29, HLE - 3, PE - 4. 334 files from the archive and the delivery fingerprint were checked. When SSH terminates, the exit of child processes and the release of the lock are additionally checked. [Composition and method](../benchmarks/stand1.md).
- **MEM-05, `c8073ce` → `6525f80`.** When a quota failure occurs, the pool retains the reason for the original 500 ms. If there is a temporary failure, the handler rolls back new level usage marks. The first review found an example of blocking a large request with free space for a small one. The corrected pass continues searching at a local failure, stops at a general deficit, and checks the budget again. The re-review accepted the implementation for testing. [Analysis of two requests](upload-safety.md).
- **Re-disabling test rig 2.** Operator stopped before A/A. For new runs, route 116c and separate directories on C were selected. On D there were 3209 MiB with a reserve of 3072 MiB, the previous isolated copy on C required about 665 MiB. The control package is stored in the external archive `P/upload-qa-20261206`. Resumption is determined by [status](../STATUS.md).

- **Test rig 1, `6525f80`.** 334 isolated copy files were verified. All 48 tests with full name verification completed successfully. Of these, 41 GPUs along with WARP, 3 HLE and 4 PE. Exit code 0. Checked for retry requests, next slot with incomplete free block, removing timestamps, and consumer-only failure notification. Error scripts use test data. [Checks Windows](../benchmarks/stand1.md).
- **MEM-05, local pool check.** `P/upload-pool-micro-20261206` stores the code extraction mechanism, results and hashes. For `c8073ce`, 2 out of 2 tests passed, for `6525f80` 3 out of 3. In three blocks of 64 MiB each, 8 MiB remained. If there was a 16 MiB failure, the new handler allowed the next 1 MiB request to occupy the ready space. A failure of 100 ms persisted for 600 ms for hits of 101, 200, and 599 ms. With a new failure of 600 ms, the deadline moved to 1100 ms. Signs of general deficiency and failure of excretion were checked. The old way was losing its reason on repeat. The GPU backup buffer was not created in the test.
- **Cost of successful issuance.** On Mac, the original methods `Ranges`, `Pool`, `Ripe` are used. Time, queue readiness, preparation mode and tracing are simulated. Rust 1.98.1, `--test -O`, predefined inputs and `black_box`. Five AB/BA cycles, per option ten runs of 20000 warm-up iterations and 300000 issuance, return and release measurements. The `c8073ce` has a median of 96.66 ns per cycle with a range of 96.22–97.86. `6525f80` has a median of 96.02 ns with a range of 95.44–99.53. The difference fits into the spread. Bypassing the entire queue, thread contention, Windows and GPU were not included in the measurement.

## Cleaning up old test materials

At a separate command from the owner, the cleaning covered C, D and E test rig 2. Confirmed outdated caches were deleted, without going through reparse. Active projects, Git and worktrees, games, Play, saves, current builds and original test data are protected. Raw logs, manifests, CSVs, traces, dumps, snapshots and archives are saved.

Removed two old trees `cache/shaders` from legacy CBV warm and warm-afce4bc, then one binary file of the old pipeline cache. A total of 88454 files, 4347371646 logical bytes, zero errors. The immediate increase in free space on D in two stages is about 4.55 GB. Differences from third-party disk modifications were not included in this result. A single pipeline file has one hard link.

The tested test roots C had 28 leaf nodes of the old cache/physical and five directories of the old builds, while E had 42 leaf nodes. The binary data caches were no longer there. 35 and 70 other files were saved, respectively. There are no individual old targets left in the tested source roots. The current design cache on E and the system driver caches are preserved.

There are 33720795136 bytes available for completion in C, 105281568768 in D, and 37610340352 in E. The `cleanup-audit-20261206/cleanup-close-20261206T171826133Z.json` log and file-by-file entries are located on C. The cleanup was completed with no game or assembly processes and with the lock released.

## FRAME-01 · how long does it take for a regular frame

A target of 30 native FPS gives about 33.33 ms per frame. Using three records of route 116 s on test rig 2, we separately checked whether it would be enough to eliminate frames longer than 150 ms. The walk window and selection at the end of the interval are saved. For the calculated scenario, in the sum of durations, each interval longer than 150 ms is replaced by 33.333 ms. The score is equal to the number of intervals divided by the resulting duration in seconds. The volume and order of work are recorded in a log.

| Launch | Measured, FPS | Median among frames up to 150 ms, ms | Longer than 33.333 ms | Estimated scenario, FPS |
|---|---:|---:|---:|---:|
| Control A1 | 14.51 | 59.06 | 774 of 787 | 16.29 |
| Control A2 | 11.00 | 54.23 | 579 of 597 | 17.80 |
| Candidate, launch check | 12.68 | 54.51 | 635 of 688 | 17.55 |

Report `upload-qa-analysis-aa-20261206/ordinary-frame-decomposition.json` is stored in C test rig 2, SHA-256 starts with `3e7f9ae41516`. In every run, more than 90% of intervals exceed budget. On these recordings, long pause correction alone is not enough to achieve 30 FPS. This is a calculation with a fixed sequence of frames. Changing the execution in the engine can also affect the following frames.

Next, you need to localize the delay to Present for ordinary frames with comparable work. Distinguish between late readiness of commands on the CPU, execution by the GPU and waiting for display. Large private commit and small RAM reserve remain isolated observations. The observer built into the former script runs WPR, uses a different frame file, and does not provide precise system sample boundaries. It was not used for this question.

### Linking a regular frame to GPU execution

On test rig 2, five saved captures of the readiness-0756 series with revision `26e36bb`, RAW350 were read again. The original analyzer verified eight pinned fingerprints. Each capture has from 234 to 313 GPU submission and the same amount of CPU Sent. No wastage, zero durations, or overflow of the 1024 submissions limit found.

Based on the control sources `c654066`, it is established that `dt_ms` measures the time between successful host Present returns with subsequent frame accounting. The title present marker may precede the host present. The span frame meter itself appears even if the display is unsuccessful, so it cannot be mistaken for pacing without verification.

For each of the five records, a single consistent alignment of meter with pacing was found. All adjacent intervals fell within the boundaries specified by the beginning and end of meter spans, with a rounding tolerance of 1 μs. Checked successful Present, draws and time in gate. Fences, timestamps and sent-by thread indexes uniquely linked GPU intervals to Sent. After excluding open boundaries, 55 intervals of 33.333–150 ms were selected from files 13, 14, 11, 2 and 15.

The times from the original result.json set the walking start to 07:59:35.285 UTC on December 6th. The first two captures completed before walking and yield 27 of the 55 selected intervals. Only 28 of the remaining three intervals are related to movement. The table below is for the entire original mixed sample. The output for walking requires a separate calculation. The original game was launched at 07:56:30.435 UTC, meter/GPU recalculation was saved at 17:30:24 UTC on the same day on test rig 2. Series `readiness-20261206T075613747Z-18372`.

| Magnitude | Median |
|---|---:|
| Interval between meter, ms | 61.834 |
| Pacing interval, ms | 61.685 |
| Combining GPU operation intervals, ms | 29.876 |
| GPU work share | 47.66% |
| Interval to late Sent, ms | 28.145 |
| The call itself host Present, ms | 0.102 |

The weighted GPU share over the selected intervals is 44.75%. CPU, GPU and Present overlap; you cannot add the medians to the frame duration. A significant part of the interval is not covered by the GPU execution taken into account, and host Present occupies a small part of it. The peer reviewer pointed out checking other queues, waiting to fence already submitted lists, linking a late send to the next Present, and waiting until DXGI. We also need output stability at the extreme permissible limits of meter. The next question is what CPU events immediately precede the required late dispatches. The transfer of numbers to control `c654066` requires an assessment of the impact of the diagnosis. The result `frame01-meter-gpu-join.json` is saved on test rig 2.

### Refinement of the walking sample

The time filter for already matched pacing strings has been fixed. From elapsed_s, 121.927175 is subtracted from the starting marker route116, then the window [60.75 s, 115 s) is selected. There are 28 regular frames left. Median pacing 67.151 ms, combining counted DIRECT work 32.916 ms, median share 48.67%, weighted share 46.02%. The interval to late Sent at the median is 30.778 ms. Host Present itself takes a median of 0.1032 ms, maximum 1.3972 ms. The 82.968 ms spike was before walking. The original method of adding began_route_s and JSON ts was rejected due to different origins.

For 59 intervals longer than 5 ms without DIRECT work taken into account, the total duration is 902.214 ms. Of these, 875.047 ms pass before Sent, 21.611 ms after Sent. These are different observation boundaries; their sum was not declared as a complete breakdown of the entire duration. After excluding nested spans, the sender's waits cover 429.487 ms, landing/spread 99.713 ms, work/spread 66.211 ms, submit/list steps 63.546 ms. The observed ready→dequeue overlaps 781.190 ms. All five workers are inside the translate-span for 749.984 ms, which includes blocking. These types of coverings overlap each other and do not fold.

Report `frame01-existing-20261206-win-inventory/frame01-walk-only-v2.json` saved on test rig 2 at 17:45:48 UTC. The original v1 has been saved. At the time of the soft stop, the last command `flow_shape.py` completed with code 0. Wake-flow was found, but not yet attached to the delay examples. From these data it is not yet possible to deduce the reason for all 54–59 ms of current control or prove the CPU-bound mode. New game checks were not performed after cleaning.

Code review determined that timestamp lists measure DIRECT queue. Individual COPY queues are not visible in this union. COPY waits via queue.Wait are placed before the initial GPU timestamp. Lack of DIRECT operation may involve waiting for data on another queue. Sent.ts is marked after CPU card_before and setting queue.Wait, before ExecuteCommandLists. Therefore, late CPU submission and late execution of already submitted work are checked separately.

## Two control walks on the generator

December 6, 2026, test rig 2, `c654066`, RAW350, route 116 s, same warm-up, 5048 finished pipelines each. Both games closed normally with code 0. On Windows, the source hashes, launch path and [full protocol A/A](../benchmarks/README.md). The source directories in C are `upload-qa-20261206T143742417Z-6548` and `upload-qa-20261206T144815079Z-14548`. Manifest and result in `upload-qa-analysis-aa-20261206` on test rig 2. SHA-256 of the report starts with `af83d12c540f`. In the first run, the intermediate reading trial ended more than 40 s before walking. Indirect influence on the loading state remains possible. In the second there were no intermediate readings.

| Indicator | First control | Second control |
|---|---:|---:|
| Beginning of the route according to the pacing scale, from | 178.764 | 135.654 |
| Walk Window Intervals | 787 | 597 |
| FPS | 14.51 | 11.00 |
| Frame median, ms | 59.35 | 55.33 |
| p99 frame, ms | 280.82 | 1001.88 |
| Maximum, ms | 879.01 | 1499.11 |
| Frames longer than 150 ms, pcs. | 23 | 54 |
| Their total duration, s | 6.65 | 22.54 |
| Average number of draws per frame | 8977 | 6775 |
| Texture download bytes | 1020185344 | 723801856 |
| The rest of the queue is at the end | 792 | 942 |
| Passages when there is not enough space on the map | 0 | 0 |
| Available RAM across three slices, MiB | 379–612 | 340–409 |
| Private commit on three slices, MiB | 21900–22332 | 21628–22304 |

The median in the second run is lower, long frames take significantly longer, and the amount of work varies. The same settings and input did not ensure load reproducibility. The difference cannot be attributed to memory or code changes for this pair. To assess the speed of the new variant, comparable control areas are needed.

### When the aisles diverge

On Windows, `aa-localization.json` and `aa-textures.json` are saved in the pair analysis directory. The durations in the table below are the intersections of long intervals with the indicated windows. The window cuts off frames at the boundaries, so the sum per walk is slightly different from the sum of the full durations above.

| Route Window | Long shots A1, with | Long shots A2, with | Draws on frame A1 | Draws on frame A2 |
|---|---:|---:|---:|---:|
| 66–71 s | 0.432 | 2.607 | 9612 | 9184 |
| 76–81 s | 0 | 4.955 | 9908 | 9794 |
| All Walking | 6.624 | 22.478 | 8977 | 6775 |

In the interval 76–81 s, 87 and 13 frames passed. In the second run, long intervals occupied almost the entire window. During walking, in two runs there were 2 and 13 frames longer than 500 ms, of which 0 and 6 were longer than a second. In A2, the first interval longer than a second began at 72.719 s and ended at 74.150 s. A significant drop in the number of draws per frame in A2 is visible later, after 85.75 s. The early delays could not be explained by a drop in this counter alone. The situation in the world and the composition of the work within draw based on these events are unknown.

Approximately at 58, before a series of delays in A1 and A2, 1381 and 969 MiB RAM are available, the temporary preparation pool occupies 128 and 192 MiB. About 73 with 490 and 376 MiB are available. There are no OOM errors, signs of device loss, or display resets in verified sources. `null_no_room`, `refused_no_room` and `null_stale` did not grow in both walks. To test the impact of preemption, we need time series of page reads, working set, CPU, and system commit margin. Time proximity in itself does not establish a connection.

## Functional launch of a candidate for test rig 2

December 6, `6525f80` from `codex/upload-reliability`, set MEM-04 and MEM-05. Before launch, an independent reviewer reviewed the original archive of 334 files. For 333 all the bytes were the same, for `launcher_ui.ps1` only the line translation was different. Both QA packages have verified the contents, integrity, and differences between assembly bindings. On test rig 2, the SHA-256 and CRC of the archives, the hashes of EXE, PDB, two DLLs and the original assembly manifest matched. The scenario, input data, warm-up and parameters coincided with the control. Library 554212 bytes accepted, 5048 pipelines ready.

In the isolated copy of `candidate-6525f80/upload-qa-20261206T151036622Z-13296`, the route lasted 116.002 seconds. Regular closure, code 0, successful completion of the task. All 20 files are checked against the manifest. Checking `check_arm` confirmed the integrity and coincidence of the normalized inputs with the first control. `upload-qa-analysis-aa-20261206` in C stores `candidate-functional-report.json` with SHA-256 starting at `9e66cd6f46d3`. There are 688 intervals in the window, 668 mesh frames and an average of 6676 draws per frame. Three slices give 254–339 MiB of available RAM and 21981–22238 MiB of private commit. The increase in `tex_full_total` is zero.

In 54.25 seconds of walking, 12.68 FPS was recorded. Frame median 56.39 ms, p99 - 437.90 ms, maximum 2139.70 ms. 57 frames longer than 150 ms took 16.99 s. The increase in the skip counter is 106410. 12633 downloads were recorded for 1001068800 bytes. At the end, there were 652 requests left in the queue. At 76–81 s there were 15 frames, 13 with mesh. Long frames within the segment took 4.680 s; at the end of the segment, 1552 requests remained in the queue.

Loading, walking and exiting tests passed. These data do not establish the volume and frequency of errors in the temporary pool in the game. The conditions for comparing speed and checking visible quality have not yet been met.

### Restart after test

At 15:15:29 UTC, the remote observer had already saved the output result. The next Windows boot at 15:38:23 UTC was accompanied by events 41 and 6008. The checked window did not contain 1074 and 6006. Incorrect termination of the previous session was registered, the reason has not been determined. After loading, the operator re-checked the state without recording, the absence of QA tasks and locks, the active session and the integrity of the files. After a restart, the measurements refer to a separate session.

## MEM-05 protocol after connecting the generator

The owner has re-authorized test rig 2. The goal is to see if the fix changes the behavior of a full queue in motion. At the first stage, we compare the set of fixes with the previous build. The impact of a single edit will require an interim revision. Alternative reasons for the differences are the starting memory reserve, cache filling order, geometry composition, and lateness of texture levels.

For `P/upload-qa-20261206`, first check the status and archive of the interrupted process, then A/A for `c654066`. If the check is successful - A/B and B/A with `6525f80`. In all cases, use one power mode, RAW350 Control, 5 broadcast streams, a fresh copy of the same input and [walk window](../benchmarks/README.md) on route 116 sec. Match identical launch positions. If the scene breaks or is lost, postpone the comparison until analysis. A result within the A/A spread or changing sign when rearranged does not prove a win. An increase in gaps or queues towards the end of the movement, the appearance of an underloaded scene or a failure disproves the suitability of the change in this mode and requires verification of the cause. The time of appearance of a specific texture level cannot be determined based on queue results alone.

- **Recheck without recording.** Windows boots at 14:25:18 UTC. No active test runs, build processes, shared locks, or busy mutex were detected. The session is interactive. 12.56 GiB of RAM available, 21.65 GiB on C and 3.13 GiB on D. All 17 source files from C matched the first archive in size and SHA-256. No new or changed files from the interrupted startup were found. The integrity of the control package was confirmed before transfer.
- **Isolated assembly on test rig 1.** Sources `6525f80`, Rust 1.98.1, MSVC x64, diag profile, diagnostics, without LTO, 16 code generation units. The first PowerShell wrapper lost the Cargo exit code. Failed attempt and logs are saved separately. The new folder uses code directly from `LASTEXITCODE`. Build, settings check and dumpbin failed with code 0. `P/upload-build-6525f80/artifacts` saves EXE, PDB, Agility and original manifest. SHA-256 EXE starts with `42abc2fa85c4`, D3D12Core hash matches control.
- **Loading time on six old routes.** Within the established walking limits, 10–11 reports `texlate` and `TEX_HEALTH` were received. 47.65–52.11 s passed between the extreme slices. The increase in the number of new impressions according to the counter is 3964–12695, clearer levels are 378–3525, Full transitions are 593–2502. During these periods, the increases in `refused_no_room` and `null_no_room` are equal to zero. For `null_unmapped`, 0–11 events were observed, `null_stale` 0–3, `flip_stale` 197–540, and `neutral` 1135–2458. [Limits of interpretation ](upload-safety.md). Initial calculation in `P/upload-qa-20261206/texture-evidence-historical.json`.
- **Independent tool validation.** Both trees passed 79 Python tests and 8 buffer rule checks. A re-calculation of six historical walks verified the imprints of the entrances. Both trees passed 11 xtask checks. With a shared build directory, the policy command first checked the same control twice due to the path built into xtask when compiled. After a separate xtask build for the candidate, 333 files were checked, including `host/upload.rs`. The control checked 332 files.
