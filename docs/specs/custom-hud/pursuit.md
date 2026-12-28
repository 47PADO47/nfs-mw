# Custom HUD: the pursuit layout and the pursuit phase

The pursuit HUD is driven by an explicit pursuit phase taken from the police simulation, never from the heat value or
the presence of a cop. This page defines the phase (PR 3b), its transitions, and the compact panel that shows it
(PR 8, slots `PursuitMeter` 6 and `BountyRow` 15). Index: [README.md](README.md).

## 1. The phase

```text
PursuitPhase { None, Active, Search, Cooldown, Escaped, Busted }
```

It is derived in `crates/nfsmw/src/scenes/world/ai/` (PR 3b) from the pursuit's own state:

| Phase | Condition (provisional, pinned in PR 3b) |
|---|---|
| `None` | `is_pursuing()` is false and no end card is pending |
| `Active` | a chase runs and a cop sees the player (the sighting, `has_contact()`), or the sight grace has not run out |
| `Search` | a chase runs, the cool-down status is still `InitialChase`, and no cop has seen the player for longer than the grace: contact is lost but the cool-down meter is not shown yet |
| `Cooldown` | the cool-down status is `CoolDown`: the meter is shown and filling |
| `Escaped` | the cool-down status is `Evaded`, or `end_reason()` says the player got away; held for the escape card |
| `Busted` | the bust flow has started (the busted overlay, `HudState::busted_overlay`); held until it ends |

The cool-down rules are in `libs/blackbox-pursuit/src/cooldown.rs` ([ai-pursuit.md](../ai-pursuit.md) sections 4.3
and 6): a chase counts as lost after `grace` seconds unseen (7.0), and the meter comes up only after `mode_gate`
(2.5 s) more. The window between "contact lost" and "meter shown" is what `Search` names.

**If the simulation does not separate them.** PR 3b reads `cooldown.rs` and the pursuit's search (`ai/search.rs`,
which keeps `Pursuit.last_seen`) and pins the mapping. If `Search` and `Cooldown` turn out not to differ in a way the
player can see, `Search` is dropped from the enum and this section says so. **[unconfirmed]**

### 1.1 Transitions

| From | To | When |
|---|---|---|
| `None` | `Active` | a chase starts |
| `Active` | `Search` | contact lost past the grace |
| `Search` | `Active` | a cop sees the player again (reacquired) |
| `Search` | `Cooldown` | the cool-down meter is shown |
| `Cooldown` | `Active` | reacquired (the meter drains back through the gate) |
| `Cooldown` | `Escaped` | the meter reaches 1 (`Evaded`) |
| any running phase | `Busted` | the bust flow starts |
| `Escaped`, `Busted` | `None` | the card or the bust flow ends |

The table is unit-tested in PR 3b (active to search to cooldown to escaped, reacquire from search and from cooldown,
busted from each running phase). The phase is computed every frame from state, so a repeated identical state cannot
produce a second transition.

## 2. The panel

Top-right, on a panel. It shows only while the phase is not `None` and `[custom_hud] pursuit_info` is on (with it
off only the status and the cooldown remain: the minimum needed to play). A police light bar, red and blue, runs over
it; its halves breathe in turn while a cop has the player in sight and rest when contact is lost.

```
  ▰▰▰▰▰ red ▰▰▰▰▰▰ blue ▰▰▰▰▰
 ▟ PURSUIT              02:14 ▛
 ▟  4        2        1       ▛
 ▟ TO EVADE  DAMAGED  WRECKED ▛
 ▟ BOUNTY             +12,500 ▛

 ▟ (o) o  o  o           1/4  ▛   milestones, section 2.1
 ▟ TRADE PAINT          3/10  ▛
 ▟ ▬▬▬▬▬▬▬▬▬───────────────── ▛
```

**In a race** none of this shows: no panel, no meter, cooldown bar or backup, whatever the kind of race. The original picks
its boards from the kind of event ([../hud-pursuit-state.md](../hud-pursuit-state.md), "Race and pursuit displays"): the
position and the standings in a race, the chase's boards in free roam and in a pursuit event. A Custom Race with police is a
race. What does not belong to the board stays: the heat ring, the police on the map, the detector, the offences and the
`BUSTED` line. When the chase outlives the race its board fades in with the change of mode, as it stands by then.

Which way the chase is going is not in the panel but at the bottom centre, under the road the player watches
(`pursuit/meter.rs`). As in the original ([../hud-pursuit-state.md](../hud-pursuit-state.md)) one of two is up through the
whole chase, and they change places with one light over their ticks:

- **The meter**, until the cooldown begins: two runs of leaning ticks from a white middle, for the original's signed value.
  The left one fills outward in `danger` as a bust nears (`BUSTED`), the right one in `nav` as the police fall behind
  (`ESCAPING`). The ticks grow outward, so the shape says how close it is. It is there with nothing to say too.
- **The cooldown bar**, from the first moment of the cooldown, empty or not: `COOLDOWN` and one run of tall ticks over the
  whole width, which fills from the left. While a hiding spot takes the player in (`PursuitHud::hiding_shown`) the bar
  turns to `success` and a tile `HIDING` stands on its end. Being seen again brings the meter back.

**The backup** the police called is a small tag right on top of the meter (`pursuit/backup.rs`), about its middle. The
original has its row at the same place, just under the meter ([../hud-pursuit.md](../hud-pursuit.md), "Backup timer"), and
its rules hold here: it comes up with the call, stands still while the police do not see the player, flashes for the last
10 s, leaves at zero or when the cooldown begins, and makes no sound.

- **On its way:** `BACKUP IN` on a tile in `police` and the time beside it, `0:24`. It slides up from the meter, white for
  an instant.
- **The last 10 s:** the whole tag is filled in `danger`, counts in tenths (`9.4`) and flashes every 0.4 s. The fill and
  the tenths say it too, so it does not hang on the colour. Without motion it does not flash.
- **There [ours]:** `BACKUP ARRIVED` in `police` for 1.6 s. Only a countdown that ran out says so, not one called off.

It leaves within the first third of the way to the Speedbreaker's bar, which comes in over the same place.

With `pursuit_info` off only the cooldown bar is left at the bottom centre.

| Field | Source | Shown |
|---|---|---|
| heat | the vehicle's heat (`HudState::vehicle_heat`): on the ring round the minimap, which it fills; without the minimap, the level on a tile beside the panel | every running phase |
| duration | `PursuitHud::secs`, `mm:ss` | every running phase |
| status | the phase: `PURSUIT`, `SEARCHING`, `COOLDOWN` | every running phase |
| cops: still to evade in this wave, damaged, wrecked | `HudState::cops_engaged`, `cops_damaged`, `PursuitHud::cops_destroyed` | every running phase |
| bounty earned in this chase | `HudContext::chase_bounty` | career only |
| backup | `PursuitHud::backup_eta`: the tag on the meter | while it is on its way, not in the cooldown |
| milestones | `HudState::milestone_board`, on a plate of their own under the panel (section 2.1) | career chases outside a race |
| cooldown progress | `PursuitHud::evade`, the cooldown bar | while `cooldown_shown()`, from 0 on |
| hiding | `PursuitHud::hiding_shown()`: the tile on the cooldown bar | in the cooldown |
| busted or away | `PursuitHud::busted`, the meter's left side above zero and its right side below | every running phase but the cooldown |
| cost to state | the police's `cost_to_state()` | for a moment when it rises; all the time in Advanced |
| last sighting | how long ago the police saw the player | Advanced, in the search |

Heat levels above 5 (possible with tuning or mods) fill the bar and show their number.

**Per phase:**

- **Active:** the status in white under the moving light bar, the heat bar in `danger`. Escalation (a heat level up) is shown by one stamp
  of the heat number; never by flashing or a red overlay.
- **Search:** the panel turns down its decoration: `danger` becomes `text_secondary`, the status reads `SEARCH`, and
  the map and edge arrows switch from tracking to last-known marks ([fair-knowledge.md](fair-knowledge.md)). No
  cooldown bar.
- **Cooldown:** the status reads `COOLDOWN` in `nav`, and the cooldown bar takes the meter's place and fills. It appears
  when the original's does, never earlier.
- **Escaped:** the panel and the meter fade out over `fade_out`; the `Banner` slot shows an escape card for 3 s: `ESCAPED`, the duration, the bounty
  earned and the new total (career), in `success`. The rewards and the statistics follow ([menus.md](menus.md)). Then the mode returns to free roam.
- **Busted:** they fade out the same way; the police camera (slot 11, [police-camera.md](police-camera.md)) and the existing bust flow take over; its ticket has the look of the results pages. The
  Custom `Banner` shows a short `BUSTED` card where the flow leaves room for it. The career's total bounty, when the
  original flashes it, is a call at the top centre for the same 2 s; after an escape it is on the escape card instead.

The egui end-of-pursuit card (`hud/pursuit_end.rs`) is routed through the banner when the style is Custom (PR 8).
Original and Remastered keep it.

### 2.1 Milestones

What the original's board shows ([hud-milestone-board.md](../hud-milestone-board.md)), on a plate right under the panel
(`pursuit/goals.rs`; its memory is `pursuit/goal_track.rs`). It is on by default and goes with `pursuit_info`.

- **Icons:** the bin's milestones in their order, the game's own icons, 21 units (47 px at 1080p). A done one is dimmed
  and has a `success` tick.
- **Count:** the done ones of all, such as `1/4`, at the right.
- **Progress:** one open milestone at a time: a light plate behind its icon and, under the icons, the game's short name
  (`BLACKLIST_PURSUIT_MILESTONES_<NN>_SHORT`, left out for a kind without one), `value/goal` and a bar. With several
  open ones the light moves on every 3 s.
- **A value rises:** its milestone comes forward at once, its plate flashes in `accent` and fades over 0.9 s, and the
  bar runs on from the old value. As in the original, a time does not come forward. **[ours]** A value that rises again
  within 1.5 s is on the move and is no news, so a bounty that climbs all the time cannot hide the others.
- **Reached in the chase [ours]:** the plate flashes in `success`, the tick lands on the icon, and the line says
  `REACHED` with a full bar in `success` for 3 s, whatever else changes. There is no sound.
- **All done:** only the icons and the count stay.

Without motion the tick does not grow; the colours still change.

### 2.2 A cop car wrecked

The original's takedown line ([../hud-pursuit-takedown.md](../hud-pursuit-takedown.md)) is a card of its own in the
`Banner` slot, in the upper third where the countdown and the escape card stand (`pursuit/takedown.rs`):

```
 ▟▟ [icon] CIVIC CRUISER   [x2] ▛▛
 ▟▟ [icon] +5,000 BOUNTY   [x2] ▛▛
```

- **The bounty is read first**, the multiplier included; over it the car's name, beside it the game's own icon of a cop
  taken out.
- **The rhythm is the original's**: seen on the first frame, full at 40 ms, it falls from large to its size in 100 ms,
  shakes until 300 ms, holds, and fades from 2220 to 2400 ms. A short flash over the card and a light behind it mark the
  hit; nothing covers the rest of the screen.
- **A combo** (the destruction multiplier, 1 to 3) strikes the card that is still up. Each step falls and shakes harder,
  the card is a little larger, and one slash more closes it at each end; the multiplier lands on a white tile 70 ms after
  the card. At x3 the card is in `danger`. A wreck on its own says no multiplier.
- The wrecked count in the panel is stamped and lit at the same moment.
- With motion reduced it only fades: no fall, no shake, no flash.
- The priority is the original's: a race's line replaces it. It gives way to the countdown and to the end of the chase, and
  leaves with the HUD while the Speedbreaker runs. The original plays no sound with its line, so neither does this.

## 3. Police awareness

Contextual notifications for what the player can know, from `HudEvent` (PR 4), never polled and redisplayed:

| Event | Priority | Text (catalogue, `hud.ftl`) |
|---|---|---|
| roadblock reported or in sight | Critical | `Roadblock ahead` |
| helicopter tracking (in sight) | High | `Helicopter overhead` |
| visual contact lost | Medium | `Visual contact lost` |

An "interceptor approaching" warning is shown only if the sighting tells which unit it is; until PR 3b exposes a
sighted unit's kind, there is no such warning ([not-shown.md](not-shown.md)). Search zones are not shown: the
simulation has no search-area shape.

## 4. Directional threats

Sighted cops outside the view get an edge arrow ([world-markers.md](world-markers.md) section 3) under the
fair-knowledge rules; last-known positions get a hollow arrow that fades with age. At most three police arrows are
drawn, the nearest first.

## 5. Tests (PR 3b and PR 8)

- The phase transitions in section 1.1; `None` when no chase runs; never derived from heat.
- The panel absent at `None`; the cooldown bar only in `Cooldown`; the escape card for 3 s then free roam.
- Search reduces the panel and switches marks to last-known.
- No cop position reaches the HUD without a sighting ([fair-knowledge.md](fair-knowledge.md) section 4).
