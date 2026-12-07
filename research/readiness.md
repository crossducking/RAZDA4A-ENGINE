# CPU-02 · when ready commands remain in the queue

December 6, 2026 · archive only · diagnostic thread `26e36bb`. [Example entry 11634](../architecture/gpu.md) is repeated as a phenomenon in two of the five traces. Long waits for ready records coincide with periods of no visible GPU commands. The connection with the duration of the frame display remains open. It is too early to change the number of threads or the order of output based on this result.

## What we managed to compare

In each file, 13 markers `a frame ends` of one thread define 12 intervals. A normal one lasts from 50 to 100 ms inclusive, a long one lasts over 150 ms. Intermediate and short remained in the overall results. For comparison, [the previous load filter](../architecture/cpu.md) with mesh and 6000–8999 draws was used inside the file. The Pairs column shows the number of independent comparisons between long and normal for the same number of sends, without reusing intervals.

| Record | Long/regular | After filter | Couples | Ready → retrieved, total | Of these longer than 50 ms | Time without visible GPU dispatches |
|---|---:|---:|---:|---:|---:|---:|
| 160 | 0 / 4 | 0 / 1 | 0 | 2135 | 0 | 53.49% |
| 175 | 0 / 4 | 0 / 2 | 0 | 2128 | 0 | 52.76% |
| 190 | 4 / 7 | 2 / 1 | 1 | 2263 | 523 | 78.68% |
| 205 | 11 / 0 | 4 / 0 | 0 | 2193 | 1856 | 88.93% |
| 220 | 0 / 9 | 0 / 4 | 0 | 2206 | 0 | 53.92% |

At long intervals 190 and 205, GPU gaps are 89.14% and 88.93% of the time. At the same time, a space and at least one wait over 50 ms occupy 69.16% and 85.90% of the entire duration of these intervals. In regular 190 intervals, that's 51.61% gaps and 0% aligned. Visibility is limited to events `submission N` on track 0. Other queues and occupancy of the entire device are unknown from this data.

### Why one pair is not enough

In 190, all three candidates have 20 submissions. The closest draws in terms of number are 6957 and 6958. The difference relative to the smaller one is 13.7%. With a tolerance of 10%, no pairs remain. Line 6956 gives an alternative with the same regular spacing.

| Completion ID | Draws | Between game markers, ms | Between Present host, ms | Entirely inside, records | Median wait, ms | GPU, ms |
|---|---:|---:|---:|---:|---:|---:|
| 6956 | 8745 | 349.805 | 292.108 | 161 | 261.938 | 28.065 |
| 6957 | 8269 | 186.377 | 67.082 | 135 | 42.192 | 29.613 |
| 6958 | 7270 | 66.723 | 64.772 | 166 | 35.547 | 33.248 |

The median within one interval misses expectations across the border and is biased towards short ones. To match the GPU, the part of the expectations crossing the boundary is also taken into account. With the 6957 and 6958, the difference between the game markers almost disappears when measured by the host's Present. Both indicators characterize different stages of the pipeline. The actual appearance of the image on the display is not measured here.

## What did the five handlers do?

Each recording combines all wait times greater than 50 ms. Inside them, the intersection with `thin.translate` was calculated separately for each flow. For comparison, all the usual intervals of 190 were processed in the same way. In the “All Five” column, time is measured by total hours, in the other three columns on the right - the sum by threads and shares of it.

| Sampling | Window, ms | All five inside translation, ms | Transfer amount, ms | Calls ≥50 µs | Registered Expectations |
|---|---:|---:|---:|---:|---:|
| 190, regular intervals | 461.889 | 440.156 | 2269.362 | 48.22% | 5.28% |
| 190, long queue | 913.495 | 806.330 | 4459.193 | 80.36% | 6.42% |
| 205, long line | 3217.657 | 3150.552 | 16020.832 | 80.30% | 3.00% |

Challenges and expectations are embedded. Of the long call times, recorded waits cover 7.49% and 3.57% in the two queue samples. Shares cannot be added. Intercepted waits from 2 µs are taken into account. Thread preemption, page faults, and uncaught locks are still possible. The time inside the function does not determine the kernel load.

In the general reports `timeline.190.txt` and `timeline.205.txt` in the `list calls of 50 us or more` section, `list::execute_indirect` is in the lead in terms of total time, then `list::state::dispatch`. The rank applies to the entire report. A separate JSON range does not have a function name. In revision `26e36bb` under `victory/crates/victory-gpu/src`, the timer in `list.rs:152–160` covers capturing `state` and calling with this state. `copystat.rs:1149–1153` removes the duration before the event is recorded. The presence of `copystat::recorded` in the stack does not measure the cost of the diagnostic itself. The impact of diagnostics on overall execution remains [a known limitation](experiments.md).

## Reproduction and restrictions

From root, Python 3.11+, `P` set by [inventory](inventory.md). The script only reads the local archive, checks [input hashes](../benchmarks/readiness.json), revision, completion, sizes and absence of losses against the counter. The second command is available without the archive.

```sh
python3 -B tools/audit_readiness.py "$P"
python3 -B -m unittest discover -s tools -p 'test_*.py'
```

- In each file, `title.present_return` precedes the closing marker. The host is missing the first duration dimension. For ID N, the N−1 line in pacing counting from one, the frame=N−1 field in gate, time, draws, and the display attribute were checked. On 70 neighboring `behind.present` pairs, the duration fits between the minimum and maximum call distances with a tolerance of 1 μs. The forward index fails the test on each of the five files.
- In `list/thin.rs`, the labels `thin.ready` and `thin.dequeue` surround the mutex insertion and retrieval. One ID may appear again. [Analyzer](../tools/audit_readiness.py) spends each pair once within the file, concatenating the overlaps before calculating the duration. 50 ms is the selection threshold for parsing. Time is taken from the moment of readiness, including the first 50 ms.
- The main score requires a start and end between the outer markers. In 190, 61 extractions have no beginning. At 205, another 74 long waits end at the tail of the record. When taking them into account only up to the last boundary, the merging increases by 1.644 ms, and merging with the GPU space increases by 0.711 ms.
- The cycle is closed due to the lack of repeated comparable pairs. The next check requires matching load and phase, association of a particular list with the last reader and Present, and distinguishing between CPU execution, preemption and wait. Use existing selections first. Matching IDs of different sessions is not allowed.
