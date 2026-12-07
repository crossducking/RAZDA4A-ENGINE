# Engine R · P01 snapshot · December 7, 2026

In this branch, the sources in [victory](victory/) correspond to the manual run of [HW-06 P01](benchmarks/hw06-game.md). Research revision `f471b9d` indicates the state of the code before packaging. To get this code, just clone the published tag `engine-r-p01`. Build and launch details in [README](README.md).

## P01.1 launcher update

SH-01 changes shader preparation only. The selected game profile now supplies the warm-up environment. The full preparation button scans game shader sources on every available logical CPU, then warms all recorded pipelines with memory-aware concurrency. The P01 runtime and its settings are unchanged. A quick isolated stand check passed the launcher smoke check, scanned 335 files without I/O gaps and warmed three recorded pipelines. No gameplay route or FPS measurement was performed. See [release details](README.md#p011-shader-preparation-fix) and [SH-01](research/experiments.md#sh-01--launcher-shader-preparation).

## Next step · HW-06 · separate the prefetch effect

1. Check the spread of two control walks with the same initial cache. Save machine configuration, driver versions, initial amount of free RAM, run duration, number of draws, skips, amount of textures and completion status.
2. Using the same diagnostic EXE, compare A/P and P/A from [protocol](benchmarks/hw06.md). The settings in the launcher profile are fixed. Export BAT after selecting the game and in two copies change only `VICTORY_DIRECT_PREFETCH` to 0 and 1. Between runs, return one initial state of the test copy. Do not use working saves for experiments.
3. Check native p50/p99, number and duration of frames over 150 ms, presence of objects and detail delay. Reject the hypothesis if the texture appearance delay increases or if the effect falls within the A/A spread. Record as an indeterminate result at different loads.
4. A separate task is to find out what GPU work is available before updating the buffers. [HW-07](benchmarks/hw07.md) gave opposite results in two pairs. [Patch](experiments/hw07-early-submit.patch) in P01 is not included.

## How to read the archive

[The register of hypotheses](research/hypotheses.md) and the [journal](research/experiments.md) also contain previous solutions. Test rig numbers, experimental revision hashes, and run IDs are needed to compare measurements. Private directories, source traces, game images and customized test rigs are not supplied. Reproduction requires its own input data. No connections to other people's machines are required.
