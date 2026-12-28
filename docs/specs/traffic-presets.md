# Traffic presets and supported spawn ranges

Reference selects the installed PC experience used for comparisons. Extended
and Custom are remake enhancements, independent of geometry LOD. Sources and
limits: [traffic provenance](../provenance/ai-traffic.md) and
[original spawning](ai-traffic-spawning.md). No original code or assets copied.

## PC reference correction

Static checks of two installed PC executable images agree on a 350 +/-50 m
spawn band, positive velocity projected onto the randomly selected direction,
a final-lane minimum distance of 300 m and a population gate of 20 active
vehicles across classes. The GameCube-derived 200 +/-50 m / 150 m / 10 values
in the older spec are not the installed PC values. The pattern-record maximum
remains ten; it is separate from the active-vehicle budget. Runtime mod patches
and complete Xbox 360 simulation equivalence have not been established.

## Settings

| Policy | Reference (default) | Extended |
|---|---|---|
| Final minimum spawn distance | 300 m | 450 m |
| Random probe maximum, before projected speed | 400 m | 600 m |
| Total active vehicle budget | 20 by default, independent F8 control | Preserved |
| Maximum unseen range | 650 m | 1000 m |
| Minimum offscreen grace | 4 s | 8 s |
| Keep unseen cars and cops on the minimap | off | on |
| Density scale | 100% | 100% |

The Video menu offers Reference, Extended and Custom beside detail options. Custom retains
the current values and directs the player to World > Traffic (F5). Editing an advanced
range value selects Custom. Density and actor budget stay independent of the
range preset and are only exposed in the World panel, which saves them as they change. F8 provides named presets and A/B
comparison. Old files without traffic
tuning keep existing explicit traffic counts and gain Reference range defaults.

The active budget is a ceiling, not guaranteed density: the player, chasing
cops and trailers consume space. Installed neighbourhood type rates, model
share caps and rare-vehicle maxima still apply. The density scale reduces the
context density before its original rate/time/distance tables; pursuit retains
its factor. Zero density stops new spawns without deleting visible actors.
Event density and authored pattern overrides now reach the world adapter.
Percentages scale replenishment and removal lookups, while the actor cap stays
independent. Scripted drag traffic retains its separate adapter. Full actor-budget
accounting and matched route validation remain open.

Use a deterministic 30 Hz simulated-time activation clock and cached models.
Each activation tries one random probe, so failed lane/ground searches wait
at most another 1/30 second while the manager is eligible. The previous
half-second clock, even with four retries, could starve traffic on highways.
The original registration runs roughly every two rendered frames; 30 Hz
matches that cadence at 60 FPS while keeping simulation independent of the
actual rendering rate. This is not a verified high-FPS original schedule.
Disabled traffic resets the clock rather than accumulating a catch-up burst.
Original frame-dependent timing remains a gap. Normal population reuses idle
cars and makes a new one at most every four seconds
([traffic-race-population.md](traffic-race-population.md) section 3); High, Very
High, budgets above 20 and custom fills do not. No startup or live preset change flushes existing
traffic; a race start does. Lower budgets drain through recycling.

## Races

While a race session runs, whatever its kind, traffic uses the Reference ranges
(spawn band, unseen range, offscreen grace, no minimap keeping) and the cars do
not stop for the traffic lights or use indicators, which the original does not
have ([traffic-signals.md](traffic-signals.md)). The player's range preset and
those two settings apply again when the race is released. The
density scale, the actor budget and the population tuning stay the player's own.
The Extended ranges are made for open-world driving: in a race they put new
cars farther up the course and keep passed cars in the shared budget for
longer, which changes how much traffic a race meets. **[ours]**

## Custom population presets

F8 has a separate population selector: Normal uses a 20-slot budget and native
model shares/timers; High uses 40 slots, common-slot filling and 150% common
replenishment; Very High uses 64 slots, filling and 200% replenishment.
These are custom population enhancements, not original density settings.
Selecting a population preset preserves range, context density and patrol options.
Selecting a range preset preserves population tuning. Advanced budget, common
filling and replenishment controls identify other combinations as Custom.
Save/load, named F8 presets and A/B preserve all these fields. Older profiles
get native filling/timers and retain their explicit actor budget.

Filling treats unrestricted models' positive shares as relative weights (a zero
share has weight 100). Reserve limited models' native quota and missing trailer
slots first, then distribute remaining common slots by largest remainders.
Duplicate model names share one quota; any hard limit remains binding.
Limited models retain their original timers, maximum instances and share limits.
Common replenishment scales only unrestricted model timers, bounded to 100-300%.
Context density, pursuit scaling, grounding, spacing and the total actor budget
still apply. Zero context density stops new traffic in every preset. Existing
cars recycle naturally; presets do not immediately fill or flush the world.
Population presets cannot guarantee a count on every road or during pursuits.

## Placement and retirement

Sample the wedge within +/-45 degrees around the focus direction. Add the
positive component of focus velocity projected onto that direction to the
probe distance. Preserve the driven centre's elevation for the road's 3D
closest-point search; flattening it to sea level biases sloping-road projection.
The free-camera focus still lacks a supplied elevation and retains its zero-height fallback.
Apply oncoming probability to this same projection. After
road projection, reject missing support, excessive snapping, final positions
inside the configured minimum and overlapping vehicles, including trailer
spacing. Explicit mod summons retain their deliberate near-player behavior.

Retirement must not overlap the spawn band: sanitize maximum unseen range to
at least spawn maximum plus 200 m. Keep the original density-dependent unseen
distance/time checks, but require configured grace before normal distance,
stuck or maximum-range removal. Visible finite cars, attached trailers and
visible detached parts stay protected. Invalid physics and off-world recovery
remain exceptional cleanup. Pursuit wave retirement remains separate.

The settings are bounded: spawn minimum 150-1200 m, spawn maximum up to
1400 m, unseen range up to 2400 m, grace 4-30 s, total budget up to 64 and
density scale 0-100%. Missing road support rejects activation; distant physics
waits while required collision is loading instead of integrating into a hole.

## Collision support

Request collision independently of colour visibility and custom shadows.
Reuse section workers but parse only collision for traffic requests: no texture
decode, mesh upload or expansion of main-view scenery. Prioritize live actors
and their short predicted paths, then a focus disk covering the spawn band and
projected speed. Prioritize sections near the centre of the forward spawn band,
after live actors, rather than filling the cache with near-player sections
that cannot host a new car. Bound support to 128 extra sections and two requests in flight.
Core scenery loading/readiness remains independent of auxiliary requests.

Collision ownership is shared across colour and traffic residency. Retiring
one owner cannot remove packs another owner still needs. Hand collision to
traffic when a full scenery tile retires, without retaining its GPU resources.
Offscreen support expires with the bounded policy; failures are reported and
never interpreted as valid ground. Mod map packs retain their existing path.

## Validation

Synthetic checks cover settings/profile migration, finite/bounded policies,
presets and menu cycling, projected speed, final-lane range, unseen grace,
visible-car protection and collision ownership across scenery retirement.
Installed checks must exercise real extended-distance ground and cached models
with ordinary shadow support disabled. A stationary screenshot establishes
startup/readiness, not absence of pop-in during a route or a performance claim.

F8 reports actual actors, occupied slots, counts within 150/300/600 m, collision
waits and cumulative activation/rejection counts. Range/grace sliders control
visibility, not density; increasing every slider can reduce nearby encounters.
