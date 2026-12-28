# Per-unit pursuit visibility clocks

Evidence: reconstructed `AIVehiclePursuit.cpp` constructor, `ResetInternals`,
`Update`, and `AIPursuit.cpp` pursuit update. The PC task scheduler's fractional
rate semantics are independently documented in `police-ai-parity-core.md`.

**[decomp, PC binary]** Each pursuit vehicle, including the helicopter, runs its AI on its own
one-in-eight fixed simulation ticks. Its visibility timer and time since seen
advance by that task's elapsed time. When the visibility timer reaches 0.25
seconds, subtract 0.25 and test the target once. A successful test sets the unit's
time since seen to -0.25 seconds. A failed test leaves that timer advancing.
Consequently a failed ray does not immediately erase a recent sighting.

The constructor starts visibility time at zero and time since seen at 99 seconds.
A vehicle outside a valid pursuit target resets both timers to 0.25 seconds.
Thus a promoted patrol may test at its first pursuit task, while a newly created
pursuit vehicle starts with the constructor's timer state. No random visibility
phase is introduced; it follows the vehicle's existing AI task stagger.

**[decomp]** Each pursuit decision advances its shared time since seen, then
takes the minimum with every active, undestroyed unit's sight timer. That includes
the positive ages between sight checks. A roadblock that sees the target supplies
zero. The final pursuit also supplies zero. This preserves the chase's initial
negative-five-second observation age until a fresher observation replaces it.
Do not repeatedly reset the shared timer to -0.25 from a held boolean.

In offline races with active opponents, a patrol checks the player and then
eligible rivals on its own AI task (see rival-pursuits.md). Player-only patrol
detection elsewhere retains its global check schedule. Roadblock proximity,
per-unit hidden-zone latches, and the cooldown display's reacquisition gate remain
independent rules. The helicopter uses its own geometry, hiding latch and
last-position grace on each due test. Its signed age contributes to pursuit
visibility while chasing. A departing helicopter cannot refresh contact.
Secondary-player visibility remains a separate observation.

The implementation queues a sight update when the car actually executes its AI
task, then resolves its ray in the world's existing post-contact sensing pass.
This preserves deterministic serial/parallel integration and ensures a suspended
car does not invent task updates. The post-contact ray pose differs from the
original task's exact scheduling position; that ordering remains an explicit
adapter boundary pending native scheduler integration evidence.

**[adapter]** Cars suspended while collision is not resident do not contribute
their frozen sight ages to pursuit aggregation. Reactivation schedules a test at
the car's next task and gives it the constructor's unseen age (99 s, or its
older frozen age), not the 0.25 s of a vehicle without a target. That 0.25 s is
below the seven-second grace, so a resumed cop far out of sight would otherwise
re-acquire the target and end a cool-down without any sighting. This maps the
original active-unit filter to the remake's streaming boundary and prevents an
unloaded cop from holding a pursuit in sight indefinitely.
