# How the Engine R frame works

Audit December 6, 2026. Control code `c654066`. Two branches of work converge on preparing resources for the GPU.

```text
Loader → native game code → platform calls
├─ archive → DirectStorage → XMem → data version
└─ D3D12.X → writing and translating lists → descriptors
                                                                        ↓
updating changed resources → sending → D3D12 queues
├─ fence → return of resources
└─ Present → display interval
```

[The source module map](../victory/docs/architecture.md) describes the purpose of the libraries. Audit details are grouped by issue. The designations of private source archives V and P are given in [inventory](../research/inventory.md).

| What are we finding out | Proof and its limits |
|---|---|
| [Where does 20+ GiB](memory.md) come from | In one diagnostic slice, the private commit is 22499 MiB, the working set is 11609 MiB. [Allocation protection analysis ](../research/memory-ownership.md) narrows down the origin of large ranges in another session. |
| [How many times does the data representation change](streaming.md) | The path from the archive to the GPU depends on compression, page continuity, relevance, and layout. The queue budget and the number of physical copies are considered separately. |
| [Where the processor is busy and where it is waiting](cpu.md) | Two Full recordings show the difference between regular frames and long pauses. The CPU profile allocates page processing to table preparation. |
| [Where the gap occurs before GPU](gpu.md) | In one of the intervals, about 309 ms elapsed before the short recording was translated. The labels of one queue cannot be used to judge the load on the entire adapter. |

## What matters for decisions

**Typical frame.** In the gaming profile, the median typical interval across six runs is 62.38 ms. Even with the conditional elimination of long pauses [recalculation](../benchmarks/README.md) remains far from 30 FPS. We check the cost of preparing tables, detecting changes and transferring versions.

**Long pauses.** In each of the six runs they occur at 71–76 s. The chain from the delayed producer to the late display is important. Page and latency metrics are obtained across different sessions. You cannot combine them as events of one frame.

**Correctness.** A snapshot is needed if the original bytes are overwritten before the read is completed. It can only be deleted if the lifespan of another equivalent version has been proven. Similarly, skipping an update requires maintaining visibility of all entries, including aliases and the GPU result. Acceleration when reducing scene work is checked separately.

Further see [register of verified explanations](../research/hypotheses.md) and [work program](../research/roadmap.md).
