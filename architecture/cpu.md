# CPU and command delivery

Control `c654066` · December 6, 2026 · Series S profile, frame generation disabled. Here and in [parsing GPU](gpu.md) `P` denotes the directory `<PRIVATE_ARCHIVE>` of a private archive. The two tasks require different checks. At normal intervals, it takes a lot of time to prepare the submission. With long pauses, the waiting time for the submitter thread to work increases sharply.

## Where dependencies arise

| Who | What it does and what it can expect |
|---|---|
| Game threads | [Pass list fragments to READY](../victory/crates/victory-gpu/src/list/thin.rs#L143). An external call via [for_external](../victory/crates/victory-gpu/src/list/thin.rs#L447) should receive a list with the previous part of the record already executed. If it is being processed, the calling thread waits for `scheduled` to be removed. |
| Five `victory-list-*` in the researched profile | [Translate commands](../victory/crates/victory-gpu/src/list/thin.rs#L288), prepare [descriptor tables](../victory/crates/victory-gpu/src/draw.rs#L5083), publish list completion and wake up queue. The number of threads is set by [setting](../victory/crates/victory-gpu/src/list/thin.rs#L377). |
| `victory-submit` | [Parses the queue](../victory/crates/victory-gpu/src/queue/behind.rs#L312), [wait for entries](../victory/crates/victory-gpu/src/queue/behind.rs#L634), [transmits ready lists](../victory/crates/victory-gpu/src/queue/behind.rs#L784) for execution. Queue overflow [slows down the producer](../victory/crates/victory-gpu/src/queue/behind.rs#L1009). |
| `victory-relay` | [Tracks completion of ](../victory/crates/victory-gpu/src/host.rs#L4632) by fence. The next reader of the results may require synchronization while [preparing the submission](../victory/crates/victory-gpu/src/host.rs#L7099). |

## Two repetitions with detailed diagnostics

Re-mapped rows from `P/bench120-profile-gate-20261205T234229643Z-11472/Full` and `P/bench120-profile-reverse-20261206T003004744Z-13668/Full`. The first diagnosis was carried out before the easy mode, the second after it. Both have the same EXE. Below is the median of individual bars in milliseconds. For partial load balancing, only the intervals with `mesh_recorded=1` and 6000–8999 draws are left. Thresholds are set for disassembling the mechanism. Full FPS statistics are calculated for the entire route.

| Full | Group, ms | N | Frame | Dispatch `sub_total` | Waiting `behind_idle` | Update `ref_front` | Steps `run_def` | `card_bef` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| First | [50, 100) | 99 | 72.9 | 53.7 | 10.8 | 12.3 | 9.7 | 10.2 |
| First | >150 | 33 | 242.5 | 113.4 | 121.0 | 22.8 | 13.8 | 14.9 |
| Second | [50, 100) | 232 | 73.7 | 52.1 | 14.9 | 13.8 | 9.7 | 10.2 |
| Second | >150 | 16 | 224.6 | 77.3 | 110.1 | 19.4 | 13.3 | 11.9 |

To repeat the calculation, find the event `start` in `route120.csv`. Subtract it `pacing_s` from `elapsed_s` of each row `pacing.csv`. Leave intervals ending from 60.75 s inclusive to 115 s exclusively. Line number N without a header, starting from 1, corresponds to `frame=N` in `frames.csv` and line N in `route-gate.csv`. Before the load filter, 451 out of 451 and 552 out of 552 intervals matched in duration, draws and gate time at `presented=1`. Buffering breaks files in various places outside the window. An equal number of draws does not guarantee an equal scene.

- In 50–100 ms intervals, the median number of sends is 18 in both runs. Timer [sub_total](../victory/crates/victory-gpu/src/host.rs#L7079) starts until `submitted` is captured. The median wait for this mutex is only 0.002 ms in both groups of regular frames. First, it’s worth decomposing [updating resources](../victory/crates/victory-gpu/src/host.rs#L7297), [deferred operations](../victory/crates/victory-gpu/src/host.rs#L7308) and [preparing copies](../victory/crates/victory-gpu/src/host.rs#L7387).
- [behind_idle](../victory/crates/victory-gpu/src/queue/behind.rs#L326) combines sleeping when the queue is empty and waiting with a timeout when there are jobs. A high number could mean a producer delay, a queue dependency, or a late wake-up call. Branch `64fa729` already shared these counters.
- [Timers](../victory/crates/victory-gpu/src/phase2_prof.rs#L417) count elapsed time, including waits. They accumulate in the stream and are published in batches. [The snapshot on Present](../victory/crates/victory-gpu/src/phase2_prof.rs#L1261) can capture the work of an adjacent interval. You cannot add medians, subtract wait times from a frame, or transfer Full to Play numbers.

## Where the CPU actually executed the code

In `P/readiness-results/control-c654066-0802/raw-cpu-profile-summary.json`, the route interval of 69.001–85.000 s resulted in 99469 process samples with a period of 1 ms. Five translators accounted for 35.1%, sending 4.5%, and DirectStorage workers 1.94%. There are 21658 stacks containing `State::tables` (21.8% of the process), and the function itself accounts for 1076 final samples (1.08%). Of the 12190 samples of this subtree with execution in the kernel, 12111 contain `KiPageFault` and 7551 contain `MiTrimWorkingSet`. Categories overlap. The symbol source is `kernel-rva-resolution/summary.md` next to the summary.

This is a reason to associate access to [memory](memory.md) with the processing of descriptors. It is not possible to determine from the stacks the cost of a particular page, the fraction of disk reads, or the reason why Present stopped. WPR collection and subsequent unloading affect the run.

## Two different long pause mechanisms

In diagnostic thread `64fa729`, see `P/bench120-wait-diagnostic-20261205T231225350Z-19228/Diagnostic/wait-diagnostic/return-stack-worst-frames.json` and `P/experiment-results.md`, lines 91–109.

- **Frame 7215, 3072 ms.** While the background thread in [cleanup STAGING](../victory/crates/victory-gpu/src/texture.rs#L591) reached logging and waited for a page of code for about 1784 ms, five translators simultaneously waited in [staging](../victory/crates/victory-gpu/src/texture.rs#L1945) for 1778–1782 ms. This is one common delay. Stacks received on return, wake-up source not established. In `31849bd`, logging was removed from the critical section. In both orders of magnitude, the second run turned out to be faster; a sustainable increase from the change has not been proven.
- **Frame 7217, 2845 ms.** The send thread spent about 2638 ms waiting for a stderr lock from [long frame diagnostic](../victory/crates/victory-gpu/src/phase2_prof.rs#L1273). The reason relates to the diagnostic mode. There is no reason to explain the slowdown when Phase 2 is turned off.

The next test on existing entries is to match long and normal intervals with similar loads based on queue state, producer waits, and GPU completions. If during pauses the queue is filled with ready jobs, the explanation through the lack of work from the producer for these windows disappears. You can link events by ID only within one trace.
