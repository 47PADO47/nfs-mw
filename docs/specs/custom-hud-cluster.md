# Custom HUD: the drive cluster as built

The dial at the bottom right of the Custom HUD, in `crates/nfsmw/src/ui/theme/custom/cluster/`. The design rules are in
[../HUD_DESIGN_SYSTEM.md](../HUD_DESIGN_SYSTEM.md), the data in [custom-hud/telemetry.md](custom-hud/telemetry.md). It
replaced a horizontal cluster of plates and bars, which was large, had no character and put five gauges side by side
that differed by their labels only. Evidence: everything here is **[ours]**.

## 1. Slots

One component, `Cluster` (`cluster/mod.rs`), draws the whole cluster from the `Speedometer` slot. The Custom theme
claims `Tachometer`, `GearIndicator`, `Nitrous`, `Turbo` and `Speedbreaker` with `Empty`, so the Original pieces do not
draw under it. The arms are in `hud_component` (`custom/mod.rs`), so a mod theme that declares tokens gets the cluster
too.

## 2. Shape

One dial in dial units (`cluster/frame.rs`): the rev ring has a radius of 46, the arcs reach 55. A dial unit is a HUD
unit at scale 1 and text size 1, and the dial grows with both as one piece. It is about 103 high (232 px at 1080p) and
stands on its own dark disc with a worn edge (`art::GRIT`), so nothing on the road runs through the figures.

| Part | File | What it shows |
|---|---|---|
| the speed | `speed.rs` | the raw speed, floored, in the stencil, with the unit under it |
| the rev ring | `revs.rs` | 46 ticks from 126 degrees over 222: white, longer towards the red line, longer again past the shift point, `danger` past the red line |
| the gear | `speed.rs` | `R`, `N` or the number on a leaning tag over the ring's open end |
| nitrous, speedbreaker | `arcs.rs` | two arcs outside the ring, each with its own colour, side and end |
| the advanced row | `advanced.rs` | rpm, boost, engine load, lateral g and the tyres, over the dial |

The boost has no gauge of its own: it is a number in the advanced row, only with `has_turbo`.

## 3. What it answers to

- **Shift point.** `shift_light`, or a manual box with rpm at or past `shift_up_rpm`: the gear's tag fills with the
  accent and the ring flashes white once.
- **Red line.** The last ticks are `danger`; unlit they stay faintly red, so the place of the red line is always
  visible.
- **Nitrous.** Hidden without `has_nos`. Its arc drains as it burns, and its light lies behind the figure meanwhile.
- **Speedbreaker.** The same on the other side, in violet. In free roam it hides after resting full and unused for 3 s
  and returns as soon as it is used or drains.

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
advanced row's missing fields. `cluster/tests.rs`: the parts drawn per state, the ring's colours and lengths, the arcs
with and without the part, the dial's place on the safe area.
