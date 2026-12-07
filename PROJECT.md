# Engine R Project

**Purpose.** Launch the target game for Xbox Series X|S, target version 1.0.2.1, on Windows x64. The working basis is the Victory Rust project and the native game code. The implementation is tailored to the actual behavior of the game. The historical milestone of the first frame and the original intention to write in C++ are preserved in `git show 2cea4d4:README.md`.

**First gaming milestone.** Steady 30 native fps while driving around the city with Series S profile on test rig 2 with 16 GiB RAM. The benchmark interval is 33.33 ms. The average over one short period does not prove stability. We show the full route, normal frame, long pauses, repetitions, cold start and long session separately. Numerical tolerances for rare pauses and long games have not yet been approved.

**What we save.** The order and visibility of records, versions to the last reader, the meaning of commands, input, loading and quality of the world. The quality of the control itself requires verification. Restoring an image with a loss of speed is reflected as a correction and a separate duty. The main score does not include frame generation, loss of objects, simplified graphics and disabling passages.

**What is allowed to change.** Internal mechanism, subsystem boundaries, data representation, operations and hardware paths. First, the proof of the problem and the equivalence conditions. Then the isolated alternative, comparison with the retained control, independent verification and the owner's decision on a major replacement.

**How ​​we judge memory.** By purpose, lifetime, overlap and cost of maintenance. A smaller pool may increase repeat downloads. We demand that large expenses be explained and that an unknown balance be clearly left in each accounting system.

[Record 44 decisions](decisions/0001-engineering.md) stores the original agreements. [Status](STATUS.md) describes the actual status. [The operating order](AGENTS.md) specifies the actions of the command.
