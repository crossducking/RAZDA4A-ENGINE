# Victory memory on test rig 2

Slice from December 6, 2026, `c654066`, Series S, 16 GiB RAM. **Process working set, private commit, virtual ranges and DXGI budgets measure different things.** Low RAM periods are set. The leakage, the volume of extra physical copies and the proportion of pauses due to memory have not yet been established.

`P` here and in [streaming analysis](streaming.md) denotes the root of the private archive `<PRIVATE_ARCHIVE>`. All dimensions in the tables are given in MiB. Source line bindings are for the specified revision.

## What does 22 GiB mean?

[Series profile S](../victory/crates/victory-gpu/src/console.rs#L16) reports 7776 MiB to the game before pages transferred. [XMemGetWorkingSetStatistics](../victory/crates/victory-hle/src/modules/xmem.rs#L2305) limits the usage reading to this budget. You can't fit all of Windows, command translation costs, and GPU storage into it.

In `P/bench120-profile-reverse-20261206T003004744Z-13668/Full/runtime.log`, time is counted from `start.utc` to the neighboring `route120.csv`. Below are four lines `PHASE2_SYS` of one diagnostic walk.

| String | Second | Private commit | Working set | RAM available to the system | Stock commit | DXGI local | DXGI non-local |
|---|---:|---:|---:|---:|---:|---:|---:|
| 18856 | 64.19 | 21541 | 10615 | 598 | 4890 | 11610 | 2530 |
| 20780 | 95.38 | 22499 | 11609 | 327 | 4963 | 12105 | 2887 |
| 21079 | 100.47 | 22554 | 11588 | 321 | 4912 | 12153 | 2860 |
| 21720 | 110.68 | 22501 | 11378 | 541 | 4969 | 12203 | 2665 |

Between the second and last slice, the private commit is almost the same, and the available RAM has grown by 214 MiB. [The field source ](../victory/crates/victory-gpu/src/phase2_prof.rs#L2082) reads `PrivateUsage`, `WorkingSetSize`, `ullAvailPhys` and `ullAvailPageFile`. The working set includes resident shared pages. The difference between commit and working set does not give the swap volume. [Poll](../victory/crates/victory-gpu/src/phase2_prof.rs#L2113) runs approximately once every 5 s, frame-by-frame CSV repeats the last slice many times.

## Matching with game profile

The rows `global_t0_rank` from `P/walk-comparison.csv` and the corresponding `relative_path_arm/runtime.log` are taken. For each line [gpu memory heartbeat](../victory/crates/victory-gpu/src/host.rs#L898), the route start time in `route120.csv` is subtracted from UTC. All slices in the interval [60.75 s, 115 s) are included. Here `private_mb` is taken from [PagefileUsage](../victory/crates/victory-gpu/src/host.rs#L758). The order means the launch location in the experimental pair, the state of the Windows file cache is unknown.

| No. | Order | Native FPS | Slices | Private commit | Available RAM |
|---|---:|---:|---:|---:|---:|
| 9 | 1 | 9.29 | 3 | 21449–21737 | 324–425 |
| 19 | 1 | 12.18 | 4 | 21320–22014 | 300–585 |
| 21 | 1 | 8.68 | 3 | 22208–22567 | 383–472 |
| 6 | 2 | 15.69 | 4 | 21065–21840 | 1755–2287 |
| 14 | 2 | 14.54 | 4 | 21192–21866 | 3640–4115 |
| 30 | 2 | 15.69 | 3 | 21973–22297 | 658–918 |

All 10 counts of the first runs are lower than any of the 11 counts of the second runs based on available RAM. The private commit in these groups overlaps. A polling interval of about 15 s hides brief lows. The number of commands, texture loading, and launch order also changed. For these six walks, it is impossible to assign a RAM threshold, after which an increase in FPS is guaranteed.

## What can already be distributed among the owners

See also [separate mapping of Windows initial protection to mask XMem](../research/memory-ownership.md). It clarifies the boundaries of attribution by size.

Separate diagnostic process from `P/readiness-results/faults-c654066-0927`. The detour for `page-faults/memory-map.json` took 64.847–66.180 from the route. This is a sequential walkthrough, changes are possible as you read. Among 159279 regions, only 105513 have status `MEM_COMMIT`. Their volume of virtual ranges consists of 20827.42 private, 18848.67 mapped, and 476.64 MiB images. Multiple mappings can point to the same physical page.

For private ranges, we sum the lengths by `allocation_base`, then look for an exact match of the base and sum with the `last` field in previous XMem queries. Of the 2369 bases, 7 matched at **2670.75 MiB**. Log lines 8-11, 48, 151, and 1204. This leaves **18156.67 MiB of private virtual ranges without such a match**. This is a measure of matching coverage. [XMem writes selectively](../victory/crates/victory-hle/src/modules/xmem.rs#L216), only requests with a sequence number equal to a power of two. Address reuse is also possible. For the separate meter `PrivateUsage` there is no distribution by owner yet.

| Remaining size for base | Reasons | Amount | Of these with protection 0x404 |
|---|---:|---:|---:|
| 64 | 82 | 5248 | 81 |
| 4 | 409 | 1636 | 218 |
| 32 | 39 | 1248 | 39 |

The three groups cover 8132 MiB of residue. Same size as [texture pool block](../victory/crates/victory-gpu/src/pool.rs#L30) does not set owner. The first ones to check are 82 bases of 64 MiB. Requires creation and deallocation with allocation or stack ID, memory type, and lifetime. First look for them in existing records. Residency matching will require a simultaneous slice of the working set.

[Map Analyzer](../tools/audit_memory.py) checks the SHA-256 of the three source files, the reference assembly, the PID and the run result. It only outputs aggregates. For both checks, point to the `P` directory `<PRIVATE_ARCHIVE>`. [The first script](../tools/audit_walks.py) recounts a group of six walks, the second matches the map, XMem log and preserved ETW events.

```sh
python3 -B tools/audit_walks.py "$P"
python3 -B tools/audit_memory.py "$P"
```

## How volume and page faults are related

To compare processors, take the intersection of coverages. In `page-faults/fault-export-retained.json` for fields `processors` the maximum first mark and the minimum last mark give 76.949–77.672 s. Only two intervals on all 12 logical processors fit completely within this range. The XMem requests in the log above are numbered separately for each combination `protect, kind, flags`.

In the same directory, `page-faults/faults-retained.csv` stored 521172 events in 76.855–77.673 s. The ring buffer has already overwritten the required 72–75 s. Among the saved events, there are 519301 types `transition` and 80 types `hard`. In 510099 lines `va_type=MEM_IMAGE`. Not a single row with `va_type=MEM_PRIVATE` matched `va_allocation_base` with the three groups above. The map traversal ended 10.7 s before the first events, 593 events without a type, only three interframe intervals were included in the entire window. It is impossible to generalize this sample to the entire game.

Two independent checks for the next study. For the capacity, you need to establish the owners of large ranges. For pauses, you need to compare the processing time of repeated calls to pages of code within regular and long frames for comparable work. If there is no time difference, a large number of events alone is not enough to change the residency policy.

## Buffer from CPU write to last GPU read

[Parsing a single range and returning buffers](../research/buffer-lifetime.md) separates version lifetime, resource availability for reuse, and physical release. The archive failed to link a specific version to the latest fence.

1. **Placing.** [The window above the game addresses](../victory/crates/victory-gpu/src/shadow.rs#L6492) can use source memory, a CPU-accessible card buffer, or a separate VRAM resource. `CardCpu::Direct` for suitable windows with a starting address of 4 GiB does not have a permanent second copy on the CPU. A temporary snapshot for sending is possible.
2. **Changes.** [Log](../victory/crates/victory-gpu/src/watch.rs#L1) splits the 4KiB page poll result between overlapping copies. XMem mappings use 64 KiB block protection, allowing for other mappings. An entry through one of them should invalidate the submissions of the others. [copy_stale](../victory/crates/victory-gpu/src/shadow.rs#L4833) compares generations of records and copies. Verifying a page does not in itself mean transmitting data.
3. **Version to be sent.** [send::take](../victory/crates/victory-gpu/src/host/send.rs#L282) collects changed ranges from the game memory or CPU copy. [SEND_DIRECT](../victory/crates/victory-gpu/src/host/send.rs#L358) in this revision includes 64 KiB slicing, work distribution and reading. [Copy queue](../victory/crates/victory-gpu/src/host/upq.rs#L149) can add an intermediate buffer to VRAM and wait for the graphics queue. If it fails, normal transmission remains.
4. **Back visibility and reuse.** [copy_back_with](../victory/crates/victory-gpu/src/shadow.rs#L4039) handles postback. [card_done](../victory/crates/victory-gpu/src/host.rs#L5984) returns temporary memory and queue slot after execution and reading results. [Window cleaning](../victory/crates/victory-gpu/src/shadow.rs#L3412) takes into account links, downtime and pressure. Early removal may cause retransmission.

In walk #14 at 100.92 s (`runtime.log`, lines 17648, 17659, 17661), the per-frame summary shows 6.8 ms on the write watch, including 2.0 ms for range selection, 19.8 MiB of snapshots in 2.18 ms, and 20.1 MiB in the copy queue. This is partly the same data. Of the 6471 ranges, 5480 had already received early exit before the update. These are rounded averages per frame per window. [A separate CPU profile and a check of the timers ](../research/refresh.md) do not give any reason to attribute the entire 6.4 ms of the refresh stage to these outputs.
