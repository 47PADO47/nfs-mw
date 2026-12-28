# Traffic in a race: road, reset and vehicle instances

What the original's traffic manager does that depends on a race or on the vehicles it already owns: which roads take
a new car during a race, when every traffic car goes, and how few vehicles it makes. It completes
[ai-traffic-spawning.md](ai-traffic-spawning.md), which has the density tables, the patterns and the spawn probe.
Evidence: [provenance](../provenance/traffic-race-population.md). For the tag meanings, see
[evidence tags](../README.md#evidence-tags).

Everything tagged **[PC binary]** was read in the PC executable's code. The race roads were also
checked against recorded races: of 31 places where the original put a car, the rule accepts 29. The two others are side
roads of one sprint and are not explained.

## 1. New cars appear on the race's roads only **[PC binary]**

While a race with a finish line runs, a probe is accepted only when its road segment is marked as part of the race.
The mark is tested after the lane test and before the collision test. Outside a race, and in a race with no finish
line, every road that allows traffic takes cars.

The marks are made once, when the race's length is worked out at its start:

- every segment of the road searched from the start through the checkpoints to the finish line; a race that loops also
  has the road from the finish line back to the start;
- each leg searched again with the shortcut its road used closed, until its road uses none. So the road beside a shortcut is
  marked when the shortest way is the shortcut. A shortcut that is not on the shortest way is not marked;
- the road for about 100 m past the last point, walked in steps of 1 m.

Both directions of a marked segment qualify, so oncoming traffic stays possible on a road that is one segment.

Without this rule most probes of a race land on side roads the racers never drive. A race asks for little traffic (the
spawn-rate table is 0.125 at 30 %), so each car put on another road is one the race does not get.

**Rewrite.** The same, from the opponents' route, searched with the race's walls up. With no route (no road network, or no leg found) no road is refused **[ours]**: a failed search
must not empty the race. The rule is for ambient traffic only: patrols and cars a mod asks for are not bound by it.

## 2. Every traffic car goes when a race starts **[PC binary]**

The traffic manager can be flushed in two ways. Both give the type timers a new random head start (`Rate * uniform(0,
1)`); neither resets the new-instance timer.

| Kind | What happens to the cars | When |
|---|---|---|
| release | all are destroyed, the idle ones too | a race sets up its racers; a race restarts; the player is moved to another place in the world |
| park | the active ones leave the road and stay in the pool | the racers are put back on their start positions, which happens again just before the countdown |

So a race never starts among the cars of the drive to it, and traffic builds up from nothing once the countdown starts.
While a race's opening scene plays the density is 0 (a scene is one of the density's zero cases).

**Rewrite.** A race start and a restart release the traffic. Until the race runs (loading the grid, the intro, the
wait of a session for its server) the density is 0, which has the effect of the second flush. The racers, the police
and a chase are not touched by it: the race start has its own rules for them. A move to another place in free roam is in
[traffic-race-driving.md](traffic-race-driving.md) section 4.

## 3. Vehicle instances **[PC binary]**

The manager owns a pool of cars. A car that is removed stays in the pool, idle, and is used again for the same model.

The manager probes even while every car type is waiting. This consumes the location and direction
draws on those ticks too. The type cursor only moves when a place was found.

One attempt, in order:

1. Stop when the active vehicles reach the budget of 20. 2. Find a spawn point. When the probe fails the attempt ends,
**before a type is chosen**: the type cursor does not move. 3. Choose the next type (timers, maximum, share). 4. Take
an idle pool car of that model. With none, make one only when the new-instance timer is above the pattern's
`SpawnTime` (4 s in every pattern), and set that timer to 0. Otherwise the attempt ends. 5. When the car is still
loading the attempt ends; a later attempt finds it. 6. Put it on the ground and activate it, then zero the timers of
its model.

The new-instance timer runs with the type timers: while the density is above 0 and a pattern is in force, in plain
seconds (the density does not scale it).

**Instance limit.** The world holds at most **20 vehicle instances** of every kind, idle ones included. Making a vehicle
first destroys idle ones to stay within the limit; only vehicles that every owner gives up can go (an active or
loading car never). A second limit on the memory of the distinct models on hand works the same way. When neither can be
met no vehicle is made.

Together these make traffic build up slowly: at most 15 new cars a minute, and more only when cars of the wanted
model were left behind.

**Rewrite.** With the native population (a budget of 20 or less, no common fill, native replenishment) the manager
keeps the idle cars by model name, the new-instance timer and the instance limit (the population budget). The order in
which idle cars are given up is the oldest first **[ours]**. The memory limit is not modelled, and a car is usable in
the attempt that makes it, because its model is loaded ahead **[ours]**. The High and Very High population presets,
any budget above 20 and any custom fill or replenishment are enhancements above the original's numbers: they make cars
without the timer, as before **[ours]**.

## 4. A race's density **[PC binary]**

At the race start the race's density is `TrafficLevel`. A `ForceTrafficDensity` above 0 replaces it, after any choice
made in the menu. A drag race's density is 0. The density of the manager is that value over 100, clamped to 0 to 1,
with the pursuit factor of 0.75.

**Rewrite.** The same, except that a traffic level picked in the custom race menu wins over `ForceTrafficDensity`
**[ours]**.

## 5. The off-screen time of a car **[PC binary]**

The time that the removal rule reads is kept by the vehicle itself, once per simulation step:

- not drawable (hidden, or its graphics not there): off-screen time and on-screen time are both 0;
- drawable and not drawn: off-screen time grows, on-screen time is 0;
- drawn: off-screen time is 0, on-screen time grows.

"Drawn" means the car was rendered in one of the main views in the last frame. The renderer's own culling decides it.
The rewrite uses a frustum test with the car's bounding sphere instead. A car in the frustum that the original's
renderer skips is off-screen there and on-screen here; when the renderer skips one has not been traced.

## 6. Checks

- `traffic_race_population` tests of the game binary: the road rule, the past-the-finish run, the flush, the attempt
  order, the new-instance timer, the reuse of idle cars and the instance limit, without game data.
- `installed_traffic_race_population` (needs the game): on the install's own races the rule refuses lanes off the race
  and leaves every race with road for its traffic.
- In the game: a sprint with traffic at 100 % starts with empty streets; `traffic` (console) counts the probes refused
  for being off the race's roads.
