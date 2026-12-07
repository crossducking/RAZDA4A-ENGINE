# Engine R Engineering Solutions December 6, 2026

Agreed with the owner during the discussion of the project. The numbers correspond to the original questions. This is a record of decisions, not a report of completion. The implementation began on a separate order from the owner. The next change in the principle is formalized by a new decision with a reason, evidence and a reference to the replaced paragraph.

## Purpose and powers

| No. | Decision made |
|---|---|
| 01 | Victory serves as the working basis of Engine R. Subsystems can be deeply redesigned when proven necessary. |
| 02 | The first milestone is a stable 30 native fps while driving around the city on test rig 2 with 16 GiB of RAM. We maintain image quality and world loading. |
| 03 | We explain the large memory consumption even when FPS is achieved. The guest budget does not set a hard limit for the Windows process. |
| 04 | First, audit and restoration of causal relationships. We stop searching for random optimizations. |
| 05 | One leader is responsible for the system picture, control assembly, work queue and final decisions. Researchers can challenge any conclusion. |

## Data and resources

| No. | Decision made |
|---|---|
| 06 | For large expenses, we find out the source, destination, physical location, copies, readers, writers, release conditions, return price, CPU and GPU. |
| 07 | We allow a change in the CPU/GPU ownership and synchronization model. We maintain operational control and check equivalence step by step. |
| 08 | Additional memory is justified when it improves gaming time and smoothness while running sustainably within the machine's target budget. |
| 09 | We separately evaluate the first cold start, the warm-up repeat and the long session. Startup order alone does not determine cache temperature. |
| 10 | We trace data across subsystem boundaries from the source to the last reader. We start with the texture and buffer, then geometry, constants and commands. |

## Team

| No. | Decision made |
|---|---|
| 11 | We are assigning the functions of a presenter, specialists in memory, CPU, GPU, streaming, measurements and an independent reviewer. Roles can be combined while maintaining verification independence. |
| 12 | The agent has the right to refute the statement of the problem, stop the futile search and suggest another direction. Refutation with evidence is valuable. |
| 13 | A significant change is verified by another researcher against the original data. For local fixes, a regular review is sufficient. |
| 14 | Reading and analysis are independent. A new direction with significant costs is put in the queue by the leader. |
| 15 | State, evidence and next step should be restored without chat history. |

## Testing hypotheses

| No. | Decision made |
|---|---|
| 16 | We classify the inherited conclusions according to the available evidence. We distinguish between confirmation, observation, hypothesis, refutation, outdated and untested conclusion. First we use available materials. |
| 17 | For new telemetry, we indicate the question, space, decision on the result, method of measuring overhead and the shutdown period. We also check the price of disabled diagnostics. |
| 18 | We compare two independent pictures - system accounting from above and the life cycle of specific resources from below. |
| 19 | We maintain an explicit balance for each compatible type of accounting. We note overlaps and uncertainty. An unknown origin cannot be attributed to a driver without evidence. |
| 20 | Initial limits - one main goal, up to three analytical directions, one experimental implementation per subsystem and one hard work on the test rig. |
| 21 | After two ambiguous cycles, we evaluate what we have learned, the suitability of the method, a cheaper alternative, and the feasibility of continuing. The leader makes the decision. |
| 22 | The leader distributes the work, selects methods, creates isolated branches and rejects experiments while saving the results. The owner changes the requirements, takes major rework, replacement of the game assembly, and irreversible actions. |
| 23 | We distinguish between mandatory restrictions, engineering standards and recommendations. The rule can be challenged with justification. We maintain protective restrictions. |
| 24 | A single sign-on to a project leads to the goal, build, system map, evidence, employment, and next step. Details are read on the task. |

## Compatibility and acceptance

| No. | Decision made |
|---|---|
| 25 | Specialization in the target game with a reasonable division of subsystems. Versatility requires justifiable benefits. |
| 26 | We save all behavior observed by the game, including order, versions and visibility of data. Equivalent native, merged, and shorthand operations are allowed. |
| 27 | Special paths for different PC capabilities are allowed, subject to verification of the usefulness and correctness of each path and fallback implementation. |
| 28 | For each large copy, we justify independent storage through format, version, synchronization, device limitations or proven gain. We consider aliases separately. |
| 29 | We check the cost of detecting changes, the accuracy of ranges and false work separately from copying. Allowed to investigate replacement mechanism. |
| 30 | We calculate the cost of creation, transformation, each use, update, downtime, release and re-creation over the entire life of the resource. |
| 31 | Restoring correctness can be accepted when FPS decreases. We register the performance debt and the new load separately. The control frame is also subject to verification. |
| 32 | The main score does not include frame generation, reduction in detail, range, number of objects or quality of effects, and skipping passes. |
| 33 | When a structural constraint is proven, it is permissible to compare an alternative implementation with a retained control. The scale of previous investments does not determine the choice. Acceptance according to No. 22. |

## Knowledge and tools

| No. | Decision made |
|---|---|
| 34 | Each type of information has one relevant source. Other documents refer to it. |
| 35 | Everyone reads the rules and status, the initial context benchmark is 3–5 thousand tokens. Architecture, research and raw data are opened as needed. |
| 36 | The registry stores ID, owner, status, basis, mechanism, verification, refutation criterion and outcome. |
| 37 | We store negative results with conditions and grounds for new experiences. |
| 38 | We process big data with reproducible code. The agent checks the events, interprets the result, and determines the next question. |
| 39 | First, we take inventory of existing launchers, frame analyzers, memory analyzers, CPU/GPU analyzers, comparisons and evidence checks. New tools fill specific gaps. |
| 40 | We distinguish between Play, Benchmark, Diagnostic, Trace and Validation. We fix the cost of the mode and separately check the possibility of eliminating expensive diagnostics. |
| 41 | We listen to the rules regardless of authorship. We save, clarify, combine, transfer or remove from action after checking the consequences. |
| 42 | As we progress, we report discoveries, obstacles, and changes in direction. At the end we give conclusions, evidence, limitations, consequences and the next step. Details available separately. |
| 43 | The leader is responsible for continuity. After the stage, updates the state and checks the restoration of the project by the agent without history. |
| 44 | The result combines engineering principles, team organization, initial audit and optimization program to allow the project to continue from a new chat. |
