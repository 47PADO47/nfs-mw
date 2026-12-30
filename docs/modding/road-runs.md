# Open-road drivers in nfsmw.races 0.4

An offline mod can place a driver on a road and give it a GPS destination without moving the player.
Use this for rolling runs where the traffic, any pursuit that starts during the run, and the world stay live.
The host supplies the car, navigation, contact with the finish and a single save operation. The mod scores the run.
This does not register a career event or a race record.

Require `"nfsmw.races" = "0.4"` in `[requires.interfaces]`. In a scene tick, use
`ctx.nfsmw_races()` with `nfsmw_modding::sdk::NfsmwExt`. The two appended calls are
`races.road_state()` and `races.road_order(&order)`. Records and constants are in
`nfsmw_modding::abi::road`. Use `RoadOrder::new(order::SPAWN)` and fill the fields for that action.
Text uses `BbName::new` (up to 128 UTF-8 bytes), positions use render space. See
[Street Challengers](../../mods/street-challengers/README.md) for a complete client.

## One order per frame

The first read subscribes to the next world update. A read returns the last published frame.
A successful write queues one order. The scene checks eligibility again when applying it.
A second order in the same frame, an order in the wrong phase or a different owner gets `NotReady`.
An invalid value gets `Arg`. Other mods see `BUSY` while a driver belongs to another mod.

| Phase | What to send |
|---|---|
| BLOCKED | Wait for solo free roam, outside entry zones, the prologue, movies, loading, events and pursuits. |
| READY | SPAWN with a car id, signed road offset (8 to 300 m in magnitude, negative behind), skill (0 to 1) and speed (0 to 100 m/s). |
| LOADING | Wait for a safe space and the car model. After 24 seconds the host gives up. |
| CRUISING | CRUISE with speed and lights (0 automatic, 1 off, 2 on). Supply a title and line for an Interact prompt. START chooses a route of approximately `meters` (500 to 16000) ahead. |
| RUNNING | DISPLAY with a title and changing line, or FINISH with cash and added heat (0 to 4). A chase may continue through the finish. |
| DEPARTING | The previous car is driving away. Wait for READY. |
| SAVED | The result was consumed. With no career the run is practice and nothing is paid. |
| FAILED | Model, placement, route or settlement failed. No payment. Wait for READY before retrying. |

The 0.3 records extend 0.2. SPAWN accepts `style` (0 stock, 1 to 8 stable combinations of
installed aftermarket parts) and `performance` (0 stock, otherwise a minimum rating up to 1,
capped at 0.035 above the player's lowest rating before applying normal race matching). The car also matches any Junkman parts the player has where its catalog allows them.
The host tries the requested offset first
and looks for a clear road outside the camera and mirror. A positive `marker_radius` (up to 2000 m)
shows a mint marker within that range while cruising and a race arrow throughout the run. The arrow follows
the live car's heading. Zero leaves the marker to the caller. One fixed course feeds both maps, the direction arrow and the road trail.
The destination is always the finish. Both cars progress through the route independently,
and closed district roads stay closed.

START and DISPLAY accept `catch_up` and `ease_off`. Each is a fraction from 0 (off, the
default) to 1 (ordinary career strength). Supply both on every DISPLAY. The first scales
positive help when the driver is behind, the second scales the slowdown when ahead.
The existing career tables use the active profile's adaptive setting or neutral in practice.
These orders never update that setting. Both offsets clear at the end of the run.

START accepts `base_boost` from 0 (default) to 1. It adds skill on top of catch-up,
ramping in over the first five seconds. Skill above 1 feeds the same capped engine,
drag and downforce assistance used by race drivers. It never sets a car's speed.

START can also supply `avoid`, two optional circles in [map x, map y, radius] order.
A radius of zero disables a circle. Up to 2000 m is allowed. Route selection prefers
another road when possible. This never changes the road network or closes a district.

Use `blocked` on START to rule out up to three directed segments. Each pair holds a
road segment id and a direction mask. Use 1 toward node 0, 2 toward node 1, 3 for both
or 0 to ignore the entry. Only the course selection sees these exclusions. If no
eligible course exists the run reports FAILED.

The maps and trail use the main roads found by the game's shortcut search.
The search considers markers from multiple events. When excluding another shortcut
would add more than 25% or 250 meters to a leg, the guide keeps the last shorter option.
Marked branches count on the same distance scale. A driver can still reach
the finish from another road without touching every internal waypoint.
Only movement across the finish line counts. A reset cannot sweep through it.

On START, `recovery_delay` (6 to 60 seconds, 0 to disable) allows a driver
making no forward progress to restart behind their current position. Both
positions must be distant and outside the player's view and mirror.
The `wrong_level` mask reports cars on a different deck from the course
(bit 0 player, bit 1 rival). Sustained travel on a wrong deck permits
recovery after half the delay and cannot earn forward progress. Only simulated
driving time counts toward the delay. The fallback yields when the driver is
making progress again, including while recovering ground after reversing.

CLEAR sends the driver away without paying. The driver also leaves after FINISH.
In free roam, a departing car must stay at least 260 m away and out of view for 1.5 seconds
before its slot can be reused. Keep submitting orders while cruising and running.
Three seconds of silence releases a loaded car. Closing the world or starting another event drops the run.
A new run cannot claim an old result. A career payment updates cash and the active car's heat in the same
native profile replacement, even with autosave off. Stored heat is capped at five. The live heat changes
after a successful save. No save extension is required.

## Reading the road

`RoadState` reports `dt` (seconds), player speed (m/s), career presence and live heat.
When a car is present, `position` is the AI car, `gap` is the straight-line separation in meters,
`ahead` is the signed distance along the player's forward axis (positive ahead)
and `accepted` indicates a press while the prompt was up. In a run, `length` is the actual road
distance. `progress` and `deviation` are distances along and away from the route, player first.
`crossed` latches the first car across the finish line (1 player, 2 AI, 0 neither).
A mod may finish early based on a lead or a clock. Resetting the player during a run keeps the
course, clock and opponent, and places the car back along the route facing the finish.
A teleport beyond the race movement limit cancels the run.
The previous GPS guide returns when the driver is released.

## Rolling starts and stakes in 0.4

The records are size-prefixed. The new fields default to zero for existing callers.
`RoadState.stage` is the current Blacklist bin (15 early to 1 late) and `balance`
is cash on hand. Both are zero outside career mode.

Set `RoadOrder.countdown` to 3 on START for a rolling start. The line appears
immediately. During RUNNING, `RoadState.countdown` is 4 while matching pace,
then counts down from 3. Keep sending DISPLAY. Wait until it reaches 0 to score.
At GO both progress counters start at zero. Distances are relative to each
driver's starting station and share the remaining length to the physical finish.
Failing to line up or driving off course during the countdown cancels without cost.

For a paid run, advertise the terms before accepting. START must include
`cash` (net prize), `stake` (cash lost), `heat` (increase on either result)
and the countdown. A stake must be affordable at acceptance and at GO.
On FINISH send exactly the agreed prize and heat for a win, or the agreed
stake and heat for a loss. Send zeros for a draw. A second settlement is refused.
After GO a deliberate exit, restart, CLEAR, entry into another event, loading a
profile or getting busted forfeits the wager. The game makes no advance debit.
A process crash, failed start, missing driver or failed save creates no debt.
An instant start has no stake. The older reward-only FINISH remains available.

START can use a third preference circle in `extra_avoid` and set `turn_penalty`
(0 to 10) to weight sharp turns on the driver's line. A candidate incurs this
cost for each bend of at least 70 degrees in 30 m after a straight approach.
If every road has a tight bend the search still chooses a route.

## Optional local timing

Set `NFSMW_ROAD_LOG_DIR` to a directory to record one local JSON Lines file per accepted run.
The header includes the START title, vehicle ids, skill, performance settings, starting assistance and route length.
Samples report both positions, speeds, distances, deviations and the player's signed lead in meters every
half second, at route transitions, sharp speed drops and each finish crossing. Opponent controls,
target speed and the last physics step's surface contact (kind and impulse per mass) help explain
slowdowns. A contact between samples can be missed. The contact magnitude is an impact notification,
not necessarily speed lost. Object notifications without a surface label can report PropRigid.
Compare `step_mps` (speed before and after the last physical step), `gear`, `sim_seconds`
(physics time) and `recovered` (off-screen placement since the last sample). A time stays null for a car that never crosses, including an outrun
that ends early. The second driver has up to 20 seconds to finish after the result.
On successful FINISH, a separate `result` row records the mod's FINISH line.
Leaving the world ends timing. No files are created by default.
