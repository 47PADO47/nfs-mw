# AI driver control

Planned modules: an AI driver layer (controllers, speed governor, action selection helpers) beside
[`libs/blackbox-vehicle`](../../libs/blackbox-vehicle) and the game-specific goals and actions in `crates/`.

- **Spec:** [docs/specs/ai-driver-control.md](../specs/ai-driver-control.md) (composition, schedule, simple
  controller, reversing, stuck recovery, output interface, `aivehicle` data),
  [docs/specs/ai-driver-control-pid.md](../specs/ai-driver-control-pid.md) (PID throttle and adaptive PID
  steering) and [docs/specs/ai-driver-speed-skill.md](../specs/ai-driver-speed-skill.md) (speed target,
  performance matching, skill, catch-up, nitrous decision).
- **Sources read for the spec:** dbalatoni13/nfsmw (CC0-1.0, decompiled; mostly the GameCube build),
  `src/Speed/Indep/Src/`: `AI/AIVehicle.h`, `AI/Common/{AIVehicle,AIVehicleRacecar,AIVehicleTraffic,
  AIVehicleCopCar,AIVehiclePursuit,AIGoal,AIAction,AISteer,AIMath,AITarget,AdaptivePIDController}.cpp`,
  `AI/{AIGoal,AIAction,AISteer,AIMath,AITarget,AIAvoidable,AdaptivePIDController,aireflectedtypes}.h`,
  `AI/Actions/{AIActionRace,AIActionTraffic,AIActionGetUnstuck,AIActionAirborne,AIActionNone,AIActionSpline,
  AIActionStopShort,AIActionTooDamaged}.cpp`, `AI/Actions/{AIActionRam,AIActionPursuitOffRoad}.cpp` (only the
  use of the `aivehicle` multipliers and the shared limiter), `AI/Activities/AvoidableManager.cpp`,
  `Misc/Table.{hpp,cpp}`, `Sim/Common/Simulation.cpp` (task scheduler), `Sim/SimTypes.h`,
  `Interfaces/Simables/{IINput,IVehicle,ICheater}.h`, `Physics/Behaviors/{PInput.cpp,PInput.h,
  SuspensionRacer.cpp,SuspensionSimple.cpp,SuspensionTraffic.cpp,EngineRacer.cpp,EngineTraffic.cpp}` (only
  where they read the AI's output or the catch-up cheat), `Physics/PhysicsInfo.{hpp,cpp}`,
  `World/Common/WRoadNetwork.cpp` (`FetchAvoidables`, `CookieTrailCurvature` to see the interface only; the
  navigator itself is specified in [ai-road-nav-trail.md](../specs/ai-road-nav-trail.md)). Read for
  understanding only. No code, local names or tweak-variable names copied; the numeric constants and
  attribute field names quoted are facts (data).
- **Data read from a local install** (selected with `NFSMW_GAME_DIR`, with a
  throwaway Python AttribSys reader, nothing committed): the `aivehicle` collections and their
  multipliers; `collisionreactions` records and the goal-name hash (Jenkins lookup2, case-sensitive: `AIGoalRacer`
  = 0x08D0D8A7, `AIGoalStaticRoadBlock` = 0x9E55B2E3, `AIGoalPit` = 0xEC619CB2); `system.SimTasks` order;
  `rigidbodyspecs.GRAVITY` (-9.8128 for racers, cops and traffic); `tires.STEERING` and `STATIC_GRIP`;
  `chassis.AERO_COEFFICIENT`.
- **Gaps in the sources** (empty or stripped in the decomp): the body of `ComputeAccelerationTable` and
  `EstimatePerformance` (how the AI's top speed, 10-sample acceleration table and the performance ratings are
  computed); `GRaceStatus::ComputeCatchUpSkill` (the rubber band proper); the spawn code that picks the AI
  behaviour class per driver class (`PVehicle.cpp`); `PhysicsObject.cpp` and `Behavior.cpp` (the order of
  behaviours inside the Physics schedule); the variable-rate task handler argument (marked unsolved). These
  parts are marked **[unconfirmed]** in the spec with a design that must be tuned on recordings of the
  running game, not on more decompiled code.
- **Implemented:** not yet implemented.
- **Checked against the game by:** pending. Each spec ends with a "How to check it" list: speed target
  versus a known curve radius, launch governor against real acceleration, pedal step responses, steering
  heading error rate, nitrous timing, and think intervals.
- **Known differences from the original (planned):**
  - Think timers for the traffic class run in ticks (10), not render frames, for determinism.
  - The adaptive controller's "term in turn" uses sim time rather than the wall clock.
  - The acceleration table is built by a headless full-throttle run (the original's builder is not available).
  - The catch-up cheat consumers inside the simple (cop) chassis are not ported (inactive in the shipped data).

### Race navigation and grid setup

The PC racecar start, race action navigation and off-path checks were read for their geometric rules,
branch conditions, style selection and trail spacing. The style names are also documented in the
CC0 reference's simulation types. An isolated PC standing start with three opponents showed the
initial ordinary advance and the stationary aim point at GO. These observations informed section 1
of the driver speed spec. No translated instructions or game inputs are included here.

### Race action sample order

Read the PC vehicle speed getter, the simulation cache refresh and the consumers in the race
action and pedal controller. During two isolated career sprint runs, a career circuit and a
six-opponent Quick Race, compared the first opponent's stored action speed against the velocity
before each driving step. Across the 2–110 s window 12,975 of 12,976 synchronized positive-speed
samples matched the previous step within 0.002 m/s. The pedal calculation itself tracks the
current step. This comparison checks the clock ordering at 60 Hz. Other rates remain extrapolations.

### Speed traps, drag and straight roads

Checked the PC speed trap predicate, nitrous decision, speed cap and acceleration tables.
The trap boost requires a deficit of at least five metres per second before a burst, with a
separate test while burning. The occlusion gate is confined to the start branch. Drag uses
the full matched top speed before skill scaling and a higher low-skill acceleration factor.
The straight-road finite fallback is a remake guard for degenerate grip data. The PC
instructions do not explicitly handle a zero denominator.

### Pedal feedback timing

Compared the original driver outputs to a four-sample controller reconstruction using both the
body speed at the driving callback and its preceding sample. For the first opponent in the
faster career sprint, the contemporaneous reading reproduces the signed pedal to about 0.002
mean absolute error. The preceding sample gives about 0.14. The remake's pre-integration driver
instead read one sample earlier relative to the body response. The correction places the race
opponent driver after body advance and before the shared contact and wheel response passes.
Human input, traffic and police retain their separate scheduling.

### Racer parity fixes (2026-12-21)

Specs: [ai-driver-control.md](../specs/ai-driver-control.md) sections 4.3 and 7.1,
[ai-driver-control-pid.md](../specs/ai-driver-control-pid.md) section 2,
[ai-racers-route.md](../specs/ai-racers-route.md) sections 2 and 5. Read in dbalatoni13/nfsmw (CC0-1.0) at revision
`80993f35224c61d2f1b135beba76c6f8234c7940`, `src/Speed/Indep/Src/`: `AI/Common/AIVehicle.cpp`
(`AIVehicle::OnReverse`, `AIVehicle::ResetDriveToNav`, `AIPerpVehicle::Update`, `AIPerpVehicle::GetSkill`),
`AI/AIVehicle.h` (`GetShortcutSkill`), `AI/Common/AIVehicleRacecar.cpp` (`AIVehiclePid::OnGasBrake`),
`AI/Actions/AIActionGetUnstuck.cpp` (`CanBeAttempted`, `FinishAction`, `IsFinished`, `Update`),
`AI/Actions/AIActionRace.cpp` (`BeginAction`, `FinishAction`, `Update`) and `World/Common/WRoadNetwork.cpp`
(`WRoadNav::MakeShortcutDecision`). The PC executable (SHA-256 `80774c2e…d253c`) was read by the private
2026-12-20 racer audit for the parts the reference lacks: the signed vehicle speed (written at `0x669230`), the
reverse logic (`0x415140`) and stuck test (`0x4115c0`), the per-racer finish (`0x6119f0`, `0x5e97b0`: the
finisher's target is cleared) and the boss override of the catch-up output (`0x5ff990`, flag from `0x5fbd90`).

- One signed speed (velocity length with the sign of its forward component) for the reverse decision and every
  gas/brake rule; the stuck test without the rewrite's headway term for racers (police keep it); the race think
  paused for the 2 s reverse and the race action restarted after it (cursor at the car in a valid lane, fresh
  trail, speed limit from the car's speed, nitrous timer 0, new road search); a finished opponent asks for speed
  0 with nitrous barred; the shortcut chance from the base skill plus the normalized catch-up output.
- **Checked by:** unit tests in `libs/blackbox-driver/src/tests/controllers.rs`, `ai/racer/restart_tests.rs`,
  `ai/racer/finished_tests.rs`, `ai/racer/tests.rs`, `race/catch_up.rs` and
  `ai/car/traffic_steering/tests/racing.rs`; the installed regression cases `race-six-opponents`,
  `race-play-path` and `race-flat-scrape` on the unmodified PC install still pass.
- **Not compared with the running original:** no capture yet of a spun racer reversing, a racer restarting after
  an unstuck, a finished opponent stopping or shortcut rates. The nitrous timer's zero point at the race start is
  unchanged (it needs a live read at GO).

### Rejoining a split road

In a PC six-opponent sprint the race marked both sides of a divided road through the
same checkpoint. Four drivers continued down one side, two and the player down the
other. A remake trace found a driver blown wide at the fork searching backwards across
the median toward its original branch. Continuing on an already entered, prevalidated
alternative is a local recovery rule. The PC run demonstrates legal routes and does
not establish that its drivers use this exact recovery algorithm.
