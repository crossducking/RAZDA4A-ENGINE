# MEM-03 Buffer lifetime and memory reuse

December 6, 2026 · sources `c654066` · local audit. A repeating transmission site was found in six walks. **Holding two independent complete copies of the same version after the last read has not been proven.** The log has addresses and sizes, but there is no end-to-end connection between data generation and dispatch and its completion. Below are the observations and the path that the code allows separately.

## 4 MiB section in control walks

[Transfer statistics](../victory/crates/victory-gpu/src/host/traffic.rs#L21) groups ranges into start-length pairs within a process in a few seconds. Eight leaders are selected based on the sum of bytes in both directions. For each walk, reports are left for which the previous and current publications fell within the window from 60.75 s inclusive to 115 s from the start event. In the first such summary, the first 4 MiB range with positive sending is selected. Then we look for exactly this pair in the same process. Absence in the eight does not mean zero traffic.

| Walk | We see in reports | In first place | Transferred in visible lines, MB/frame |
|---|---:|---:|---:|
| 6 | 8 out of 10 | 8 | 0.66–1.55 |
| 9 | 9 of 9 | 9 | 1.43–1.58 |
| 14 | 9 of 9 | 9 | 1.54–1.58 |
| 19 | 9 of 9 | 9 | 1.52–1.59 |
| 21 | 9 of 9 | 9 | 1.50–1.60 |
| 30 | 9 out of 10 | 8 | 0.86–1.55 |

In all six cases, one earlier XMem record was found within its process, completely covering the selected range. Line 9 in each `runtime.log` describes an allocation of 1277 MiB, the relative portion being [1066, 1070) MiB. In #14, the first summary selected is on lines 16606–16607. Matching offsets across runs does not establish common content.

- [XMemVirtualAlloc](../victory/crates/victory-hle/src/modules/xmem.rs#L116) passes to [selective summary](../victory/crates/victory-hle/src/modules/xmem.rs#L212) the requested protection `0x2404`, the converted type `0x203000` and the flags `0x283`. On the host, the protection after the mask is `0x4`. The type includes reserve, commit and write watch. The original call is to private virtual memory. The magazine does not rule out releasing and reusing the address at the start of the walk.
- In 53 out of 56 reports the range is visible, in 52 it tops the list. The median for each run is 1.54 decimal MB per frame. In each of the 53 lines, 48 ​​different sections of 64 KiB are affected for the entire window; there are no reverse reads on this counter. Section numbers, version and last consumer command are not printed. [Counter](../victory/crates/victory-gpu/src/host.rs#L5778) receives logical update ranges. It cannot be concluded that the same bytes were sent.
- Counterexample tested locally. Two sends exchange 32 KiB in 48 blocks out of 64. For the first, these are the first halves of blocks 0–47, for the second, the second halves of blocks 16–63. The volumes and number of blocks are the same, there are no common bytes.

## Where the memory remains

For the example below, the successful read path is `CardCpu::Direct` with `SEND_OWN`, `UP_QUEUE` and `RELAY`. An address above 4 GiB allows this path. This condition is at **start address**. The window size visible in the log is only 4 MiB. The mode of a specific object is not determined from this summary.

| Storage | What's in it | Last access and return |
|---|---|---|
| Game address | For the early query found it is [VirtualAlloc2](../victory/crates/victory-hle/src/modules/xmem.rs#L154). The engine reads the changed areas. | The allocation period is set by the game. [Releasing ](../victory/crates/victory-hle/src/modules/xmem.rs#L2382) separately from GPU commands. |
| Shadow Window | [For a free window](../victory/crates/victory-gpu/src/shadow.rs#L6492), placement and display are first checked. With Direct, the target resource is allocated to the GPU; there is no permanent CPU mirror. [Update](../victory/crates/victory-gpu/src/shadow.rs#L5103) notes changed ranges. The usual [registered buffer](../victory/crates/victory-gpu/src/shadow.rs#L6111) can have a separate copy on the CPU. | Handles, lists, [send plan](../victory/crates/victory-gpu/src/host.rs#L5852) and window cache can hold references. Subsequent submissions may read the same version. The completion of one send does not determine the last read of the window. |
| Photo `send::Memory` | [Build](../victory/crates/victory-gpu/src/host/send.rs#L282) takes the modified ranges of different objects. Short entries can become offset-word pairs. In control `SEND_BAR=0`, the new [UPLOAD](../victory/crates/victory-gpu/src/host.rs#L10989) is rounded up to the power of two from 1 MiB. | If the transfer is successful, the snapshot is read by the copy queue. If a separate queue is not available, [graphics commands read the snapshot itself](../victory/crates/victory-gpu/src/host/send.rs#L427). The plan retains ownership in both cases. |
| Intermediate resource `upq::Slot` | [Queue](../victory/crates/victory-gpu/src/host.rs#L5738) receives the filled portion of the snapshot. [Buffer DEFAULT](../victory/crates/victory-gpu/src/host.rs#L12446) stores it on the GPU side. | [The copy queue signal](../victory/crates/victory-gpu/src/host/upq.rs#L226) allows the graphics queue to read this data. The graphics commands then update the target buffers. A separate [graphic fence](../victory/crates/victory-gpu/src/host.rs#L7439) covers the entire package. |
| Returning two temporary resources | [RELAY](../victory/crates/victory-gpu/src/host.rs#L4650) processes completed submissions in order. After [processing the results of ](../victory/crates/victory-gpu/src/host.rs#L6390), calling [card_done](../victory/crates/victory-gpu/src/host.rs#L5988) returns the snapshot and slot to different pools. | When successfully transferred through the copy queue, the snapshot is held longer than its own read. Both capacities are then available for new data. Saving capacity does not establish that the old version is still needed or physically resident. |

For physical XMem pages, a different mechanism applies. [Selection](../victory/crates/victory-hle/src/modules/xmem.rs#L678) creates a section. [Page numbers and displays](../victory/crates/victory-hle/src/modules/xmem.rs#L543) can reference the same underlay through `Arc<Section>`. [Removal of numbers ](../victory/crates/victory-hle/src/modules/xmem.rs#L984) leaves live displays. [Unmap](../victory/crates/victory-hle/src/modules/xmem.rs#L2228) and [destroy section](../victory/crates/victory-hle/src/modules/xmem.rs#L516) are separated. With a file underlay, the latter can delete the file. Do not run this path on disk E test rig 2. There is no binding of the selected range to [four sections](../architecture/streaming.md).

### Cache boundaries

- [Free pictures](../victory/crates/victory-gpu/src/host/send.rs#L119) are selected according to the minimum suitable size. With `RESIDENCY=1` successfully defined 16 GiB RAM, BAR disabled and no override [the branch for limited RAM](../victory/crates/victory-gpu/src/residency.rs#L117) gives a limit of 256 MiB. The comment indicates 128, and the test helper `kept_for` does not take RAM into account. When `trim` is called, the free headroom is reduced to a maximum of 192 or 96 MiB. These limits do not include busy snapshots.
- For [queue slots](../victory/crates/victory-gpu/src/host/upq.rs#L44) 512 MiB - maximum of one send after alignment. The minimum new resource is 4 MiB. [Slot selection ](../victory/crates/victory-gpu/src/host/upq.rs#L176) maintains the appropriate capacity and increases the largest free one if necessary. In [return](../victory/crates/victory-gpu/src/host/upq.rs#L277) there is no total limit of free slots. It is unknown from the archive how many such resources were free and how much memory they occupied.
- [Normal window cleaning](../victory/crates/victory-gpu/src/shadow.rs#L3464) requires single Rust and COM links, a minimum of four idle frames and a time threshold. For Direct and mapped it is 600 s, with increased load on VRAM 5 s, with critical load 2 s. The value `WINDOW_IDLE_MS=2500` does not give them a deadline. Up to 8 or 32 candidates are selected in one pass. These are conditions of selection, with no guarantee of release on time. After [Drop](../victory/crates/victory-gpu/src/shadow.rs#L3013), the resource can go through [delayed release](../victory/crates/victory-gpu/src/host.rs#L1007).

## Checking dimensions and overlaps

In 21 slices of six walks in the same area, 2476 MiB of windows and 80 MiB of BVH did not change even once. [Breakdown](../victory/crates/victory-gpu/src/shadow.rs#L331) pre-subtracts BVH from windows. Together 2556 MiB with the expected [limit of 2560 MiB](../victory/crates/victory-gpu/src/residency.rs#L429) for Gb16, Series S and limited RAM. These locations account for 80.06–85.99% of DXGI's budget. With this policy [the admission of new windows](../victory/crates/victory-gpu/src/shadow.rs#L688) is limited to 82%, the reduction in downtime begins at 90%, then at 94%. Bursts are possible between points. A constant total size allows for changing objects.

In 19 slices, `shadow_live_mb` is exactly equal to the sum of card buffers, card windows, mapped windows and BVH on the card. In the two, the difference is 1 MiB, which is compatible with separate truncation to MiB and different read times. [copies_live_mb](../victory/crates/victory-gpu/src/shadow.rs#L3801) already includes the lengths of parts of the same objects. You cannot add two counters or treat any of them as a private commit of a process.

### Separate experience with window sizes

Previously, in the same EXE, but with `STAGE3_INPLACE_TABLES=0`, grid sizes were compared in both orders. 10 summaries of each launch. [The sum of lengths](../victory/crates/victory-gpu/src/shadow.rs#L3545) counts each object once, [address coverage](../victory/crates/victory-gpu/src/shadow.rs#L6287) combines key intervals. Columns are medians of individual values. The difference and proportion are calculated within each [summary](../victory/crates/victory-gpu/src/copystat.rs#L1013), then the median is taken.

| Pair/order | Grid | Lengths, MiB | Coating, MiB | Difference, MiB | Share of lengths |
|---|---:|---:|---:|---:|---:|
| 18512 / 1 | 4 MiB | 3334 | 2912 | 424 | 12.65% |
| 18512/2 | 1 MiB | 4297 | 2392 | 1905 | 44.35% |
| 984 / 1 | 1 MiB | 4287.5 | 2418 | 1868 | 43.40% |
| 984/2 | 4 MiB | 3272 | 2844 | 426 | 13.01% |

With a fine grid [queries without length](../victory/crates/victory-gpu/src/shadow.rs#L6193) retain a step size of 4 MiB. Different sizes can cover one address. Measurements are taken under two separate locking grips. The difference evaluates the overlap of addresses taking into account the multiplicity. It does not give the amount of physical memory to be freed. [Frame composition and launch order](experiments.md) limit conclusions about FPS. Leave the 4 MiB grid.

## Risks in control and subsequent inspection

**MEM-04, error handling.** Below are the original observations on `c654066`. [Check and solution](upload-safety.md) performed in the experimental branch. No errors were detected in game sessions.

1. [Changed ranges](../victory/crates/victory-gpu/src/shadow.rs#L789) extracted before [snapshot](../victory/crates/victory-gpu/src/host/send.rs#L282) was created. If creation fails, [backup path](../victory/crates/victory-gpu/src/host.rs#L5753) takes the source from [card_sides](../victory/crates/victory-gpu/src/shadow.rs#L5269). For Direct and Cpu, this is the target resource itself. There is a risk that new bytes will not reach the GPU. It is required to check failure for non-empty ranges.
2. [After issuing the list ](../victory/crates/victory-gpu/src/host/upq.rs#L230), the signal may return an error. The general handler returns the slot to free without confirming the end of copying. If the graphics queue wait fails, the result of the fallback CPU wait is also not checked. A separate check of the return time for refusals before and after issuance is needed.

All ten logs have no matches for the five warnings for buffers, queue creation, issuing, and waiting. Some refusals do not leave such a record. MEM-03 cycle completed at data limit. Resume when there is a link generation allocation → range version → destination → last fence → return or reuse in one process.

## Repeat locally

From the root with [archive P](inventory.md), Python 3.11+. [Analyzer](../tools/audit_buffers.py) checks [control](../benchmarks/control.json) and [hashes of four previous runs](../benchmarks/window-grid.json). The last two commands work without an archive. [Isolated review Rust](../tools/check_buffer_rules.py) uses local Git history and the 1.98.1 compiler. Six original tests and two synthetic ones are run on pure control functions without Windows and GPU. Driver operation, resource allocation, and actual signals are not tested.

```sh
python3 -B tools/audit_buffers.py "$P"
python3 -B -m unittest discover -s tools -p 'test_*.py'
python3 -B tools/check_buffer_rules.py
```
