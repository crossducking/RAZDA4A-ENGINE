# RAZDA4A ENGINE v2 — in development

RAZDA4A ENGINE was previously known as RAZDA4A XEN.

**All active v2 development is currently local. This public branch contains only the project overview and roadmap.** For the ready-to-run Wave 14 package, use [`main`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/main).

[Русская версия](README.ru.md)

## What we are preparing

We are rebuilding the compatibility runtime with budget and mid-range PCs in mind. The aim is steadier frame times, lower memory pressure, and more predictable behaviour on ordinary hardware. These are development goals, not promised performance gains.

## Why a new version

The existing runtime has helped us learn what works and where its limits are. Further tuning alone cannot address every limitation. A new foundation lets us apply those lessons together instead of adding more workarounds to the release build.

## What we have learned

- A 16 GB PC has to fit the runtime, the workload, and the operating system together. Increasing the pagefile alone does not meet our memory goal.
- Smooth frame delivery matters alongside the FPS counter. Improvements need to hold up during a real run, not just a small experiment.
- Passing an initial check is a milestone. It still needs to survive integration, hardware testing, and repeated runs.

## Where we are now

Status as of 1 December 2026:

- **Early startup is running locally.** The prototype passes initial setup, creates worker threads, and reaches the point where data loading needs to take over. That path is still being completed.
- **The next stages have been researched and planned.** This has helped narrow the options and identify risks before implementation. Research conclusions still need implementation and testing.
- **Individual experiments have shown promising results.** They guide our work, but do not establish an overall FPS gain for v2.
- **Integration and hardware checks remain open.** Some experiments still have failures to resolve. A complete rendered run has not been demonstrated by this milestone.

All active v2 development remains local. The public release stays on Wave 14; this branch contains only the overview and roadmap.

## Roadmap

1. **Current: complete the startup foundation.** Close the remaining gaps and resolve open checks in the early prototypes.
2. **Connect the next stages and reach first frames.** Bring the pieces together and check that they work as one runtime.
3. **Correctness and stability.** Address visual defects, crashes, and memory pressure in complete runs.
4. **Budget-PC validation.** Measure repeatable results on ordinary hardware and tune the defaults.
5. **Public testing.** Share a test build once it is ready for useful feedback, with known limitations documented.

We will update this roadmap as milestones are verified. No release date or specific performance gain is promised.
