# Optimization program

## After P01

[HW-07](../benchmarks/hw07.md) closed with mixed results. Repeat A/A first. As a guide, compare A/P and P/A on one EXE. For a queue, determine whether there are independent ready commands before refresh. Estimate the delay in the appearance of textures and check the completeness of the scene.

## Memory Sharing Checkpoints · December 7

1. **Closed.** [Local copies of ](../benchmarks/hw02.md) on COPY and DIRECT with labels of both queues.
2. **Closed.** Exchange in both directions with CPU copies and full return of the result to RAM.
3. **Closed within counters.** Restored the range of volumes per frame in R01. The distribution of individual resources remains unknown.
4. **Closed to adjacent regions.** The cost of crushing in general anticipation is low on COPY. Mass change of queues should be postponed.
5. **Checked against two archives.** [Waiting for sender](../benchmarks/hw03.md) in slow windows takes less time. The first conflict is related to Fill, the reasons for refusal apply to the entire group. To establish the exact order and fence number, the minimum diagnostic fields are fixed. The working path is saved.
6. **[Reproduced without the game](../benchmarks/hw04.md) and [tested on a separate thread](../benchmarks/hw05.md).** The first page read is delayed by take or refresh. In C01, after checking for relevance, the amount of suitable redundant copies is small. In S01, the split plan option worked, and the friezes were preserved. Leave the settings the same. Check the C01/S01 archives to see what happens between long sends on slow frames. The Fill prototype will be considered separately after confirmation by the first reader.

**[First read of direct copies of ](../benchmarks/hw06.md).** In two orders without a game, the hint and additional threads sped up the first read. Both options worsened access to data heated through another address. [Manual P01](../benchmarks/hw06-game.md) with one tip went smoother than previous walks with a different load. We need control on the same EXE. At 60–215 s, an average of 17.22 ms of empty queue per frame overlapped with the sender's work. Find out if some of the commands are ready before expensive updates. Separately, parse 7.03 with heavy frames outside of long submits.

The goal and boundaries are set by [project](../PROJECT.md). Priority is determined by which decision will change the outcome. Each line below is a fork. The current step and employment are in [status](../STATUS.md). [Registry](hypotheses.md) stores rebuttal conditions.

## 1. Explain volume and freezes separately

**MEM-01, capacity.** [The first calculation ](memory-ownership.md) separated the protection during creation from the current one and narrowed the range of sources. Testing 82 bases across 64 MiB reached the write limit. Resume when the address is associated with creation and release in the same process. Match ranges by time, ID, and radix. Lines with matches of the same size should be left unconfirmed. If there is no such data, record the proportion of the unknown and check the possibility of using existing selective diagnostics without adding counters. Check which areas are accessible through multiple addresses. Separately check the working set at the time of application.

**MEM-02 and CPU-02, pauses.** Section 71–76 s in all six walks is already [compared with neighboring ](../benchmarks/README.md). For further verification, event identifiers are needed. For each pause, determine whether it began before the boundary. Compare with adjacent windows of the same pass in terms of pause time, command composition, mesh, skip and load deltas, texture queue. Save cases where there is no suitable match. Time reference does not replace coordinates. Route 76.855–77.673 from another session does not cover this window. If the difference is reproduced only when the load changes, clarify the route before checking the memory.

**Further only on the available test rig.** First A/A, then repeating the already existing experiment `c2664ee` in reverse order with the same initial conditions. Separate working set quota changes and page pinning. Separately evaluate a typical frame, pause time, and real core costs for processing pages. Heavy diagnostics should be carried out separately from game comparisons. When the memory is stable and pauses persist, move on to the chronology of queue readiness. Do not enable pinning by default based on one pair.

## 2. Reduce the time of a regular frame

**CPU-01.** [Checked timers and profile](refresh.md). There is already an early release; there are no comparable measurements for submissions for `a59cdca`. With new data, check the entire `CB_SEND_TAKE`, separately preparing, reading and waiting for the last worker. Maintain invalidation across all displays. The next local question about duplication of versions relates to MEM-03.

**CPU-02 and GPU-01.** On existing routes, check `ready → dequeue → done → submit → fence → Present`. Separate an empty queue, a pending dependency, and a finished job without an executor. Consider command overlap and monitored queue limits. Removing another wait is justified when it delays the desired result. The translation of the prefix has already been checked, see [negative result](experiments.md).

## 3. Check the entire resource

**MEM-04 and MEM-05.** After checking [failure paths and reloading](upload-safety.md), two experimental revisions were recorded. Compare the control `c654066` and the result `6525f80` in the same profile. Analyze the cost of bypassing the queue when the pool is full and the display time of the required level of textures. To separate the contribution of edits, use the intermediate `c8073ce` if a difference is found.

**MEM-03 and IO-01.** [Buffer checked by ](buffer-lifetime.md) to the limit of linking versions in the archive. Next, look at one level of texture. Consider the source section, version, format, temporary storage lifespan, and cost of re-creation. Then expand to geometry, constants and command lists. Test the need for a direct path only where extra bytes and time on the critical path are proven. Compare to the normal path for fragmented pages, CPU rewrites, and GPU lazy reads. For textures, control the readiness time of the desired level and the correctness of the image.

## 4. Acceptance or refusal

Before starting an expensive experiment, the presenter records the control, one change and the stopping condition. The researcher measures the operation of the mechanism. The measurement engineer checks [method ](../benchmarks/README.md). An independent agent tries to refute the result using the same inputs. After two unconvincing cycles, the presenter either changes the method or closes the direction with a return condition.

The adopted optimization requires a comparable picture, repetition of both orders beyond the A/A spread, and verification of the first, repeated and long sessions without new errors, OOM and loss of control. If missed work is restored, record the new cost separately. Before a major replacement or change to Play, the decision remains with the owner.
