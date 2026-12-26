# Custom HUD: the drag strip

How the Custom look draws a drag race. Who shifts, what a shift is worth and how the engine heats up are the drive
simulation's ([../race-mode.md](../race-mode.md), `libs/blackbox-vehicle/src/drivetrain/powertrain/drag.rs`). This page is
about what the player sees. Evidence: everything here is **[ours]** unless marked.

## 1. What is shown

The original has a HUD of its own for a drag race (`HUD_Drag.fng`): a large rev counter with a light for the shift, the
engine's heat, nitrous, gear and speed, the call that rates each shift, the place and the clock. It has no map, no
leaderboard and no distance **[verified]**. Custom shows the same, and no more by default:

| What | Where |
|---|---|
| the shift lights, the heat, the call | in one small column over the road, slot `DragInstruments` (35), `custom/drag.rs` |
| revs, gear, nitrous, speed | the gauge in its corner, 1.3 times as large ([../custom-hud-cluster.md](../custom-hud-cluster.md)) |
| place and clock | the race strip ([race.md](race.md) section 3) |
| distance and leaderboard | only with the Advanced preset |

The map's corner stays empty, so the radio card stands on the foot of the screen.

## 2. The shift lights

Ten upright lamps in a row, 52 units over the middle of the screen. They come with GO: on the line there is no shift to
time, and dark lamps under the count would only be in its way. They fill in pairs from both ends as the revs climb to
the window of the next gear (`DragReadout::window`):

| Lit | When | Colour |
|---|---|---|
| none to 2 pairs | the last 24 % under the good revs | white |
| 3 and 4 pairs | the shift would be good | `police` (blue) |
| all 5 | the shift would be perfect | `success` (green), with a light behind the row |
| all 5, blinking 0.32 s of every 0.6 s | past the red line | `danger` |

The colour is the gearbox's own verdict (`DragReadout::potential`), never one the HUD works out. On the line and during a
shift there is none and the row is dark. The top gear has no window; there the row only warns past the red line. The gauge
marks the same window on its ticks in the same colours, and its gear takes the verdict's colour.

## 3. The heat

A bar under the lamps with the engine's sign, only while there is heat. It is amber, turns red at half, where a tick marks
the start of the danger, and pulses from there. At its end the engine is lost.

## 4. The call

The game's own words for the last shift, over the lamps, for 1.9 s as the original's scripts **[verified]**: `Early Shift`,
`Good Shift`, `Perfect Shift!`, `Over Rev`. A shift up from a forward gear is rated once (`custom/drag/calls.rs`).

A soft dark shade with no edge lies behind the lamps, and another behind the call while it is up, so both stay readable over
a bright sky and over road signs.

## 5. What it answers to

- **Gauges off:** no lamps, heat and call, and no gauge but the speed.
- **Race Information off:** no strip, and no speed in the gauge **[exe]** ([../player-options.md](../player-options.md)).
- **Opacity, text size, high contrast** as everywhere. With motion reduction nothing pulses, blinks or lands.

Fixture: `--hud-scenario drag`, which steps through all four kinds of shift.
