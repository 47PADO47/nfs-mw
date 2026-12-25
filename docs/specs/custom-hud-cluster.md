# Custom HUD: the drive cluster as built

The round gauge at the bottom right of the Custom HUD, in `crates/nfsmw/src/ui/theme/custom/cluster/`. The design rules
are in [../HUD_DESIGN_SYSTEM.md](../HUD_DESIGN_SYSTEM.md), the data in
[custom-hud/telemetry.md](custom-hud/telemetry.md). It replaced a leaning panel, which was harder to read at speed and too heavy in the dark (the owner, 2026-12-25). Evidence: everything here is **[ours]**.

## 1. Slots

One component, `Cluster` (`cluster/mod.rs`), draws the whole cluster from the `Speedometer` slot. The Custom theme
claims `Tachometer`, `GearIndicator`, `Nitrous`, `Turbo` and `Speedbreaker` with `Empty`, so the Original pieces do not
draw under it. The arms are in `hud_component` (`custom/mod.rs`), so a mod theme that declares tokens gets the cluster
too.

## 2. Shape

A circle with a radius of 58 dial units (`custom/dial.rs`), as large as the minimap in the other corner and with the same
ring. A dial unit is a HUD unit at scale 1 and text size 1, and the dial grows with both as one piece (261 px at 1080p).
Nothing on it leans. It stands on a soft shade that is dark in the middle and gone just past the ring; with high contrast
on a solid disc.

| Part | File | What it shows |
|---|---|---|
| the speed | `speed.rs` | the raw speed, floored, in the stencil, with the unit under it |
| the revs | `revs.rs` | 48 ticks round the face from lower left to lower right: white, longer towards the red line, longer again and in the accent past the shift point, `danger` past the red line, with a light on the last lit one |
| the gear | `speed.rs` | `R`, `N` or the number under the speed |
| nitrous, speedbreaker | `charges.rs` | the ring's left and right side, each filled from its sign at the foot to the top |
| the advanced row | `advanced.rs` | rpm, boost, engine load, lateral g and the tyres, bare text over the dial |

The boost is a fine arc over the digits, filled at 20 psi, and a number in the advanced row; only with `has_turbo`.

## 3. What it answers to

- **Drag race.** The dial is 1.3 times as large. The ticks of the next gear's window are blue where a shift is good and
  green where it is perfect, and the gear takes the colour of the gearbox's verdict ([custom-hud/drag.md](custom-hud/drag.md)).
  Race Information takes the speed away there and Gauges the rest ([player-options.md](player-options.md)).
- **On the line.** The band of a perfect start is an arc behind the ticks (`launch.rs`), solid while the revs are in it, with a
  needle at the revs ([custom-hud/telemetry.md](custom-hud/telemetry.md) section 4).
- **Shift point.** `shift_light`, or a manual box with rpm at or past `shift_up_rpm`: the gear turns red
  and the row flashes white once.
- **Red line.** The last ticks are `danger`; unlit they stay faintly red, so the place of the red line is always
  visible.
- **Nitrous.** Hidden without `has_nos`. The arc burns white-hot, thicker and with a
  light while it drains, and refills dimmed behind a bright end.
- **Speedbreaker.** The same in violet. In free roam it dims after resting full and unused for 3 s and is back at full
  strength as soon as it is used or drains. It is not taken away: the ring would lose a side.

## 4. State

The theme builds a new component every frame, so what animates lives in `ClusterMemory` (`cluster/memory.rs`), which
the feed cell carries and every clone shares. It steps once per frame, keyed on `elapsed_s`.

- **Spring:** critically damped, integrated with its exact solution, so any frame time is stable and a step from rest
  never overshoots. Its angular frequency is `5.834 / Motion::speed_spring` (60 ms), which settles a step to 2% in
  60 ms. The digits do not use it.
- **Pulse:** fires on the rising edge of its condition and not again until the condition has been off. With motion its
  level falls from 1 to 0 over `Motion::pulse` (400 ms); under motion reduction it is 1 for that long.

## 5. Tests

`cluster/logic_tests.rs`: the spring, the pulses, the memory's step per frame, the speedbreaker's rest, the rev bands
with and without a shift point, the shift cue for automatic and manual, the gear letters, the digits in both units, the
advanced row's missing fields. `cluster/tests.rs`: the parts drawn per state, the ticks' colours and lengths, the
nitrous with and without the part, the dial's place on the safe area.
