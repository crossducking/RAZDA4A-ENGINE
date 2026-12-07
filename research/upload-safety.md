# Transfer data to GPU when memory is low

December 6, 2026. Control `c654066`. Testing is conducted separately from Play. Below we differentiate between the reproducible failure and observation branches of the game.

## MEM-04 · what source does the GPU read?

After [removing the changed ranges](../victory/crates/victory-gpu/src/shadow.rs#L769) there is no longer a repeat queue with these bytes. Another computation pass checks the readiness of `card_ready`. It does not guarantee the presence of a program for sending short recordings, nor the allocation of snapshot memory. In control, both failures produce the same result as an empty transmission. In [card_sides](../victory/crates/victory-gpu/src/shadow.rs#L5269) for Direct and Cpu, a target buffer is returned instead of a separate provisioning resource. The Gpu has a separate source, but the next send may overwrite it before reading it.

In `c8073ce`, when SEND_OWN is enabled, a non-empty plan requires its own snapshot. The scatter program is only needed if there are pairs of words. Handler `host::fail` terminates the process with a reason where continuation would produce incorrect data. You cannot change the installed assembly because of this result. The behavior when SEND_OWN is explicitly disabled is preserved.

| Exodus | Control | Experiment |
|---|---|---|
| No bytes or only regular copies | First it asks for scatter | A blank plan doesn't highlight anything. Regular copies do without scatter |
| Copy queue unavailable or list entry not completed | Transfer to graphical queue | Saved. The finished photograph remains with the plan |
| After Execute it was not possible to install Signal | The slot immediately returns to free | The process ends before the slot is returned |
| Wait for graphical queue failed | CPU wait result is lost | If the wait is successful, the CPU can be read. Double fault terminates process before reading |

Calls to `host/send.rs`, `host/upq.rs`, `Host::card_before`, `Host::card_done` and process termination to `victory-hle/src/modules/d3d12x.rs` were independently verified. Four tests common to the working code of the `host/upload.rs` module substitute errors without disabling the real device. After an unsuccessful Close, the controller can still receive a second write error and go to the graphics queue. This path did not produce a list on the GPU.

## MEM-05 · two requests for temporary texture memory

In [pool](../victory/crates/victory-gpu/src/pool.rs), after a failed growth attempt, block re-creation is delayed by 500 ms. In control, the defer flag lives in the current thread until the request is processed. It is consumed by [texture table traversal](../victory/crates/victory-gpu/src/draw.rs#L3618). The next request may come from a different thread.

1. Three 64 MiB blocks are full. With a quota of 192 MiB, BAR disabled, commit sufficient, and 4096 of the 8192 MiB of the total segment occupied, the 1 MiB background request does not receive another block. The texture remains in the queue.
2. After 1 ms there is still no suitable section. This time the block allocation call is skipped. The old code does not pass the failure reason to [backup branch](../victory/crates/victory-gpu/src/texture.rs#L1998). 4097 of the 8192 MiB check passes and allows a separate buffer.
3. For a separate check of the general segment threshold, take 5900 out of 8192 MiB with a free quota. Adding a block crosses 72%, one MiB remains below 75%. A real memory allocation failure has different handling.

In the same list of commands, the reverse situation is also important. Early access to the texture layer marks it before issuing temporary memory. Once deferred, subsequent mandatory reads of that level from a table or CopyResource may skip loading. The retry requires removing only the marks added by the failed attempt. The previously serviced level, the entry to the copy destination, and the attributes of the remaining resources must be preserved.

## Checking the MEM-05 fix

The pool remembers the policy failure until the original retry deadline. The vacant plot remains available. The first edition could delay the entire texture queue. During the review, they reproduced the case where each block has 8 MiB free, the first request requires 16 MiB, and the next one requires 1 MiB. If each pass ends on the first request, the next one loses the opportunity to use free memory.

In the revised version, if there is a local lack of space, a large request remains in the queue. The next call is checked again for time and bytes. If there is a general memory failure, a lack of commit, or a delay in mandatory preparation, the pass stops. A retry on the same list is again possible after a provisioning failure, including when the first single allocation started the OOM timer. The lazy load signal is received by the thread processing the queue. Mandatory Read will be able to request the data again.

For verification, two questions are saved in the game. How long will additional calls to the queue take and will the required levels have time to appear by the time of the display. Once the memory is actually exhausted, retrying is still dependent on the available space.

## What is known from six walks

`python3 -B tools/audit_pools.py "$P"` uses [checkprints](../benchmarks/control.json) and the same window as [protocol](../benchmarks/README.md). 4127 intervals and 21 memory slices were obtained. 4608–5376 MiB are allocated for texture blocks, 192 MiB for temporary texture memory blocks, and live temporary data takes up 41–65 MiB. These are different levels of accounting. Live data can reside within a pool or in an individual buffer. After returning, sections become available with a delay, and free pieces do not always form a large enough continuous range.

In 62 reports, a total of 132 to 428 MiB of areas are available in the blocks of **the textures themselves**. This is not an indicator of free memory for their preparation. In 303 reports of each type, 14.9–31.6 MiB/frame were transmitted via UP_QUEUE and 14.8–31.2 MiB/frame via SEND_OWN. Summaries partially describe the same data. Rounded averages do not exclude rare errors. The actual inventory of these two pools is not logged.

From these records it is not possible to deduce the frequency of bypassing the limit, the amount of savings, the reason for low FPS, or the presence of a leak. Check separately the number of pending loads, individual allocations, available commit, queue and timeliness of levels being displayed. If display delays increase or the scene is incomplete, memory reduction in itself is not a basis for acceptance.

## Two Full values ​​in the log

In the [route entry](../victory/crates/victory-gpu/src/route_gate.rs#L89), the `tex_full_total` field counts [passes when there is not enough space for new textures](../victory/crates/victory-gpu/src/draw.rs#L3183). The Full counter in [texlate](../victory/crates/victory-gpu/src/texlate.rs#L55) measures a different interval. In control `c654066` it starts when a view with a reduced level of detail is requested. One of the ends of the interval is fixed already at [want_level](../victory/crates/victory-gpu/src/resource.rs#L1478) when requesting a zero level, before a possible replacement of the copy. The other is committed when [writing commands to load higher levels ](../victory/crates/victory-gpu/src/texture.rs#L989) before completion on the GPU. When the texture is released, the unclosed observation disappears.

On the last slice inside the window, in each of the six controls, from 1998 to 4429 completed Full intervals have been accumulated since the beginning of the process. For five runs, the median fell into the bin up to 166 ms, for one up to 500 ms. In all six, the 99th percentile falls into the open bin from 32000 ms. [The grouping code ](../victory/crates/victory-gpu/src/texlate.rs#L86) refers to the exact 32000 ms boundary as the last bin labeled `>32 s`. This time may include waiting for the game itself to request high detail. To measure the visible delay, we need a binding to the frame with the request, the moment the data is ready, and the first display of this level.

In [calculation based on walks](experiments.md), the difference between the extreme reports within the window is used for the number of events. Percentile baskets are given from the beginning of the session. It is impossible to restore the distribution for a walk based on two rounded average and cumulative baskets.
