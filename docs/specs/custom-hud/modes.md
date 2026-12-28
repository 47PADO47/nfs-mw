# Custom HUD: contextual modes, free roam and what each preset shows

The Custom HUD changes with what the player is doing. A pure resolver picks the mode; each mode shows a small, distinct
set of elements on top of the always-present cluster. This page covers the resolver, free roam and the
presets; the race and pursuit layouts have their own pages ([race.md](race.md), [pursuit.md](pursuit.md)).
Built in PR 8 (`crates/nfsmw/src/ui/theme/custom/mode.rs` and the layout components). Index: [README.md](README.md).

## 1. The mode resolver

`custom/mode.rs` is a pure function from the frame's `HudState` (plus the time the current mode began) to a `HudMode`:

```text
HudMode { FreeRoam, RaceIntro, Racing, RaceResults, Pursuit(PursuitPhase), Hidden }
```

Resolution order (the first rule that holds wins):

| Rule | Mode |
|---|---|
| the HUD is not visible (`HudState::visible` false), the session `ToggleHud` is off, a menu or the world map covers the frame, or a cutscene plays | `Hidden` |
| a race is set and its result is up | `RaceResults` |
| a race is set and its countdown or intro is up (`RaceHud::count` is `Some`, or the race has not started) | `RaceIntro` |
| a race is set and running, and it is a pursuit event | as without a race: `Pursuit(phase)`, else `FreeRoam` |
| a race is set and running | `Racing` |
| the pursuit phase is not `None` ([pursuit.md](pursuit.md)) | `Pursuit(phase)` |
| otherwise | `FreeRoam` |

A pursuit during a race keeps `Racing` as the mode and shows nothing of its board, as in the original
([pursuit.md](pursuit.md) section 2). The exact race-state fields the
rules read are pinned with the data of PR 3a.

**Transitions** crossfade over `mode_change` (300 ms) on elapsed time. Elements shared by two modes (the cluster, the
map) do not fade. Returning to `FreeRoam` resets every race and pursuit element: a restarted race builds its strip from
the new race state, and no panel is kept from the previous one. The HUD's elements are components rebuilt from the feed
each frame, so a restart cannot duplicate a panel.

## 2. Free roam

The smallest amount of persistent information, as the brief asks.

**Always:** the telemetry cluster ([telemetry.md](telemetry.md)), the map in its mode ([map.md](map.md)),
notifications ([notifications.md](notifications.md)).

**Contextual:**

- **Discovery chip** (top-left, with `free_roam_extras`): when the car comes within 300 m of an event start or a discoverable place that the
  player has not discovered yet, a chip shows its name and distance, then the interaction prompt with the live binding
  (`ui/prompts.rs`) once the car is inside the entry zone ([world-markers.md](../world-markers.md) section 4). It fades
  when the car moves away or the place is entered. A discovered place is never announced again.
- **New message** (bottom centre, where the entry prompt sits): for the six seconds the original shows the phone's logo with
  its button ([career-phone.md](../career-phone.md) section 3.6), the live binding of the inbox. A place's prompt comes first.
- **Feedback lane** above the cluster: near misses, bounty deltas ([feedback.md](feedback.md)).

**Optional** (`[custom_hud] free_roam_extras`, on in the Advanced preset): cash (career), bounty (`HudState::career_bounty`)
and the distance to the GPS target, as a single line under the radio card zone. Each value shows only when the game
has it; outside a career the cash and bounty are absent.

**Never in free roam:** a large map (Expanded is on demand only), a leaderboard, a pursuit panel, a large bounty counter,
repeated notifications for discovered events.

The egui cards that today draw in free roam (`hud/interact_prompt.rs`, `hud/message.rs`) are routed through the
discovery chip and the notification queue when the style is Custom (`scenes/world/scene_hud.rs`, PR 8). Original and
Remastered keep the egui cards.

## 3. What each preset shows

The default is what the original's HUD shows. `advanced` adds the rest.

| Element | Original (default) | Advanced |
|---|---|---|
| gauge | speed, gear, revs, boost, nitrous, speedbreaker | + advanced row |
| map | as set (the minimap by default) | as set, with the turn cue of a GPS route |
| race strip | position, lap or share done, clock, points | + checkpoint, progress bar, distance and rival gap |
| leaderboard | every racer with the distance | + the rival's gap |
| pursuit panel | status, clock, cops to evade, damaged and wrecked, bounty, milestones; the backup's countdown at the bottom centre | + last sighting and cost to state |
| world markers | off | on |
| free-roam extras (cash, bounty, discovery, mode captions) | off | on |
| notifications | the offences of a chase | all |
| the HUD's own sounds | off | off: its own switch |

The preset fills only the fields the player has not set ([settings.md](settings.md)).

## 4. Vehicle condition

Not shown. The original says nothing about the car's damage while driving, and the owner found the chip of the first
version a distraction (2026-12-25). The slot `VehicleCondition` (19) stays claimed and empty. With every notification on, a
blown tyre and a disabled car are still announced ([notifications.md](notifications.md)); the advanced row shows the tyres.

## 5. Tests (PR 8)

- Every mode transition from the table, including `Racing` with a pursuit and `Hidden` over everything.
- Returning to free roam resets the race and pursuit elements; a race restart gives one strip.
- Pursuit elements absent when the phase is `None`.
- The discovery chip never shows for a discovered place.
