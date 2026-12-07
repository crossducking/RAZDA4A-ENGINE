# CPU-01 · how much does it cost to skip an update?

December 6, 2026 · control `c654066` · no new game launches.

**Solution:** Keep the existing freshness check. In six walks she has already eliminated most of the ranges. In a separate profile, `Shadow::nothing_new` is visible in 0.78% of process CPU samples. There is little reason to consider it the main CPU consumer in this window. How long the shot would have lasted without this work is unknown from the profile.

## What does 5480 out of 6471 mean?

In [walk No. 14](../benchmarks/control.json) at 100.922 s, line 17661 of the log contains rounded averages per frame for the reporting window. A total of 6471 ranges in 33 packages. For 5480, the check had already finished before calling `Batch::update`. The ratio of printed averages is 84.69%. It does not measure the proportion of time spent or the amount of memory.

- [Packet filter ](../victory/crates/victory-gpu/src/host.rs#L10391) works sequentially or in `wide_each`. [The second path](../victory/crates/victory-gpu/src/host.rs#L10543) uses the same counters. `FLUSHES[1]` counts input ranges, `[2]` — successful early outputs, `[3]` — ranges transferred for parallel processing. The last two groups overlap.
- [Freshness check](../victory/crates/victory-gpu/src/shadow.rs#L4710) immediately accepts placement in place and empty intersection. For the monitored copy, incomplete records and [page versions](../victory/crates/victory-gpu/src/watch.rs#L1485). After writing through the second address, you need to reset the purity flag for all [mappings of this memory](../victory/crates/victory-gpu/src/watch.rs#L3387). Caching the result at one address is dangerous.
- [The upd_zero](../victory/crates/victory-gpu/src/host.rs#L10244) counter increases only after the actual call to `update`, which returns zero. For example, an entire section may [overlap with incomplete records](../victory/crates/victory-gpu/src/shadow.rs#L4687). Such a call passes by the early exit. The value of `upd_mb` also requires caution. [Direct path](../victory/crates/victory-gpu/src/shadow.rs#L5103) can report the range length without copying at this stage.

### Sustainability over six walks

From `runtime.log`, reports were selected based on the time of their publication in the interval [60.75, 115) s from the UTC start event in `route120.csv`. The table shows the median of the ratios of two rounded row averages for each run. Each summary has equal weight. The refresh time applies to the entire stage.

| No. | Summary | Early exits | Median refresh, ms/frame | Lines with a parallel number above the general |
|---|---:|---:|---:|---:|
| 6 | 52 | 86.35% | 8.50 | 4 |
| 9 | 50 | 86.84% | 11.65 | 2 |
| 14 | 52 | 87.10% | 8.75 | 2 |
| 19 | 51 | 86.91% | 8.90 | 1 |
| 21 | 46 | 87.34% | 13.45 | 1 |
| 30 | 52 | 86.72% | 8.75 | 3 |

The median of 303 rows is 86.91%. The first summary of each run captures part of the previous window. After eliminating these six rows, 86.87% remains.

In 13 summaries, the number of submitted for parallel processing is greater than the number of input ranges. [](../victory/crates/victory-gpu/src/host.rs#L9631) counters are reset one at a time. On one path the total counter changes before work, on the other [after its completion](../victory/crates/victory-gpu/src/host.rs#L10550). This allows for movement between windows. The exact cause of a particular string cannot be determined. Subtracting one metric from the other does not provide a reliable number of consecutive calls.

## Independent profile of a running CPU

Separate session `P/readiness-results/control-c654066-0802`, 69–85 from the route, period 1 ms. EXE matched the control, the symbols were checked against the PDB hash. Of the 99469 process samples, 15 are tied to the process directly, 99454 by a stable thread ID. There are no thread conflicts or recorded losses, 4 samples without a stack are left in the denominator. Process events do not contain the result of the freshness check.

| Exact name on stack | Samples | Share |
|---|---:|---:|
| `Shadow::nothing_new`, any stack level | 774 / 99469 | 0.78% |
| The same function at the top of the stack | 285 / 99469 | 0.29% |
| Same function on the send thread stack | 161 / 4466 | 3.61% |
| `Batch::update`, any stack level | 2185 / 99469 | 2.20% |

In 723 out of 774 cases, the immediate calling code is `wide_each`. The executor in this case can be the submitter thread itself. Eight samples on the stack have both functions. In [shared queue](../victory/crates/victory-gpu/src/shadow.rs#L1894), the calling thread can take a nested job. Repetitions of a name within one sample are counted once. An independent recalculation using `cpu-normalized.csv` with the weight `samples` confirmed the results of the raw samples.

### Intervals with a close number of commands

For testing, full Present intervals were used, mesh enabled, 6000–8999 draws. We associate the sample with the nearest end no earlier than the sample and check the beginning using `dt_ms`. The clock offset from `route116.csv` is 129.356019 s. After rounding, 96 samples fell into the gaps, 80 were covered by two intervals. The latter are assigned to an earlier ending. Among these 176 there are no matches with `nothing_new`.

| Duration Present | Intervals | Checking on the stack | On top | On the submitter thread |
|---|---:|---:|---:|---:|
| 50 to 100 ms, no upper bound | 9 | 56 / 5296 | 40 | 10 / 273 |
| More than 150 ms | 6 | 56 / 9203 | 21 | 17 / 416 |

There are 56 test samples for different numbers of intervals. The conclusion about the equal price of the frame does not follow from this. Near the boundary within 1 ms lie one and zero test samples, respectively. The number of intervals is small, the scene match has not been established. Sampling on the CPU skips thread sleep and does not give the last worker timeout. It is impossible to divide 774 samples from one session into 5480 gaps from another.

## Dimension limits

| Stage | What's included | What's missing |
|---|---|---|
| Finding changed pages | [Selecting ranges and ask_once](../victory/crates/victory-gpu/src/host.rs#L7254) took in summary No. 14 6.8 ms, of which 2.0 ms for preparing the request. | Occurs before `nothing_new`. This is a separate timer. |
| Update | In the same lists, `SPLIT[6]` gives 6.4 ms. [Package](../victory/crates/victory-gpu/src/host.rs#L10413) includes queries, checking, updating buffers and textures, and returning workers. There are also paths [outside packet counters](../victory/crates/victory-gpu/src/host.rs#L10481). | `rf_buf_ms` starts after the filter. You cannot add up employee time and parental call time. |
| Preparing the transfer | [CB_SEND_TAKE](../victory/crates/victory-gpu/src/host.rs#L5706) covers the entire call. [Regular statistics](../victory/crates/victory-gpu/src/host/send.rs#L385) are updated after successful collection. In No. 14 it gave 19.8 MiB and 2.18 ms. | Early returns bypass the collection success counter. Source range bytes, unique versions, and copy queue bytes are not interchangeable. |
| Reading and Waiting | [SEND_DIRECT](../victory/crates/victory-gpu/src/host/send.rs#L358) in control includes slicing large 64 KiB jobs, distribution and reading. [Pool](../victory/crates/victory-gpu/src/land.rs#L315) can wait in line, perform tasks itself and wait for [helpers](../victory/crates/victory-gpu/src/land.rs#L355) to leave. | There is no separate read result and last wait for one send ID. |

In `a59cdca`, slicing occurs in `host/send.rs:313–320` before entering `SEND_DIRECT` on line 370. In both versions, the outer `CB_SEND_TAKE` covers the preparation. Additionally, `shadow.rs::joined` compacts the sorted ranges in place and `host.rs::refresh_spans` replaces the temporary vector with an array. The freshness filter itself has not been changed. Common ancestor - `afce4bc`. The experience branch also lacks a control route gate. Comparing a single nested timer would confuse the effect of boundary wrapping with the operation of the code.

Of the 84 files `result.json` under P at the time of verification, 66 have a revision, 44 are control files, and none confirm the launch of `a59cdca`. There is no comparable pair of submissions. This completes the local cycle. It is worth returning to changing the filter if there is evidence that the check is delaying the required sending. We need the outcome of the check, the sending identifier, the range version, the bytes read, and the moment the last worker is ready in one session. No new counters were added.

## Repeat without test rigs

From root with Python 3.11+ and [local P](inventory.md). [Analyzer](../tools/audit_refresh.py) checks [walk control](../benchmarks/control.json) and [profile inputs](../benchmarks/refresh.json). Without an archive, synthetic examples can be checked.

```sh
python3 -B tools/audit_refresh.py "$P"
python3 -B -m unittest discover -s tools -p 'test_*.py'
git diff c654066 a59cdca -- victory/crates/victory-gpu/src/{host.rs,host/send.rs,shadow.rs,watch.rs}
```

[The set for test rig 1](../benchmarks/stand1.md) is supplemented with four checks of freshness and recording through a second address. These checks protect correctness when the filter is changed in the future. There was no execution on Windows this cycle.
