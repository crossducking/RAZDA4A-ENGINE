# MEM-01 · what part of the map could have appeared directly in XMem

**Result.** For 12960.35 MiB of the 20827.42 MiB of private committed virtual ranges (62.2%), the allocation protection is `0x404`. In the implementation examined, the normal call to `XMemVirtualAlloc` does not pass this set of bits to Windows when creating a new scope. This can narrow down the search for owners. You cannot assign the entire group to the graphics driver, count it as duplicates, or subtract it from physical RAM.

## Examination

1. Audit `c654066`, PID 14592. [Main audit](../architecture/memory.md) determines the session and the time of the scan. In `P/readiness-page-faults/MemoryMap.cs`, lines 46–67, the observer stores the allocation protection (`AllocationProtect`) and the query protection (`Protect`) separately from VirtualQueryEx.
2. [The ](../tools/audit_memory.py) analyzer summarizes the region sizes only for `MEM_COMMIT` and `MEM_PRIVATE`. Run from root - `python3 -B tools/audit_memory.py "$P"`, [archive location](inventory.md). In the output of `private_0x404_mib`, the sums for each feature and for the intersection are equal to 12960.35 MiB. 7867.07 MiB remains under other initial flags. The entire volume with the initial `0x404` lies on bases from 1 TiB. The threshold here is just a hint from [classifier Victory](../victory/crates/victory-gpu/src/copystat.rs#L673).
3. [Mask](../victory/crates/victory-hle/src/modules/xmem.rs#L73) is equal to `0x1ff`. With input `0x404` [the transformation ](../victory/crates/victory-hle/src/modules/xmem.rs#L116) leaves `0x4`. For placeholder, PAGE_NOACCESS is selected. [VirtualAlloc2](../victory/crates/victory-hle/src/modules/xmem.rs#L154) receives converted protection. [Log](../victory/crates/victory-hle/src/modules/xmem.rs#L212) logs the original game request. Comparing its flags to a Windows field without conversion would produce an incorrect attribution.
4. Among the three groups without a match with the sample log, 81 × 64 + 218 × 4 + 39 × 32 = **7304 MiB** are completely under `0x404`. This is an 8132 MiB intersection with a join. Groups by protection and by coincidence with the magazine do not add up.

## What remains unknown

Another path could have created an area that XMem later worked with. The current snapshot does not associate an address with a D3D12 creator, a specific heap, lifetime, or physical location. The source of the initial allocation and the consumer may vary.

Checking the alternative “all 64 MiB blocks belong to the texture pool” comes down to identity. According to lines 16936 and 17873 of the same `runtime.log` at 56.91 and 72.49 s, the pool has 4672 and 4928 MiB (73 and 77 blocks), staging has 128 MiB each. The walk between them lasted 1.33 s. [Pool counter](../victory/crates/victory-gpu/src/pool.rs#L467) multiplies the number of blocks by the size. It is impossible to get an address from it, and [a bunch of textures](../victory/crates/victory-gpu/src/pool.rs#L825) are created as DEFAULT. Coincidence in size or proximity of amounts is not enough.

To establish origin, look for the creation and release log with the address or object identifier of the same process. [The existing diagnostics XMem](../victory/crates/victory-hle/src/modules/xmem.rs#L175) writes successful requests from 64 KiB with diagnostics and VICTORY_CAPTURE_BACKING enabled. There are no lines `guest virtual allocation` in this log. [The old classification ](../victory/crates/victory-gpu/src/copystat.rs#L711) uses the full size with reserve and puts 4 MiB in a separate group before the write-combine check. It doesn't prove the owner. The following experiment should distinguish the reserved volume from the sum of confirmed regions.

## Close local 82 base check

In the same `P/readiness-results/faults-c654066-0927` session, searching for bases as hexadecimal integers prefixed `0x` throughout `runtime.log` returned exactly **one out of 82**. Calculation - `runtime_hex_64mib` in the map analyzer. For this reason, there is one mention in `host::traffic` (line 12327) and 29 in `watch` (starting from line 12348). These are observations about transmission and range checking. There is no connection with creation and liberation. The remaining 81 bases protected by `0x404` are not found in this form.

The pictures `page-faults/snapshot-before.json` and `snapshot-after.json` describe threads and modules. `P/readiness-page-faults/page-faults.wprp`, lines 9-13, includes process, loader, and page fault events. There is no lifetime log for D3D12 heaps. The source is clearly identified for **0 of 82**. The unallocated volume in this group is **5248 MiB of virtual ranges**. Other journals may use different address representations. Repeated searches based on the same size will not advance the investigation.

When new materials appear, first check the existing backing capture mode for the guest side. The host will need to associate the object and memory area when created and deallocated in the same process. Before this, do not reduce the pool and do not consider it the owner by coincidence of size.
