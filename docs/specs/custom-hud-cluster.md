# Custom HUD: the drive cluster as built

The speed panel at the bottom right of the Custom HUD, in `crates/nfsmw/src/ui/theme/custom/cluster/`. The design rules
are in [../HUD_DESIGN_SYSTEM.md](../HUD_DESIGN_SYSTEM.md), the data in
[custom-hud/telemetry.md](custom-hud/telemetry.md). It replaced a round dial, which looked like another game's next to the
slabs of the menus. Evidence: everything here is **[ours]**.

## 1. Slots

One component, `Cluster` (`cluster/mod.rs`), draws the whole cluster from the `Speedometer` slot. The Custom theme
claims `Tachometer`, `GearIndicator`, `Nitrous`, `Turbo` and `Speedbreaker` with `Empty`, so the Original pieces do not
draw under it. The arms are in `hud_component` (`custom/mod.rs`), so a mod theme that declares tokens gets the cluster
too.

## 2. Shape

One leaning panel of 164 by 86 panel units (`cluster/frame.rs`), with a slash at its outer side. A panel unit is a HUD
unit at scale 1 and text size 1, and the panel grows with both as one piece (194 px high at 1080p). It is solid, so
nothing on the road runs through the figures. Its rows, from the top: the revs, the speed with the gear beside it, and
what there is to spend.

| Part | File | What it shows |
|---|---|---|
| the speed | `speed.rs` | the raw speed, floored, in the stencil, with the unit under it |
| the revs | `revs.rs` | 32 ticks: white, taller towards the red line, taller again and in the accent past the shift point, `danger` past the red line |
| the gear | `speed.rs` | `R`, `N` or the number on a tile |
| nitrous, speedbreaker | `charges.rs` | along the foot: one solid bar, and five beats |
| the advanced row | `advanced.rs` | rpm, boost, engine load, lateral g and the tyres, on a panel of its own over the first |

The boost has no gauge of its own: it is a number in the advanced row, only with `has_turbo`.

## 3. What it answers to

- **Shift point.** `shift_light`, or a manual box with rpm at or past `shift_up_rpm`: the gear's tile turns red
  and the row flashes white once.
- **Red line.** The last ticks are `danger`; unlit they stay faintly red, so the place of the red line is always
  visible.
- **Nitrous.** Hidden without `has_nos`; the beats then take the whole foot. The bar burns white-hot, thicker and with a
  light while it drains, and refills dimmed behind a bright end.
- **Speedbreaker.** The same in violet. In free roam it dims after resting full and unused for 3 s and is back at full
  strength as soon as it is used or drains. It is not taken away: that would leave a hole in the panel.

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
advanced row's missing fields. `cluster/tests.rs`: the parts drawn per state, the ticks' colours and heights, the
nitrous with and without the part, the panel's place on the safe area.
