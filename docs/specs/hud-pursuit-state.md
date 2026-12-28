# Pursuit HUD states and authored geometry

This contract corrects the free-roam radar placement and binds the installed
busted/evade meter. It is written before the corresponding implementation.

## Evidence

- **[decomp]** [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw), CC0,
  `Frontend/HUD/FeRadarDetector.cpp` and `FePursuitBoard.cpp`: radar backing
  selection, script states, signed meter formulas and fixed fill edges.
- **[verified]** Installed `HUD_SingleRace.fng`: object identities, parentage,
  original widths, pivots and script keyframes. No extracted assets are shipped.
- **[binary]** The original PC radar update, its local-player target feeder and
  pursuit-board update were checked against their native instructions. They
  confirm the backing/script split, target geometry, LED threshold and signed
  meter formulas below. These are static/native-isolation results; matched
  gameplay comparison remains required.

## Heat progress around the minimap

**[binary]** The PC heat-meter update confirms that the ring shows the fractional
part of the current heat, while its `xN` label shows the integer part. The first
half-mask (`0x862824c9`) rotates from175 to0 degrees over fractions0 to0.5; the
second (`0x4b2cbe1b`) remains at175 until0.5, then rotates to0 by1.0. At the next
integer both masks reset and the multiplier increments. These are mask rotations,
not rotations of the images or minimap. Preserve the authored pivots/textures.

The multiplier group (`0x7f91da62`) selects script `0x41e1fedc` below fraction0.5 and `INIT` at/above
0.5. The icon (`0x6f85ed55`) uses `0x77031c70` for positive heat through fraction
0.75 and `0xda600155` above0.75; non-positive heat selects `INIT`. Hide the
multiplier below heat1. The group's two `0xa81a2028` string layers carry the
same xN text; scripts belong to their group. The two arcs belong to their separate authored group
`0xb0f63386`, which must be eligible alongside `Heat_Meter_Group`. They must not
remain held hidden once this feed is bound. This meter cannot change pursuit
heat, growth timing or the selected cop wave.

The CC0 `FeHeatMeter.cpp` is marked unsolved and its second-half expression is
incomplete below0.5; native instructions confirm that this half stays empty there.

## Radar target and sweep

The native feeder selects the nearest eligible live ground police vehicle
within 300 metres and a 45-degree cone about the player's forward direction.
Distance and the normalized direction use the complete 3D displacement, so
an elevated road is eligible when it remains inside that cone. The feeder has
neither a separate deck-height limit nor a line-of-sight ray test. Helicopters
and inactive/destroyed units are excluded. The ground-vehicle distance test
includes the 300-metre boundary.

The forwarded range is `clamp(distance / 300, 0, 1)`. Direction magnitude is
`acos(clamp(dot(normalized_forward, normalized_delta), -1, 1))`, signed with
the player's lateral vector. The HUD feed uses left-positive radians and the
presenter converts to its clockwise screen orientation. The remake currently
derives lateral orientation from forward and world-up; full roll-sensitive
side-vector parity remains unverified.

Each detector HUD update increases LED reveal by 0.1, capped at 1. The first
cycle starts when a target appears. When its elapsed time exceeds
`max(normalized_range, 0.1) * 1.5`, restart the timer at the current time and
reset reveal to 0.3. Do not retain overshoot or replace this with a fixed
units-per-second ramp: the original reveal ramp depends on HUD update rate.
With no target, both masks reveal zero and the timer is unset; the stored
reveal amount is retained until the next update/cycle. The detector
clicks once at each restart of the timer, so it clicks faster as the target
comes nearer (every 0.15 to 1.5 seconds), and not when the target first
appears **[binary]**. The sound is in [frontend-audio](frontend-audio.md#cues-the-hud-plays).

A speed camera is a target too, with the same range and cone, and is looked for before the cops
**[binary]**: in free roam the career's active speed traps, in a speed trap race the traps of the race
that still count, and in every other race none. The nearest one inside the cone is taken; then a cop
replaces it only when it is strictly nearer. The detector works in a race as it does in free roam, so the
race's police reach it. It is silent in a pursuit until the cool-down, cameras included.

For a camera the arrow, its icon and both light strips select the orange script `0xfa44e387`
(255, 174, 64); for a cop, or nothing, they select `INIT` (194, 242, 66).

The rewrite gathers the cameras in `scenes/world/detector.rs` and picks the target in
`scenes/world/ai/radar.rs`; `RadarHud::target` tells every look which of the two it is.

## Radar placement

The radar has two authored layouts. With the rear-view mirror visible, hide the
standalone backing `0x839e7d77`, show mirror backing `0x9ee06631` with `APPEAR`,
and select `INIT` on radar group `0x062743f5`. Without the mirror, hide the mirror
backing and select `APPEAR` on the standalone backing and radar group.

The standalone group's `APPEAR` track settles at `(5,-178,53)` in parent space;
its backing settles at `(6,-181,93)`. Both inherit parent `0xab9c1d4d` at
approximately `(-6.5,-19.9473,92.5227)`. On the 480-unit canvas this places the
standalone detector near the top, around y=40. The mirror layout deliberately
uses another position. Do not add offsets to these installed transforms.
The standalone backing's settled authored alpha is 200; the presenter must
preserve it rather than applying the old mirror-opacity compensation.

While actively pursued, hide the detector group and standalone backing using
their authored exit/hide scripts. Retain the mirror backing when the mirror is
enabled. Free roam and actual cooldown restore the appropriate layout. An
absent target hides the direction arrow and resets both LED mask widths to zero.
An active pursuit suppresses the target even if a stale target arrives in the
HUD feed. Full view eligibility remains a separate open issue.

## Signed busted/evade meter

The world supplies a signed display value `t` in [-1,1], plus an explicit
cooldown state and the separate cooldown fill fraction. Positive values fill
the busted side; negative values fill the evade side. The cooldown fill is not
the signed display value and must not be used to infer the pursuit phase.

The five installed images are `0xe0e0169b`, `0x8eeebd33`, `0x47a4e2a9`,
`0x8e3653a6`, `0x30f39a6f`, under meter group `0x7b422ba3`. Their width shares:

| Segment | Share of installed width | Fixed edge |
|---|---|---|
| 0 | `max(2*(t-0.5),0)` | right |
| 1 | `0.9` above 0.5; `2*t-0.1` above 0.1; otherwise zero | right |
| 2 | full width; pulse only for `-0.1 < t < 0.1` | unchanged |
| 3 | `1` below -0.5; `-2*t-0.1` below -0.1; otherwise zero | left |
| 4 | `max(-2*(t+0.5),0)` | left |

Segments 0 and 4 select the authored flashing script `0x026ded57` beyond their
respective +/-0.5 thresholds, otherwise `INIT`. Segment 2 uses `0x03826a28` near
zero and `SHOW` elsewhere. The meter and cooldown groups use the installed
`APPEAR`, `LEAVE`, and paired transition tracks `0x92975065` / `0x13f51124`.
The paired exit retains alpha 255 and collapses the group's local Y scale to
zero; it does not clear the runtime visibility flag. The paired entrance
restores Y scale to one. Settled phase checks therefore inspect presented
triangle area as well as opacity, rather than assuming a hidden flag.
Apply dynamic fill geometry after evaluating scripts so a restarted track
cannot overwrite a newly calculated width or fixed edge for one frame.

## Acceptance

- Installed transforms settle at the measured standalone and mirror positions;
  mirror toggles and chase/cooldown transitions accumulate no offsets.
- Presenter vertices retain the standalone backing's authored alpha 200.
- At 4:3, 16:9 and ultrawide sizes the standalone detector remains centered near
  the top; it does not inherit left/right HUD context offsets.
- Stale radar targets do not resurrect the detector during active pursuit.
- Targets behind the player or outside the 45-degree cone are rejected, while
  elevated targets inside the cone and exactly 300 metres away remain eligible.
- LED reveal advances once per HUD update and resets to 0.3 only after the
  native period is crossed, including restart and no-target behavior.
- Signed values -1,-0.75,-0.5,-0.1,0,0.1,0.5,0.75,1 preserve the correct fixed
  edges and authored original widths, including after flash scripts restart.
- The cooldown group follows explicit cooldown state and fills from its left
  edge. A small evade share alone does not activate the cooldown layout.
- Settled active meter/cooldown descendants present nonzero-area triangles;
  the outgoing group's descendants present no nonzero-area triangles after
  the authored scale-collapse transition.

## Race and pursuit displays

Select the board from the kind of event and play mode. An ordinary race
uses its position, race clock and standings, even if a chase begins or the
police lose sight of the player. Keep the pursuit timer, bounty row,
cooldown meter, backup timer and milestone panel off that screen.
This includes the opening career sprint with scripted police. In free roam
and in a dedicated pursuit event the chase owns that space. The countdown,
police radar, heat, separate arrest meter and pursuit simulation are independent.
A race ending or restarting must not leave the previous board visible under
the radar's parent group. See the [context evidence](../provenance/ai-pursuit-context.md).
