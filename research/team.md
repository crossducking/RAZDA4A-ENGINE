# How the command works

Assignments are for a specific task. One performer can combine several functions. The author of a major optimization does not conduct a final check of it. The status shows busy directions and remaining tasks.

| Role | Responsibility | What to tell the presenter |
|---|---|---|
| Lead Architect | Control, queue, limits of parallelism, data convergence, decisions within the framework of the goal | Short Status, Limitations, Next Testable Question |
| Memory | Separate commit, residency, video memory, aliases and copies | Ownership Map and Quantified Gaps |
| CPU | Instruction Producers, Thread Loading, Execution Times and Waits | Chain of blocking, waking and working with a common timeline |
| GPU | Queues, dependencies, completeness of commands and results | GPU Intervals, Latest Post and Required Reader |
| Streaming | Archive, decode, host and re-upload | Resource path with volumes and queues |
| Measurements | Launch conditions, origin, comparability and entry price | Repeatable calculation, rejected samples and reasons |
| Independent Reviewer | Attempting to refute a conclusion, testing alternative causes | Verified background events, discrepancies and verdict |

## Distribution of work in the autonomous stage

The facilitator poses the question being tested, appoints performers, sorts out controversial results and makes a decision on the experiment. Executor 6.1 Sol carries out assembly and serial runs, transfer of logs, reconciliation of names, hashes and calculation of summaries. Each test rig has its own operator from [status](../STATUS.md). The transfer to the next statement includes the state of the last process, session, lock, where results are stored, and pending actions.

The executor returns the revision, verification method, initial units, errors and restrictions. If an external session is terminated, it checks the child process, scheduler, log, and lock before retrying. The reviewer checks the code and primary data. The presenter returns to the performer a specific counterexample with an acceptance condition. When one test rig is stopped, resolved tasks on other machines continue.

## Order

The master reserves one row in STATUS with ID, role, record boundaries, base and termination condition. The agent receives references to the input and question, but not the required output. A shared branch is suitable for independent documents. The alternative code needs its own working copy from the specified SHA. Parallel commands do not write to the same file. The slot is released after the result is passed or after an explicit stop.

**Task example.** MEM-01, memory, local analysis only. Verify the owners of three groups of regions using the saved map and logs of the same session. Return the share with a confirmed source and the remainder on non-overlapping grounds. If the log does not differentiate between owners, specify a method limit and end the loop without starting a new trace.

## What is considered a result

One entry includes ID, revision and mode, assumption and refutation, input files, calculation, result with units, competing explanation and solution. Separately indicate the changed paths and the cost of observation. To reopen a rejected solution, a new prerequisite is needed. Changes to the general rules are made by the presenter with reference to the decision. The history of the old version remains in Git.

## Transfer to new chat

1. Check the branch for any accidental changes and links to materials. Record completed work, employment, and one next step. Outside of Git, only save private input materials.
2. An agent without history receives only the project root and the phrase “Continue working on Engine R.” In test mode it is limited to reading. Ask to name the purpose, control, source of evidence, current prohibitions, an open question and a way to refute it.
3. Check the answers with the log and real files. If a condition is lost or the agent starts from an outdated branch, correct the entry location and repeat the check. For the current task, see [status](../STATUS.md).

We inform the owner of significant changes as work progresses. The summary communicates the conclusion and evidence, limitations and next step. Internal agent discussions are not a substitute for recording a decision.

## Reviewed December 6, 2026

Two independent agents without history sequentially reconstructed the state from the files. The first one found the control and task MEM-01. After closing the check of 82 bases, the second called CPU-02, indicated all five trace files, the stopping condition, denying access to the test rig and free slots. The test took place in reading mode. The composition of the solutions, relative links, manifest and compliance of the next task with the registry are also checked by [local tests](../tools/test_handoff.py).
