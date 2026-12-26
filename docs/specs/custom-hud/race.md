# Custom HUD: the race layout

What the Custom HUD shows in a race: an intro card, the countdown, a compact status strip, a small leaderboard and the
hand-off to results. The telemetry cluster and the map are the same components as in free roam, not copies. Built in
PR 8 (slots `RaceStatus` 13, `Leaderboard` 14, `Banner` 16); data from PR 3a. Index: [README.md](README.md).

## 1. Data

| Value | Source | Missing |
|---|---|---|
| place, racers | `RaceHud::place`, `RaceHud::racers` (`hud/race.rs`) | |
| lap n/m | `RaceHud::lap` (circuit, knockout) | `None` for sprint, tollbooth, speed trap |
| progress 0 to 1 | `RaceHud::progress` | |
| clock | `RaceHud::clock` (time left under a limit, else since GO) | |
| countdown step | `RaceHud::count` | |
| race type (PR 3a) | `nfsmw_data::gameplay::RaceType` | |
| gate n/m (PR 3a) | checkpoints passed and in all | `None` without checkpoints |
| next checkpoint position (PR 3a) | the course's next gate, world position | `None` |
| remaining distance (PR 3a) | `RaceSession.route` through `blackbox_roads::Route::locate` | `None`: the field hides |
| rival gap (PR 3a) | `Racer.checkpoint_times` (`blackbox-race`) | `None`: hidden, see section 5 |
| speed-trap points | `blackbox_race::SpeedTraps` | only in speed-trap races |

## 2. Intro and countdown

- **Intro card** (Advanced; the original has none. `Banner` slot, top-left anchor so the start and the road stay clear): the event name, the race type,
  the laps for a circuit or knockout, the number of opponents and their names where the race has them. A field the race
  data lacks (a location name, for instance) is not shown. It slides in at `RaceIntro` and leaves when the countdown
  starts. **[ours]**
- **Countdown** (`Banner` slot, top-centre, upper third): large numeric digits `3`, `2`, `1`, then `GO` from the
  catalogue, one `pulse` per step, from `RaceHud::count`. Under motion reduction each step is a static change.
  A lamp flashes white as it comes on, and `GO` leaves within 0.18 s, so a perfect start's line has the place to itself.
- **The message card** ("Six days later", `Banner` slot, `custom/message_card.rs`): the words alone on black over a stroke of
  paint, in the time the original's `SixDaysLater.fng` takes. The rest of the HUD waits under it.
- The intro does not delay the race: it is a view of the race's own intro timing, not a timer of its own.

## 3. The status strip

Slot `RaceStatus` (13), at the head of the top-left column, so the top centre is free for the map. The place is the
one large figure; the rest is small beside and under it:

```
▟███▛ ▟ LAP   TO GO  ▛
▟2/6▛ ▟ 2/3   4.2 KM ▛
▰▰▰▰▰▰▰▰▰▰▱▱▱▱▱▱▱
▟ ^ 1.42 s AHEAD  VALDEZ ▛
```

| Field | Shown | Format |
|---|---|---|
| position | always | the place, large, on a tile of the accent, with the number of racers |
| lap | lap races: `LAP 2/3` | from `RaceHud::lap` |
| share done | the other races: `DONE 45%`; in Advanced the gate, `CP 4/12` | from `RaceHud::progress` or gate n/m |
| clock | always, unless the race's figure is a clock | `RaceHud::clock` |
| progress bar | Advanced | a leaning bar from `RaceHud::progress` |
| remaining distance | Advanced | `4.2 km` / `2.6 mi`, one decimal |
| nearest rival | Advanced, when the gap is shown (section 5) | the rival's name and the gap |
| race figure | speed trap: points total; tollbooth: the clock's time left | only where the race computes it |

The strip arrives with a `slide` at `Racing`. A change of place flashes the tile and stamps the place once. The last lap shows the
catalogue's `FINAL LAP` label in place of `LAP`.

A drag race has the place and the clock, as the original's drag HUD, and the distance in Advanced: no lap, no gap. Its main
instruments are the shift lights ([drag.md](drag.md)).

## 4. Leaderboard

Slot `Leaderboard` (14), top-right; in a drag race only in Advanced, since the original has none there. Every racer, as the original's board: place, name, and how far it is from the player
(its speed in a speed-trap race). In Advanced the rival's row has the gap in seconds instead. Knocked-out and busted racers keep the labels the Original
leaderboard uses (`hud/leaders.rs`). **[ours]**

## 5. The rival gap

**Definition.** The gap to the nearest meaningful rival is the difference between the two racers' passage times at
the **latest checkpoint both have passed**, from `Racer.checkpoint_times` (one time per checkpoint passage, laps
counted on). With `k` that checkpoint:

```text
g = t_player(k) - t_rival(k)
```

**Nearest meaningful rival:** the racer one place ahead of the player; when the player leads, the racer one place
behind.

**Sign convention.** The number shown is never signed. The word carries the direction:

| `g` | Shown | Meaning |
|---|---|---|
| `g < 0` | `1.42 s AHEAD` | the player passed checkpoint `k` 1.42 s before the rival |
| `g > 0` | `0.85 s BEHIND` | the player passed checkpoint `k` 0.85 s after the rival |
| `abs(g) < 0.005` | `LEVEL` | the same time at the shown precision |

The value is `abs(g)` with two decimals and a space before `s`. `AHEAD` is drawn with an up-chevron, `BEHIND` with a
down-chevron, so the direction reads without colour. The text comes from `hud.ftl` with the value as an argument.

**When it is hidden:**

- before the first checkpoint both racers have passed (no shared split yet);
- in drag, speed-trap and tollbooth races (`RaceType::Drag`, `SpeedTrap`, `Tollbooth`): their ranking is not about the
  time at a shared checkpoint;
- when there is no other racer.

**Update.** The gap changes only when both racers have passed a new checkpoint (event-driven, no interpolation
between checkpoints). It is a split, not a live estimate: the race simulation has no continuous time gap, and the HUD
does not invent one ([not-shown.md](not-shown.md)). In Advanced the strip adds the checkpoint it was measured at
(`at CP 4`).

## 6. Checkpoint guidance

World-space checkpoint markers, the confirmation on passing and the recovery arrow for a missed checkpoint are in
[world-markers.md](world-markers.md). The map highlights the race route and the next checkpoint ([map.md](map.md)).
Missed checkpoint and wrong way are Medium notifications ([notifications.md](notifications.md)).

## 7. Results

At `RaceResults` the race strip and leaderboard leave and the existing results workflow takes over
([race-results.md](../race-results.md)): final position, time, rewards, bounty, unlocks and Blacklist progress are its
screens. In Custom they are drawn by the `RaceResults` element ([menus.md](menus.md)): the place or the time large at
the top, then the lines, with every other racer's gap measured to the player. The HUD adds no unskippable animation.

The egui race card (`hud/race_card.rs`: the speed-trap points and the result words) is routed through the strip and the
banner when the style is Custom (PR 8). Original and Remastered keep it.

## 8. Tests (PR 3a and PR 8)

- The gap's sign: player earlier gives AHEAD, later gives BEHIND, equal gives LEVEL; the nearest rival when leading.
- The gap hidden before the first shared checkpoint, for drag, speed-trap and tollbooth races, and with no rival.
- The gap changes only on a new shared checkpoint.
- The strip's fields per race type; missing fields absent.
- A restarted race shows one strip and resets the gap.
