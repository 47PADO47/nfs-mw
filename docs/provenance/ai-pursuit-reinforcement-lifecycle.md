# Provenance: pursuit reinforcement lifecycle

Date: 2026-10-23. Spec:
[reinforcement lifecycle](../specs/ai-pursuit-reinforcement-lifecycle.md).

The implementation is independently written from the spec. Restricted inputs
were read only for behavior; no decompilation, game assets or raw capture records
are included in the repository.

| Fact | Evidence | Limit |
|---|---|---|
| Successful ordinary spawns retain the selected road navigator; the seek-walk branch reverses it before the vehicle reset | CC0 [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw), `AI/Activities/AICopManager.cpp`, `AI/Common/AIVehicle.cpp`, `World/WRoadNav` | Static behavior; the remake has its own ground and navigator adapters |
| Ordinary reinforcement body speed is zero at the spawn-state reset | Private passive PC runtime capture: 48 ordinary activations, separately identified by native caller and request lineage | One modded installation; not a measured post-spawn acceleration rule |
| Spawn-state reset does not move the body between its entry and return | Same capture, all 94 accepted activations including separate support roles | Placement occurred before the observed reset; phase names do not imply pre-placement body state |
| Requests retain the missing contingent count; later joins alternate the row delay with 0.2 seconds while that count exceeds two | PC native request and attachment instructions, cross-checked against `AIPursuit::CopRequest` and `OnAttached` reconstruction | Full native function bodies match between the two owned executables; capture pair timing is corroboration, not the source of the constant |

The executable function bodies used for lifecycle classification match between
the owned stock and modded PC installations. Runtime modifications, traffic
limits and route choices can still change behavior. In particular, the modded
capture's count limits and timing are not adopted as defaults.

Checks are separate: a synthetic production-placement regression proves cursor
and initial-speed contracts; installed encounter tests cover their integration.
Neither by itself establishes complete original-game pursuit parity.

## 2026-12-16 dispatch clocks

Read-only sources were the PC [task scheduler](../specs/police-ai-parity-core.md#cadence),
the PC manager constructor and pursuit request checks, and the CC0 reconstruction
linked above (`AICopManager.cpp` task registration and pursuit dispatch,
`AIPursuit.cpp` task, attachment, backup, cop and roadblock requests).
The [timing contract](../specs/ai-pursuit-reinforcement-lifecycle.md#dispatch-clocks)
and [lottery gates](../specs/ai-pursuit-roadblocks.md#1-request-when-a-roadblock-is-wanted)
were written before implementing the changes.

One privately supplied recording of a modded PC 1.3 career finale gave 10,961
active samples in the interval with steady probe health. Excluding the opening
and transitions left 1,372 ordinary attempts with 83 successes, 1,301 failed
roadblock calls, 22 successful roadblocks and two backup calls. Group attempts
by their verified call sites and compare adjacent simulation timestamps after
failure. Classify the time scale independently from the race stream, requiring
the same multiplier at the samples bracketing the interval and throughout it.
Of 1,285 normal-speed reinforcement intervals, 1,281 span two ticks. The four
longer gaps do not establish which admission gate intervened. All 1,186
normal-speed and 26 quarter-speed roadblock intervals span two ticks. Changes
of speed are excluded. Both backup calls show the first four-tick
debit. These observations check local scheduling. The install includes a limit
adjuster. Active fleet size, the random sequence, exact phase at attachment,
road choices and success rates are outside this comparison.

Headless scene regressions exercise missed requests on every physics tick
and record the gaps between actual attempts at both time scales. The fixed
manager produced 33.33 ms and 8.33 ms respectively. The tests also check the
backup's first debit, a time-scale change mid-decision and a chase restart.
