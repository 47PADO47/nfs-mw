# Custom HUD: the telemetry cluster

The panel in the bottom-right of the content box: speed, gear, revs, nitrous and speedbreaker, and an optional advanced
row. Its shape, and how each part looks, is [custom-hud-cluster.md](../custom-hud-cluster.md)
(`crates/nfsmw/src/ui/theme/custom/cluster/`); this page has the data and the rules. Index: [README.md](README.md).

## 1. Order

What the eye needs at speed comes first: the speed, then the gear and the revs, then what there is left to spend. The
speed is the most prominent permanent instrument. Nothing is drawn for a part the car does not have.

## 2. Data

All values come from `HudState` through `CustomFeedCell`. Fields added in PR 3a are marked.

| Value | Source | Missing |
|---|---|---|
| speed | `HudState::speed`, shown with `display_speed()` (whole units, floored) | never missing while driving |
| unit | `speed_units` setting (`SpeedUnits::Metric` / `Imperial`) | |
| rpm, `max_rpm`, `red_line` | `HudState` | |
| `shift_up_rpm` (PR 3a) | `Powertrain::shift_points()` for the current gear | `None`: the amber band starts at 0.85 of `red_line` |
| the perfect start's revs | `HudTelemetry::launch_band`; `HudState::perfect_launch_range` says the revs are there | `None`: the car is not on the line |
| gear, `shifting`, `shift_light` | `HudState` | |
| nitrous | `has_nos`, `nos`; `nos_burning` (PR 3a) | hidden when `!has_nos` |
| speedbreaker | `speedbreaker`, `speedbreaker_active` | |
| boost | `has_turbo`, `boost_psi` | hidden when `!has_turbo` |
| `throttle` (PR 3a) | engine load, `Powertrain::throttle()` (`blackbox-vehicle`) | `None`: not shown |
| `lateral_g` (PR 3a) | derived from the vehicle's velocities | `None`: not shown |
| tyres (PR 3a) | per-wheel `TireState` (`blackbox-vehicle`) | `None`: not shown |

## 3. Speed

- **Digits:** the stencil, tabular ([typography.md](typography.md) section 5). The value is the raw speed floored,
  exactly as `display_speed` does, so the digits never lag.
- **Unit:** `KM/H` or `MPH` from the catalogue (`hud.ftl`), beside the digits.
- **Unit conversion** follows the existing `SpeedUnits` rules.

## 4. Revs and gear

- **Revs:** a round of ticks from 0 to `max_rpm`. A tick past the shift point (`shift_up_rpm`, or 0.85 of `red_line` without
  one) is taller and in the accent; past `red_line` it is `danger` as well. So the bands read by shape, not by colour alone.
- **The perfect start**, while the car waits on the line in first gear, in a normal race and on the drag strip: the band of
  revs that earns it ([../player-launch.md](../player-launch.md)) is an arc behind the ticks, which ends where the band ends
  and not at whole ticks, with a line at each end. It is there before the revs are. A thin needle shows the revs themselves,
  without the row's spring. With the revs in the band the arc goes from a faint tint to a solid, thicker band with a light
  round it and dark ticks on it, so it reads without its colour. All of it is gone as the car leaves the line. Until then
  no shift is cued, and the drag strip's shift window is not marked. The Original colours its needle in the band.
- **Gear:** `R`, `N` or the number. While `shifting` the digit is dimmed.
- **Shift cue:** shown when the gearbox wants the next gear (`shift_light`), or the player drives a manual box
  (`Transmission::Manual`) and rpm is at or past `shift_up_rpm`. It is steady while the condition holds (no blinking)
  and one `pulse` marks its start.

## 5. Nitrous

- An arc in `nitrous` up the left side of the ring, hidden entirely when the car has none (`!has_nos`).
- Charge changes animate with the `speed_spring` spring, so refills and burns glide. The end of the arc is always the
  charge itself. What was just burnt stays behind it as a pale trail for a moment.
- **Moments**, each 0.5 s and told once: full again (a light runs up the arc and its sign gives a small jump) and spent
  (the empty arc blinks once). A spent arc stays broken into short pieces under a dim sign until there is charge. A dip
  that never went under 97 percent is no refill.
- **Activation:** one `pulse` on the rising edge of `nos_burning`. While the burn continues the bar shows depletion
  only; the pulse does not repeat until `nos_burning` has been false. With motion reduction the pulse is a static
  highlight of the same length.

## 6. Speedbreaker

An arc in `speedbreaker` up the right side of the ring, across from the nitrous. It comes in eight slices, as the nitrous
is one: in use the slice that is running out is lit and the others stand still. It has the same two moments. In free roam it dims 3 s after it is full
and not active, and is back as soon as it is used; in races and pursuits it stays bright. **[ours]**

**While it runs, the HUD makes way for one bar** (`custom/speedbreaker.rs`, slot `Speedbreaker`), as in the original
**[install]**:

- `HUD_SingleRace.fng` answers the Speedbreaker's fade-out message in six groups, which hold everything it draws: the
  minimap with its icons, the panel round it, the gauge with the race panels, the mirror's frame, and the middle with the
  radar, the pursuit panel, the busted, evade and cooldown bars and the message line. Each fades in 600 ms while the bar's
  group comes in, and back when the Speedbreaker ends.
- `HUD_Drag.fng` does the same with the rev counter, the panels and the shift light. Its message line stays.

Custom fades the same: every HUD slot, the world markers and the notifications too, with the messages staying in a drag
race. The radio card is not part of that package and stays. The original starts its scripts again on every press; here one
level runs between the two, so a quick tap turns round half way **[ours]**.

The bar stands at the bottom centre, over the place of the chase's bars: the Speedbreaker's sign on a tile and one bar in
four parts that runs down to its left end, its end burning white. From a charge of 0.3 on, as in the original, it blinks in
`danger`.

## 7. Boost

A fine arc over the digits, filled at 20 psi, and a number in the advanced row; only with `has_turbo`.

## 8. Advanced row

Shown with the Advanced preset or `[custom_hud] advanced_telemetry = true`. Each field is drawn only when its value exists;
absent metrics leave no gap and no placeholder.

| Field | Format | Shown when |
|---|---|---|
| rpm | `4200 rpm` | always while driving |
| boost | `12.4 psi` | `has_turbo` |
| engine load | `78%` | `throttle` is `Some` |
| lateral acceleration | `0.9 g` | `lateral_g` is `Some` |
| tyres | four dots, front-left, front-right, rear-left, rear-right | tyre states known |

The tyre dots use shape as well as colour: a full dot is sound, a dot with a notch is punctured, a hollow ring is blown.
Engine and brake temperatures are not shown: the simulation does not compute them. Traction control acts inside the
vehicle step but exposes no state to read ([not-shown.md](not-shown.md)).

## 9. Tests (PR 6)

- The rev colour bands at rpm just below the amber start, inside amber and past the red line; amber from 0.85
  of the red line without `shift_up_rpm`.
- The shift cue for the automatic box (`shift_light`) and for manual past `shift_up_rpm`; none in manual below it.
- Nitrous hidden without the part; the activation pulse once per rising edge of `nos_burning`.
- The spring settles to within 2% of a step in about 60 ms and never overshoots.
- Speed digits in km/h and mph match `display_speed`.
- The parts drawn per state (idle, cruising, shift cue, nitrous burning, advanced).
