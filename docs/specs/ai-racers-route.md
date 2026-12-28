# AI racers: the route, the grid and the targets

How an opponent finds its way round a race: the route from the start through the checkpoints, the grid it starts on,
and what it steers at. Rules for the cars are in [ai-driver-control.md](ai-driver-control.md); the ranking is in
[race-mode.md](race-mode.md) section 4. Evidence tags as in [docs/README.md](../README.md#evidence-tags).
Sources: `gameplay.bin` **[verified]**, `speed.exe` v1.3 ([provenance/race-mode.md](../provenance/race-mode.md))
**[exe]**, and the path finder spec [ai-pathfinder.md](ai-pathfinder.md) **[decomp]**.

## 1. The checkpoint list

The game hands the race's checkpoints to the status one by one (`ClearCheckpoints`, `AddCheckpoint`) and tells the
route which one is next (`SetNextCheckpointPos`) **[exe]**. The list is `Checkpoint[]` in order, then the finish
line. The next checkpoint is also the target of the player's GPS arrow and the minimap checkpoint blip
(`MMICON_CHECKPOINT`, [hud-minimap.md](hud-minimap.md) section 7).

Positions are the centres of the box triggers ([formats/gameplay-races.md](../formats/gameplay-races.md) section 3.1),
converted from map to physics space.

## 2. Route and length

- An opponent's route is the road path from its position to the next checkpoint centre, searched on the road
  graph with the racer path type of [ai-pathfinder.md](ai-pathfinder.md) (the same search as the cops, with the
  GPS-style look-ahead) **[decomp]**, and searched again when the car reaches the checkpoint or leaves the path.
- **[exe]** Shortcut markers identify whole roads. Locate the marker on an ordinary road with unit heading weight, skipping decision connectors. A racer may enter a shortcut if its path search
  accepts the marker. Convert minimum and maximum chances above one from percentages,
  interpolate by the racer's shortcut skill, then compare a random
  sample in [0,1) with that chance. A search remembers both passes and failures. The player
  path query keeps a shortcut the player is already on. It does not roll. **[decomp, PC code]** The shortcut
  skill is `clamp(base skill + catch-up output, 0, 1)`, where the catch-up output is the controller's normalized
  value (-1..1, before the amplitude and before the per-skill scaling of
  [ai-racers-catchup.md](ai-racers-catchup.md)); it is 1 for a physically simulated career boss while catch-up is active.
  Emulated racers, including bosses, take the normalized Hard result. Staging and inactive physical
  catch-up give zero. This output affects shortcut chance separately from the scaled driving skill.
- **The rewrite's route [ours].** The whole route is built once when the race starts: the road from the grid through
  every gate of every lap, with the race's barrier lines closing the roads they cross (`blackbox_roads::build_route`,
  `ai/race_route.rs`). Each leg first searches with the lines up. **[exe]** For the route
  calculation, ignore intersection connectors when locating the two endpoints. Use unit heading
  weight at the departure, zero at the destination, and still require an arrival in the gate direction.
  A junction inside a leg is traversable. **[ours]** If the ordinary segment ends just short
  of the gate, continue on the path to the following goal and split its connector at the crossing.
  This lets the car pass through the trigger while taking the same fork as the distance search.
  When the road nearest the gate cannot be
  reached, test open approaches near the goal at the actual crossing of the gate plane. The closest
  point on an angled lane can fall short of the gate. Choose the shorter of the accepted alternative
  paths and break ties with distance to the centre then segment index. The centre line must still
  cross the authored gate. Keep the chosen segment and position for departure on the next leg.
  If that connector leads only to a closed exit, reconsider the previous checkpoint and try the
  two adjoining legs together. A replacement must pass both gate checks with all walls active. Only after
  those tries may the fallback lift lines within 60 m of a leg end or use a plain racer search with no
  lines. The 60 m limit is measured to the road itself, including distance beyond its ends. A grid cell
  shared with a checkpoint does not by itself open a closed street. The acceptance check samples every
  2 m and includes the end of the leg. A leg with no accepted path is missing. A route search puts both ends of a leg on the
  nearest segment the lines leave open (`build_leg`): race routes avoid closed segments ([race-barriers.md](race-barriers.md)
  section 5), and a gate just past a fork otherwise snapped to the closed connector, failed the first try and was
  routed by the second through the road the barrier shuts (`16_1_1_circuit`'s seventh checkpoint: a 985 m loop through the
  closed connector and the dead end beyond it instead of the 627 m course; racers that followed it stuck there). In an earlier route audit 2,207 legs of
  217 courses give 2,139, 24, 3 and 41 missing (2,106, 55, 3 and 43 before), and 654 of 971 shortcut markers keep a road
  (661 before) (`race_routes`, a real-install test). The network's barrier flags are clear again afterwards, as before.
- **Route choices.** The PC race length search records the shortest path, closes its first
  shortcut and searches again until the main road is found. Mark each accepted path for
  traffic. **[ours]** The race resolves its alternatives once under the active wall switches,
  reusing the accepted gate crossings. The last legal path is the default even when the
  shortest path was a shortcut. Keep each faster branch with the marker roads it needs.
  The driver chooses the first permitted branch when a leg enters the
  navigator's two-leg window, using current skill
  and one draw per start of the race, racer, leg and marker. **[live]** The original draws anew on every start:
  in three runs of `16_2_3_sprint` the rival cut neither fork, only the first and both. A session seed or a run
  seed makes the draws repeat. The look-ahead can already
  be past a fork when the car crosses the gate. Retain the selected road across the
  crossing. When off-path recovery locates the car on a different legal branch of the
  current leg, follow that branch to the same gate. A driver already on a separated
  carriageway should keep going to the merge. Preserve all remaining decisions.
  An unrelated road or a segment shared by both branches leaves the plan intact.
  Per-leg seeding, the precomputed alternatives and reuse during recovery are local choices.
- **Following the route [ours].** When a racer searches again (every second, at a dead end, and when it reaches a
  gate) its navigator follows its route instead of the shortest road (`ai/racer_route.rs`): from the navigator's own
  segment when that is on the current or the next leg. At initial grid setup only, a navigator on a different road
  can start at the nearest point within 12 m horizontally and 3 m vertically. In motion, plan a return from the
  current road to a point 80 m ahead on the route. A missing leg keeps a plain path search to the gate.
  Changing the cursor's road during recovery requires more than 2 m outside the corridor and a better candidate
  on a race road. This applies even when the current leg has a gap. See [recovery](../provenance/racer-recovery.md).
- **[exe]** The course distance is the total of the main road leg lengths. In a circuit the
  first lap starts on the grid, later laps start at the finish. The next-gate distance comes
  from the navigator's remaining segment lengths, adjusted for position along the tangent.
  Progress is the total length through that gate minus the distance still to go, divided by
  the race length. Clamp the fraction to [0,1]. Shortcut road distances are scaled to the
  main road. **[ours]** In the rewrite use the current leg's nearest path point and the
  longitudinal displacement. Compare branches on their corresponding shared road sections.
  Keep straight-line progress when the race has no road path.

## 3. The grid

`racestart` is the front of the grid: a position and a heading. The `startgrid` marker it names holds only those two
values; no grid layout is stored with it **[verified]**.

**The intro's grid.** A standing start whose intro plays a NIS at the start (the scene the intro rules of
[story-flow.md](story-flow.md) section 1.2 choose) stands each racer where that scene's channel of the racer's physical
slot ends: slot 0 on `car1`'s last pose, slot 1 on `car2`'s, and so on, position and heading. The installed race intros
end their cars in a row about 3 m behind the start, side by side about 3 m apart (two rows for `IntroNis04` and
`IntroNis06`) **[verified]**. For `16.1.1`, `IntroNis10` ends `car1` to `car4` at (1634.50, 382.94), (1634.92, 380.12),
(1635.14, 377.51) and (1634.18, 385.92) in map coordinates **[verified]**; an observation of the running original at the
green light had the player and the three opponents at those points to 0.1 m
([provenance](../provenance/race-play-path-parity.md)). This agrees with the script's `intronis` saving the start
positions on exit and `prerace` restoring them ([career-scripts-events.md](career-scripts-events.md) section 1.1); the
engine side of those two calls is not read.

- The scene's own placement applies, as the intro plays it: a type 0, 2 or 3 scene stands at the start marker facing its
  heading, a type 1 or 4 scene (`IntroNis10`) where it was authored ([nis-player.md](nis-player.md) section 5).
- **[ours]** For a marker-relative camera and scene, keep the marker's heading and horizontal coordinates.
  Use the grid's road-height correction and take the first drivable hit from 2 m above that reference down
  100 m. Keep the marker height if collision is unavailable. The shorter 10 m camera check missed the road
  in twelve installed starts, including the tunnel in `1.7.3` ([survey](../provenance/race-play-path-parity.md)).
- The end gives the ground position and the heading; the height is the start marker's, as for the planned slots, and the
  racer is stood on the road under it. A clip's height is not the road's: `IntroNis10` ends `car2` 3 m below the other
  three **[verified]**, and the NIS player stands its cars on the ground under them ([nis-player.md](nis-player.md)).
- A racer whose slot has no channel (more racers than the scene has cars) keeps its planned slot, below.
- The intro still binds `car1` to the human. With a custom grid that moves the player, the channels' actors swap as in
  [race-presentation-followup.md](race-presentation-followup.md), and each physical slot keeps its own channel's end.
- The opening career race `16.1.0` rolls out of `IntroNisDD` on channels `car1` and `car2`. Sample the two authored
  poses at scene vanish and take each speed from its motion over the preceding authored frame. Both channels extend
  past the scene cut. The stock run hands into GO at roughly 33.3 m/s side by side. The remake stages the two cars on
  the road at that cut and starts them rolling at GO, including when the intro is skipped. **[verified]** (stock
  animation and telemetry; see [provenance](../provenance/race-mode.md#10-opening-dday-rolling-handoff)).
  The race driver enters this handoff with its speed request and governor initialized from the carried speed.
  Its first route goal is available before the first released physics tick.
- In Custom Race, use the boss event's `QuickRaceNIS` exactly as its intro player does. The four leading
  cars in the PC run of `14.2.4` match the end of that intro. **[PC observed]**
- Career rivals use the standing intro named by the event, even when it also plays a
  movie. The standard race intros leave the cars on their final physical slots. The five
  finale races use three such scenes, with both slots observed at the start. In particular,
  the two occupied channels in a four-car scene can be in its rear row. **[PC observed]**
- [Dedicated Blacklist starts](nis-handoffs.md) use the two channel ends
  except for the opposed western duel. Keep the planned slot for a missing
  channel. Rolling starts and the NIS shell retain their separate rules.

**The planned grid** (before any intro handoff). **[PC code]** A direction navigator starts at the race
marker facing backwards, weighting the road choice by that heading. Project the start onto the road with the
vehicle projection and measure its sideways offset along the horizontal components of the sampled 3D tangent.
Use the packed horizontal endpoint directions without a corridor inset. At a join keep the previous endpoint
and fit the far end of the next segment to a selectable lane. For each opponent with
no own marker advance that navigator by 7 m, using the original reverse heading to choose the next road.
The car faces back along the cursor's tangent. Add 1.5 m along world up crossed with the car's forward
axis for the first opponent, then alternate sides after every opponent, including those with a marker.
A marker does not advance the navigator. The PC looks up each listed character by slot.
When the remake repeats characters to fill extra slots, leave a forced marker with its first
occurrence. Copying that location can stack cars or put an extra car ahead of the start. **[ours]** The spline parameter advances by distance divided by chord,
so successive car centres need not be exactly seven metres apart.

[PC captures] In seven-car starts the original keeps the car at its planned road position
even on three bends where a vertical tyre ray misses in the remake.
[Ours] Keep the strict ground requirement. When the planned point has no support, try the
higher placement ray there first, then check the cross-section towards the opposite side
in steps of about a quarter metre. Use the first supported point on this deck. This avoids
a full lane change for a small gap in the collision data.

**[ours]** Apply this layout to single-player standing starts with up to six opponents. Use the existing
two-column layout for the extended field, shared grids, rolling starts or a search that cannot complete.
The intro's assigned poses still take priority.

**[ours]** Resolve a generated road position against the loaded collision before placing any car. A valid
position stays put. If the surface is just above the normal placement ray, allow the same extra metre
as a late grid placement. If the original lateral offset falls in a gap, try the other side of the
same road cursor at the same distance. Use that point only with ground within three metres of the
cursor's height. Leave authored car poses, forced positions and non-race respawns alone.

`ForceStartPosition` (10 opponent slots) names a marker the racer
uses instead. In `16.1.1` that marker is `opponent/spawn`, a `carmarker` 109 m ahead of the start **[verified]**; the
observation of the original had a car there during the countdown before the cars were placed and none at the green
light, so a race with an intro grid puts that racer on its channel's end. A rolling start puts the cars on the planned
slots at `InitialPlayerSpeed`.

The grid is checked against the road: each slot is moved to the nearest road ground, as the traffic spawn does; a
slot with no ground is skipped.

## 4. What the car steers at

Racers decide at 30 Hz, two ticks of the 60 Hz simulation, rather than the police
decision rate. This also applies to their stand-ins; see
[ai-simulation-lod.md](ai-simulation-lod.md) section 4. **[decomp]**

The racer think is the cop think without a quarry ([ai-driver-speed-skill.md](ai-driver-speed-skill.md) and the
`ai/cop.rs` think in the rewrite): a look-ahead point on the path to the target (30 m at rest up to 100 m at 100 m/s),
the curvature of the trail, the requested speed from the curvature, the skill and the governor. Differences for a
racer **[decomp]**:

- `race_running` is true, so the pursuit speed cap does not apply; the maximum is the car's own limit.
- While staging (before GO) the speed limit is `lerp(2.5, 3.0, skill)` mph and the car holds on the grid.
- The nitrous rules of section 9 of the speed spec apply.
- Opponents steer round other traffic and other racers through the trail occlusion; they do not avoid the player
  on purpose.

## 5. Reaching a checkpoint

An opponent reaches checkpoint `n` when its position crosses the box ([race-mode.md](race-mode.md) section 3); it
is reported with the same notification as the player's, so the rank list treats all racers alike. After the last
checkpoint it drives to the finish line, then (for a circuit) on to checkpoint 1 for the next lap. When an opponent
finishes, its target is cleared: its race think then asks for a speed of 0, which the gas/brake controller turns
into full brake, so it stops just past the line; its cursor still runs on along the road and it steers at it (or
round the cars ahead) as before, and nitrous is barred. This happens to each opponent at its own finish, while the
race is still running for the others **[decomp, PC code]**. What opponents do once the player has also finished is
not known; they are removed when the race is over. **[ours]** An opponent that is out of the race without having
finished (and the player's car handed to the AI) keeps driving along the road at cruising speed.

## 6. What the rewrite does differently from a plain path

- **Aim past the gate.** A path ends at its goal and a car at the end of a path stops. An opponent therefore drives to a
  point 40 m beyond the gate's centre along the gate's heading, and the gate is crossed on the way (`race/flow.rs`,
  `next_aim`) **[unconfirmed]**. The player's GPS blip and the checkpoint blip use the gate's centre.
- **Far racers keep driving [ours].** The world streams its collision around every AI car
  (`ai/policy.rs`, `residency/traffic_support.rs`), so a racer far from the player is simulated like a near one and
  follows its route. Only a racer whose road is not loaded (it outran the streaming) switches to the stand-in of
  [ai-simulation-lod.md](ai-simulation-lod.md) section 3: the car is moved along the direction to its drive target at
  the stand-in speed of section 3.2 (braking at 30 m/s², speeding up with `lerp(0.5, 1, skill)` of its acceleration, at
  most `lerp(0.75, 1, skill)` of its top speed), level and with no ground (`ai/car/stand_in.rs`,
  `CarSim::place_kinematic`). The direction is chosen once per think, so a car that reaches its target drives past it
  **[decomp]**. Its gates are crossed by that travel, as a driven car's are. Back on its loaded road it is put on the
  ground where it stands, rolling at its stand-in speed. A stand-in is never stuck, but a reverse manoeuvre it was in
  the middle of runs out on the same clock as on the road, backing up at half speed, and the race action then
  restarts **[decomp]**. The straight-line emulation this replaces (a frozen car whose race place slid to each gate's
  centre, then was put back on the road when the player came near) counted gates the car never drove to and could
  finish a race off the route.
- **No gate for a teleport [ours].** The race engine counts no gate for a move longer than 60 m in one tick
  (`RaceConfig::max_move`): a reset, a fall back onto the road or any placement only moves the racer.
- **Stuck racers** reverse with the stuck test and manoeuvre of section 7.1 of
  [ai-driver-control.md](ai-driver-control.md), which says what the racer's race action does meanwhile and how it
  restarts ("Getting unstuck") **[decomp]**.

## Open questions

1. How often a recovery rerolls a shortcut and how the random stream lines up with other racers.
2. The grid spacing and order of the original.

### Markers away from the driving surface

A marker can be far above the road, or just below it. In a recorded circuit the grid was
on the road about 159 m below the race marker **[PC live]**. The first regular placement
ray of the remake starts 2 m above its input and ends 98 m below it. **[ours]** For a
race grid or the gate-to-gate demo, compare the authored placement with the closest
heading-compatible road before requesting placement. If the road is outside the ray's
vertical range or within a metre of its ends, seed the ground check at the road height.
Keep both horizontal coordinates and the original heading. The car still has to find a
drivable collision surface and wait for streaming. A regular placement keeps its original
height and bridge selection. Garage exits and free-roam resets are unchanged.
