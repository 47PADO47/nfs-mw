# Pursuit reinforcement placement and road handoff

Sources: private runtime observations from an owned PC installation, and the
read-only CC0 [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw)
reconstruction, `AICopManager` (task, requests and placement), `AIPursuit`
(timers, attachment and backup), `AIVehicle` road reset and `WRoadNav::Reverse`.
The [scheduler](police-ai-parity-core.md#cadence) was checked in the PC binary.
No source expression is copied.

## Contract

**[decomp]** An ordinary reinforcement selects a road cursor using the target's
seek-ahead walk, or the forward-disc fallback. The walk reverses that cursor after
its placement checks. The fallback keeps the direction selected from target
travel. Successful placement hands the selected cursor to the vehicle, including
segment, lane, progress and direction. It does not locate the road again
from a point and heading. That second search can choose a different segment,
change an explicitly reversed one-way cursor, or discard a valid connector.

**[verified, bounded modded PC observation]** Forty-eight ordinary reinforcement
activations began with zero body velocity at entry and return of the spawn-state
reset. The body did not move across that reset. The first sampled pose followed
within 50 ms. This establishes stationary initialization in that capture, rather
than a general acceleration or pursuit-speed rule. Ordinary automatic chase
reinforcements therefore start with zero body speed. Explicit requests and
support placements retain their own supplied speed contracts.

**[decomp]** A failed ordinary placement does not add a unit, increment deployment
statistics or arm the successful-spawn timer. Existing heat rows, budgets and
support gates determine when another attempt is eligible. Measured interspawn
intervals and heading frequencies are observations, not tuning constants.

**[decomp, native PC checked]** The request remembers its missing adjusted
contingent count before adding the selected car. A successful join uses the
early-row delay before three total joins, except in cooldown. Later joins use the
normal row delay. While the remembered deficit exceeds two, alternate later
joins shorten that delay to 0.2 seconds. Failed placement does not advance this
alternation. The toggle is retained while the deficit is small.

## Dispatch clocks

**[decomp, PC binary]** A fixed manager task runs every second simulation tick.
Once per run it can place a reinforcement or retry a latched roadblock. The
reinforcement check precedes the lottery. A latch carried from an earlier run
blocks the reinforcement request, including the helicopter pick. An unplaced
reinforcement keeps its pending flag between runs. Support uses the fixed
manager delta (twice the current step).

**[decomp, PC binary]** A separate variable pursuit task debits the spawn and
roadblock delays and the backup clock. It runs once in four ticks, using the
accumulated game time. A reinforcement requires a strictly negative delay.
The first debit of a newly called backup occurs on the calling decision.
The pursuit's four-tick interval can straddle a speed change. Slow motion
reduces elapsed game time per tick without reducing the number of manager
opportunities. The simulation owns both phases, independent of render frames.
Preserve the manager phase between chases. Start each chase with a fresh
pursuit clock. The rewrite schedules simultaneous decisions before dispatch
and retains its existing per-tick contacts and roadblock sensing.

**[runtime, modded PC]** In one final pursuit, 1,281 of 1,285 intervals after
failed ordinary placements at steady normal speed were about 33.3 ms of game
time. Repeated roadblock attempts were about 33.3 ms apart at normal speed
and about 8.3 ms apart at quarter speed. Both calls for backup first reported 89.9333 seconds left
on the 90-second row. The [source record](../provenance/ai-pursuit-reinforcement-lifecycle.md)
gives the capture limits.

## Placement adapter

**[ours]** The remake retains its scene ground-placement validation and shared
model construction. Accepted road cursors are handed through that adapter.
No special-case road labels or captured coordinates are used.

The original cursor-copy operation keeps the destination vehicle navigator's
filters. The remake currently constructs its cop navigator from the selected
cursor; the richer filter and lane-offset adapter remains a separate parity
boundary.

## Validation boundary

Synthetic tests exercise the actual empty-world spawn path. They cover zero
automatic entry speed and an explicitly reversed one-way cursor surviving body
placement. Installed manager-to-driving coverage must then check the first AI
targets, body motion and retirement. A correct initial cursor alone does not
establish pursuit-driving parity.

The capture also distinguishes roadblock, heavy-support and helicopter
activations from ordinary reinforcements. Aggregate heading and turn statistics
must not be substituted for the ordinary reinforcement contract.
