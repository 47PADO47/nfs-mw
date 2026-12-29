# Open-road drivers in nfsmw.races 0.2

An offline mod can place a driver on a road and give it a GPS destination without moving the player.
Use this for rolling runs where the traffic, any pursuit that starts during the run, and the world stay live.
The host supplies the car, navigation, contact with the finish and a single save operation. The mod scores the run.
This does not register a career event or a race record.

Require `"nfsmw.races" = "0.2"` in `[requires.interfaces]`. In a scene tick, use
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
| READY | SPAWN with a car id, signed road offset (8 to 200 m in magnitude, negative behind), skill (0 to 1) and speed (0 to 100 m/s). |
| LOADING | Wait for a safe space and the car model. After 12 seconds the host gives up. |
| CRUISING | CRUISE with speed and lights (0 automatic, 1 off, 2 on). Supply a title and line for an Interact prompt. START chooses a route of approximately `meters` (500 to 8000) ahead. |
| RUNNING | DISPLAY with a title and changing line, or FINISH with cash and added heat (0 to 4). A chase may continue through the finish. |
| SAVED | The result was consumed. With no career the run is practice and nothing is paid. |
| FAILED | Model, placement, route or settlement failed. No payment. Wait for READY before retrying. |

CLEAR drops the driver without paying. Keep submitting orders while cruising and running.
Three seconds of silence releases a loaded car. Closing the world or starting another event drops the run.
A new run cannot claim an old result. A career payment updates cash and the active car's heat in the same
native profile replacement, even with autosave off. Stored heat is capped at five. The live heat changes
after a successful save. No save extension is required.

## Reading the road

`RoadState` reports `dt` (seconds), player speed (m/s), career presence and live heat.
When a car is present, `position` is the AI car, `gap` is the straight-line separation in meters
and `accepted` indicates a press while the prompt was up. In a run, `length` is the actual road
distance. `progress` and `deviation` are distances along and away from the route, player first.
`crossed` latches the first car to touch the destination (1 player, 2 AI, 0 neither).
A mod may finish early based on a lead or a clock. A teleport beyond the race movement limit cancels the run.
The previous GPS guide returns when the driver is released.
