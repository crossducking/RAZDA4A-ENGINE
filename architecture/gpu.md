# Graphics queues and frame boundaries

Control `c654066` · December 6, 2026. For one delay in the diagnostic branch, command writing, waiting, sending and execution on the GPU are traced. This window shows a long pause before the recording is processed. The occupancy of the remaining device queues remains unknown. The designation `P` and thread analysis are given in [audit CPU](cpu.md).

## What moments are connected with each other

1. [The call to ExecuteCommandLists of the game](../victory/crates/victory-gpu/src/queue.rs#L570), with background sending enabled, ends up in the [task queue](../victory/crates/victory-gpu/src/queue/behind.rs#L985). Multiple jobs can be combined into one physical submission. The list entry, dispatch number and frame number have different semantics.
2. [Resource preparation](../victory/crates/victory-gpu/src/host.rs#L5647) preserves the order of reads and writes. If [load queue](../victory/crates/victory-gpu/src/host/upq.rs#L230) is used, it signals its fence. The graphics queue places `Wait` before dependent operations. The timer around the call `drawing.Wait` measures the call time on the CPU. Actual GPU execution latency may vary. If there is an error, the code goes to wait on the CPU.
3. In [asynchronous path](../victory/crates/victory-gpu/src/host.rs#L7439), one fence number can span multiple D3D12 calls. The CPU records the send mark after issuing the commands and signal. [The return thread ](../victory/crates/victory-gpu/src/host.rs#L4632) checks the readiness of the results against the completed fence values.
4. [Present from the game side](../victory/crates/victory-gpu/src/queue.rs#L1016) sets [show task](../victory/crates/victory-gpu/src/queue/behind.rs#L1081) and takes into account the advance limit. Its label `a frame ends` may precede the actual [swap-chain Present](../victory/crates/victory-gpu/src/host.rs#L12045). None of these marks certify that a unique image appears on the display.

## Delay length 385.915 ms

Checked file `P/readiness-results/trace-26e36bb-0756/timeline/timeline.205.json`, diagnostic revision `26e36bb`. The time below is in milliseconds from the start of the JSON axis. The lines are given for the source file. The range is opened and closed by two adjacent game markers on the same thread.

| Time | Event | Strings |
|---:|---|---:|
| 31135.653 | Start of interval, thread 2072 | 73338 |
| 31210.800 | Record 11634 is ready for processing. Thread 13708 in `for_external` waits 309.028 ms for previous work | 78368–78370 |
| 31216.344 | Thread 2072 begins its own wait of 304.750 ms. Signal source unknown | 78790 |
| 31519.584 | Thread 11444 takes a record. Translation of fragment 18478 takes 0.221 ms | 89997–90000 |
| 31521.568 | End of game interval | 90270 |
| 31542.253 | After processing the remainder of the entry 11634 is complete | 91684 |
| 31668.314 | The entry is mapped to item 11325, job 82169, and fence 38317 | 98625–98627 |
| 31668.238 | Beginning of the measured GPU segment of this sending, duration 7.840 ms | 188520 |

308.784 ms passed from the recording being ready to being received by the employee. Two waits on different threads overlap almost completely. The direct relationship between their awakenings is unknown. The execution of sending 38317 lies **beyond the end of the considered interval**. The GPU start mark being approximately 76 µs earlier than the CPU mapping mark is consistent with asynchronous instruction issuance.

**Independent recalculation of coverage.** Take events `tid=0` with the name `submission N`, trim their intervals `[ts, ts + dur)` by two markers, sort by the beginning and add the union lengths without repetitions. The initial labels are given in microseconds.

| Borders | GPU recording coverage | Share |
|---|---:|---:|
| Two markers, 385.915 ms | 19 ranges, 33.479 ms | 8.68% |
| `thin.wait_preceding` only, 309.028 ms | 9 ranges, 12.036 ms | 3.89% |
| First to last file marker, 3413.906 ms | 377.816 ms | 11.07% |

The longest gap without coverage between these two markers was 150.723 ms. The observed queue is not continuously busy. Other GPU engines, other processes, uncovered commands, and image quality are not visible from these events. When comparing files, limit the window each time with markers. [Recording ends with delay ](../victory/crates/victory-gpu/src/timeline/record.rs#L561).

## Control of hypothesis and measurement boundaries

In a separate experiment, `d653ee2` began to process the appropriate initial fragment of the list immediately. In the full reporting windows, with the mode turned off, 513 waits for a total of 19.963 s were registered, with the mode turned on - 509 on-site processing and zero such waits. At a fixed walk of 54.25 s, 9.95 and 9.60 FPS were obtained, respectively, with 6694 and 7632 draws on Present. The load and loading of textures have changed. The benefit of eliminating this expectation has not been established. Source - `P/readiness-results/external-prefix-d653ee2-static-pair/static-prefix-analysis.md`.

To re-check, compare intervals without commands with the readiness of work, fence dependencies and dispatch delays along one time axis. If the queue is busy for a long time until the last required operation and the CPU is waiting for its fence, look for the execution cost. If the coverage is interrupted before the next ready record is issued, check the delivery of commands and locks on the CPU. Lack of data on adjacent queues should be noted separately.

- [Phase 2](../victory/crates/victory-gpu/src/phase2_prof.rs#L1933) GPU tags are read after the fence is completed. [Frame-by-frame unload](../victory/crates/victory-gpu/src/phase2_prof.rs#L1589) takes the last available values. One column `gpu_work_ms` does not determine the cost of the GPU in this particular frame.
- [Pacing](../victory/crates/victory-gpu/src/host.rs#L11235) is also possible [with the window closed](../victory/crates/victory-gpu/src/host.rs#L11318). When counting successful Presents, check `presented=1` against `route-gate.csv`. [The mesh](../victory/crates/victory-gpu/src/route_gate.rs#L14) sign indicates a command entry. An increase in FPS when the load drops requires a separate check of the scene composition, omissions, loading and visual correctness.
