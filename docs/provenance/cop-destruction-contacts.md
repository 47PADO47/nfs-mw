# Cop destruction collision evidence

- **2026-10-21 health-to-lamp adapter:** the previously matched PC light query
  checks the destroyed predicate before its independent lamp bits. Ordinary
  damage accumulation and explicit Destroy have different visual effects:
  the former retains per-hit zone updates; the latter fills every zone. The
  host now forwards the first health-destroyed predicate to lamps without
  inventing explicit-destruction visual tiers or a destruction event at equality.

- **Spec:** [Cop destruction contact semantics](../specs/cop-destruction-contacts.md).
- **Sources:** read-only inspection of the user's hashed PC 1.3 executable on
  2026-10-20, installed vehicle/damage/event records, and the CC0
  [dbalatoni13/nfsmw reference](https://github.com/dbalatoni13/nfsmw),
  `Physics/Behaviors/DamageVehicle.cpp`, `DamageVehicle.h`, `DamageCopCar.cpp`
  and `AI/Actions/AIActionTooDamaged.cpp`.
  Raw instructions, addresses, installation identity and extracted records stay
  private. No original code or binary data is included.
- **Established:** collision damage reads incoming closing velocity separately
  from body-specific resolved impulse; object and world contacts use different
  multipliers. Source zones use inward-facing corner normals. The destroyed
  predicate accepts total damage equal to one, although ordinary impact event
  emission requires crossing strictly above one. Explicit destruction also
  updates the visual zones. The inspected retirement action zeroes pursuit
  controls, adding quarter brake only outside shock and above its speed gate;
  it does not request full brake or an engine shutdown.
- **Damage-tier follow-up:** fresh PC impact instructions confirm a shared
  truncated visual severity capped separately at six impact tiers and two
  ordinary stored damage tiers. The matching zone table and dispatch loops
  establish that collision and impact stimuli precede only newly crossed damage
  stimuli, using the same callback context and allow-queue mode. Generic paint
  wear and health accumulation do not implement those stored zone transitions.
- **Notification and parts:** the inspected vehicle-destroyed handler posts the
  gameplay notification and handles race/player consequences, without directly
  dispatching a vehicle sequencer destruction stimulus. Installed cop sequences
  request named-joint fragments. The original joint factory uses authored
  female/male bounds and their nested constraint geometry; a free-body fallback
  is not evidence of the original hood/door behavior.
- **Callback magnitude follow-up:** `RigidBody.cpp` and `Collision.h` identify
  the callback impulse as the normal-force accumulator magnitude times the
  reciprocal effective moment mass, with the other body's reciprocal mass used
  for an immobile body. Previously recorded isolated PC solver executions expose
  separate normal and friction accumulators and distinguish the reported normal
  impulse from the final restitution-adjusted velocity change. This establishes
  the callback quantity without inferring it from final body velocity.
- **Native callback-frame follow-up:** the original object resolver separates
  bodies before forming local callback arms, retaining the collider's original
  point separately from the solver's moved plane point. Its closing vector comes
  from the modified contact moments. The native adapter now retains incoming
  linear velocities while computing callback arms from separated positions and
  closing magnitude from the solver's initial normal speed.
- **Captured normal-speed correction:** passive original-game captures on
  2026-10-20 establish that the damage callback's closing vector is the solver's
  normal component, while tangential sliding is retained in a separate field.
  Exact byte comparisons matched both vectors for 3,973 object callbacks in the
  larger driving capture. Of these, 1,911 had normal speed below the damage gate
  despite total normal-plus-sliding speed exceeding it. The original left shock,
  health and last-impact velocity unchanged below that gate. Bounded fresh PC
  dispatcher instruction inspection corroborates the two independent vector
  copies. This corrects the earlier total-speed interpretation; world/ground
  adapters likewise retain successful-reaction normal speed and incoming linear
  velocity. Captures and instruction bytes remain private.
- **Ground and attachment follow-up:** fresh PC ground-handler inspection
  corroborates the matching reference's retained local ground vertex and
  incoming linear velocity before the reaction and later penetration push.
  Reconstructing the local arm after that push changes the callback frame.
  Bounded PC dynamics-body immobility instructions independently confirm the
  source immobility flag or world-attachment bit. Cop eligibility now retains
  attachment after the response, while complete deferred lookup after further
  contacts remains unverified. The prop adapter also preserves the separate
  normal-accumulator shock input before light-prop and no-car-effect filters.
- **Inspection limits:** some named routines were not functions in the saved
  analysis database. Their bounded executable bytes and the matching reference
  were inspected without modifying the binary or rerunning whole-program
  analysis. Flipped behavior and causality follow the matching reference; a
  recent-player-hit timeout does not establish original causal attribution.
- **Data coverage:** inherited damage tuning was checked for resolved cop sets.
  Vehicle variants with unresolved direct links require the existing ancestry
  resolution path; a hardcoded model-name table is not equivalent evidence.
  The inspected cop event sequence does not establish a generic wreck smoke/fire
  rule. A subsequent independent audit established the `CarRenderConn` health
  effect path; see [police appearance provenance](cop-visible-damage.md).
- **Validation boundary:** deterministic contact fixtures and installed source
  checks establish the rules above. No matched live original/remake cop impact,
  flip or destroyed-car render capture was recorded in this investigation.

- **Rendering follow-up:** fresh inspection of the matching PC ordinary-car
  damage-render routine confirms overlay level above zero and window level
  above one. The matching reference `World/CarRender.cpp` routes supported cop
  models into `VehiclePartDamageBehaviour`; `World/VehiclePartDamage.cpp` maps
  source zone levels to damage slots, selects damaged part models and drives
  window texture state from window-part damage. The remake's generic aspect
  counters and per-zone glass mask were approximate presentation. The subsequent
  [police appearance implementation](cop-visible-damage.md) uses the verified
  mapping, installed successor parts and direct emitter-group health effects.
  Ordinary-car cosmetics and articulated panel animation remain incomplete.

## Side contact regression

Staged the installed player M3 GTR against eleven stationary PC 1.3 police models,
without ground contact. Aligned the rotation basis and used player control for
both sides of the comparison. The first 50 m/s side hit took 120.42% from the
civic, 93.69% from its undercover version, 74.60% and 58.10% from the two GTOs,
43.83%, 41.66% and 43.80% from the three sports units and 29.36%, 46.21% and
34.11% from the heavy, light and patrol SUVs. Cross took zero. The regression
test derives the hit counts by accumulating identical hits, then checks the
rewrite with installed records at two heat levels. The original measurements
are single contacts, without a heat sweep or credit for points.

## Pursuit credit at exactly zero health

PC 1.3, two controlled impacts with the same player and civic unit. Supplied the final force
at the damage callback to make the total exactly 1.000 or 1.001. At 1.000 no destruction event
was emitted. At 1.001 the event constructor and handler both ran. Both vehicles reached the
pursuit accounting function two physics ticks later. This race had statistics disabled, so the
probe establishes eligibility, not a particular payout. Both disabled bodies coasted and stopped.

Reviewed the impact threshold (0x69C030), disabled predicate (0x6B89A0), manager removal
(0x43E8D0), pursuit detachment (0x42B550) and accounting (0x418F30), with the CC0 reference's
AICopManager and AIPursuit for names and roadblock ownership. The rewrite uses the existing
one-shot handoff to the pursuit to report a disabled vehicle separately from the impact event.

## Upright-check timing

The PC damage task (0x6B6730) gates the upright check on the cinematic singleton as
well as the vehicle state. The check (0x6B18E0) adds the callback delta and compares
strictly above six seconds. The scheduler (0x6ECD90) and the CC0 DamageCopCar task
registration identify a variable task at rate 0.1. In a controlled inverted-body run,
checks normally arrived ten physics updates apart. The elapsed interval changed from
about 0.167 to 0.041 seconds through slow motion. Explicit destruction occurred on
the sample that advanced the accumulator from about 5.946 to 6.113 seconds.
Across four inversion runs the median interval was ten updates in each run,
with some shorter and longer gaps in the callback logs.

## Rollover attribution and damaged units

Compared the same stationary-cop and stationary-player tests at 20 m/s closing
speed on PC 1.3. After the player hit the cop, the first inverted sample took
the immediate branch. When the cop hit the player, the inverted body reached
the timed branch instead. The direct-collision handler (0x4299B0) separately
checks the 4 m/s closing threshold for the damaged flag and the signed normal
contributions for causality. Confirmed the two-second expiry at 0x408220 and
the two branches at 0x6B18E0. The CC0 AIVehicle and DamageCopCar sources
identify the fields. Multi-body cause chains remain outside this check.

## First mark, active pursuit and standing roadblock

PC 1.3, four controlled free-roam runs. Shortened the patrol lockout, staged the
same civic and player and let normal collision callbacks start the chase. In two
runs the first player contact closed at 5.5 m/s before the patrol joined. The
unit was already marked when hit again at 5.5 m/s during the chase and the
pursuit received no damaged unit. In two more runs the first contact closed
at 3.5 m/s. The next 5.5 m/s hit then counted exactly once during the chase.
Neither speed took health. The final disabling hit paid 250 points in all four.

At 0x4299B0 the first qualifying contact marks the car before checking the
pursuit pointer. At 0x40AF40 the pursuit checks its statistics gate, adds one
damaged unit and forwards the notification when the unit belongs to the current
roadblock. This is separate from disability and the wreck callback at 0x418F30.

In three more free-roam runs the stock builder handled a staged roadblock request.
One run forced a spike layout. Sent the manager a five-second, 16 m breaker
message over the deployed cars. The four ordinary roadblock cars paid 250,
500, 750 and 750 in one update in both runs. The spike layout had three cars
and paid 250, 500 and 750. A pursuing car entering later added another 750
in each run. Each wreck restarted the ten-second window. The probe measured
the manager and scoring path, without requiring the scenery to collapse.

## Repeated direct hits

Two controlled PC 1.3 free-roam runs each produced ten physical callbacks
on the same unit. The cause handler ran on contacts 1, 4, 7 and 10 only.
Their simulation times were 9.367, 11.800, 14.134 and 16.467 seconds.
The opening 3.5 m/s tap carried a cause without marking damage. The next
two 5.5 m/s hits still reached physical damage processing. Only the fourth
contact added a damaged unit. The dispatcher at 0x637D30 requires exactly
one body with a cause. The player supplies one. A player-caused hit gives
the cop the same cause until the two-second expiry, independent of any
subsequent contacts. This observation covers direct pairs only.
