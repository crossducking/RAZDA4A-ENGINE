# Native CBV placement A/B

Build the diagnostics executable once from this afce4bc-based branch. Run the existing
120-second left-route harness in the CBV configuration using the same executable for
both arms and two private copies of the same completed warm snapshot. Stage all jobs
through the stand's GPU queue. A launch uses the first 60 seconds for settling, makes
the existing left turn at T60, continues straight to T120, and closes normally.

Warm the previously used pipeline recipes once with the exact packaged binary and
verified native route seed. Supply the executable SHA-256 from the build record.

```powershell
.\stand2-warm-raw-cbv-used.ps1 -Executable $exe -ExeSha256 $hash `
    -SourceRun $verifiedNativeRun -QueueScript $queueScript -PrimeUsed
```

The generated result must say `complete`. Both control probes must report the same
driver and raw shader fingerprint with zero pending, rejected, or terminated work.
A previously warmed raw-off cache can provide title shader containers and pipeline
recipes. Start the new snapshot without its compiled host shaders or host PSOs.
Clone the new raw-on snapshot for each arm. `warm --used` primes the AMD driver cache
and writes Victory shader translations. A Victory host PSO library is produced by
a running game. If the measured slice still creates pipelines, use a separate
120-second raw-on route to seed it, freeze that completed snapshot and restart
both measured arms from it. Review runtime pipeline creation and
dropped draws in the measured interval before using the pair for a performance claim.
The offline recipe list only covers pipelines encountered in the seed.

The strict prime records any used-pipeline failure. This experiment's separately
approved exception is the same known AMD compiler failure for compute key
`0629334fc89d66f8cd24f4f5d4b88871` seen on the legacy route. If that is the
sole failure, `stand2-qualify-known-quarantine.ps1` preserves the failed prime
record, verifies 5,048 of 5,049 recipes and writes a separate qualification with
the same fingerprint and quarantine for both placement modes. Retain the actual
dispatch refusal logs for both measured arms.

| Setting | A | B |
| --- | --- | --- |
| `VICTORY_PORT_CBV_PLACE` | `0` | `1` |
| `VICTORY_PORT_CBV` | `1` | `1` |
| `VICTORY_PORT_CONSTANTS` | `1` | `1` |
| `VICTORY_PORT_CBV_SHADOW` | `0` | `0` |
| `VICTORY_STAGE3_INPLACE_TABLES` | `1` | `1` |
| `VICTORY_STAGE3_DIRECT_CBV` | `0` | `0` |
| `VICTORY_PHASE2_PROFILE` | `1` | `1` |
| `VICTORY_DSTORAGE_STAGING_MB` | `0` | `0` |

Keep FrameGen off. Use the title-requested 32 MiB DirectStorage staging as measured for this route (the zero setting removes the extra floor). Retain the same native route, save, queue and remaining
environment. Clear an inherited `VICTORY_AB` switch. `PORT_CBV` controls the shader ABI
and the host raw descriptor layout. `PORT_CBV_PLACE` changes the backing of an eligible
raw descriptor and leaves its cache fingerprint alone.

## Eligibility and ordering

The existing Stage 3 path publishes raw descriptor twins for validated in-place
CBVs. The view must identify the expected title mapping and have a valid raw SRV
range with a 16-byte aligned resource-relative start. The port maps the title's
section a second time and opens a D3D12 heap over the same physical pages. Both
views therefore share contents and the GPU reads the bytes at execution. The
fast path depends on the title publishing writes before submission and fencing reuse
of the ring slices through GPU completion. Victory's title queue signals follow
outstanding host flights via `late_signal`, and the queue wait path preserves
interqueue dependencies. Descriptor publication and queue fences do not independently
prove ownership of each byte range. Keep the existing queue-wait settings and
treat gameplay correctness as conditional on the title ring's existing ownership
protocol. The conservative profile does not opt into shadow-direct modes 1 or 2
or placement of other large buffers via Stage 3 UMA.

A group that fails the direct-table checks falls back to a snapshot. Individual
eligible CBVs in a snapshot can still use their original placed bytes on arm B.
Other CBVs use the existing scratch raw twin and fill, including existing card
staging for GPU-dependent reads. Root CBVs and unrelated title-memory copies have
their own paths. The old Stage 3 E result used broader UMA placement and is
historical context for this pair.

## Evidence

Run `.\check-pair.ps1 -PlaceOff $off -PlaceOn $on` on collected results.
Compare post-turn native frametimes with `PHASE2_CBV` direct and fallback counters
and the separate `PHASE2_CBV_SLOT_FILLS` line. The CPU metric counts descriptor-slot
fills that reach the CPU path, after the GPU path takes its steps. Wide CPU fills
are counted when queued for the same submission. The GPU count and bytes are
logical destination fills because the source read can be shared by multiple
slots. These diagnostics exclude unrelated fills and distinguish reduced CPU work
from staging more of the same slot fills on the GPU. Use the independent
frame-time analyzer to select T60 through T120 and quantify runtime changes.

Retain `PHASE2_PACING_STREAM` for both arms. Compare neutral mappings, null
unmaps, page writes, texture uploads and deferred texture work over the same
route. Inspect ordinary frames and intervals above 50 ms separately. The
isolated GPU readback verifies CBV contents and fence reuse. Runtime evidence is
needed to assess streaming and texture quality on the street.
