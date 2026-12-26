# Race mode: start, checkpoints, laps, finish, ranking and results

How a race runs once it has been chosen: the state of one race, what a checkpoint and a lap do, how the racers
are ranked, what ends a race for each racer and what the result is. The stored race data is in
[formats/gameplay-races.md](../formats/gameplay-races.md); the opponents are in [ai-racers.md](ai-racers.md),
[ai-racers-route.md](ai-racers-route.md) and [ai-racers-catchup.md](ai-racers-catchup.md); the career side of a
result is in [career-blacklist.md](career-blacklist.md) and [career-economy-flows.md](career-economy-flows.md).
The Rust rules are in `libs/blackbox-race`; the world wiring is in `crates/nfsmw/src/scenes/world/race/`.

**Sources read.** `speed.exe` v1.3 through Ghidra (machine code only; nothing is copied), listed with addresses in
[provenance/race-mode.md](../provenance/race-mode.md), the existing specs of this repository
([career-scripts-events.md](career-scripts-events.md) section 1 describes what the Lua states do), and the install's data. The decompiled
class sources (`GRaceStatus`) could not be fetched in this pass, so every rule below is either read from the
executable (**[exe]**), measured on the install's data (**[verified]**), taken from an existing spec of this
repository, or a choice of this rewrite (**[unconfirmed]**). Evidence tags as in
[docs/README.md](../README.md#evidence-tags). Section 8 also uses the PC collision and vehicle interface layouts
from dbalatoni13/nfsmw (CC0, reference only), and three runs recorded on PC 1.3 with mods.

## 1. The pieces

The game keeps one global race status (`GRaceStatus`) with a list of racers (each a record of about 404 bytes), the
active race's parameters (`GRaceParameters`, a view of one `gameplay` collection) and the race timer state
**[exe]**. The Lua state graphs of the `gpcore` vault drive it through these calls **[exe]** (names are strings in
the executable): `InitRacers`, `ClearRacers`, `AddRacer`, `SetAllStaging`, `StartRace`, `StartRaceTimers`,
`NotifyCountdownDone`, `AddCheckpoint`, `ClearCheckpoints`, `SetNextCheckpointPos`, `NotifyCheckpointReached`,
`NotifyLapFinished`, `NotifyRaceFinished`, `NotifyRacePlacement`, `NotifySpeedTrapTriggered`, `KnockoutRacer`,
`TotalRacer`, `SetRacerGoal`, `SetRacerLapsLeft`, `AwardBonusTime`, `EnterSuddenDeath`, `CalculateRanking`,
`AllRacersDone`, `AllHumanPlayersDone`, `ShowRaceOverSummary`, `EnterPostRaceFlow`, `ShowWinningPostRaceScreen`,
`ShowLosingPostRaceScreen`, `AbandonRace`, `RestoreStartPositions`, `SaveStartPositions`.

The rewrite does not run the Lua graphs (their bytecode is not decompiled). It reproduces what the calls do as a
small state machine, section 2, and the rest of this page.

## 2. The race phases

| Phase | What happens | Evidence |
|---|---|---|
| Idle | free roam; the race zone offers its card | [world-markers.md](world-markers.md) |
| Staging | `SetAllStaging(true)`: every racer is on the grid, held; the AI cars creep at 2.5 to 3.0 mph ([ai-driver-speed-skill.md](ai-driver-speed-skill.md) section 1). The player's car is held with the brakes and the handbrake on **and its velocity is zeroed every tick** (`Drive::step`, `CarSim::hold_still`): the brakes alone let a car creep down a slope **[ours]** | **[exe]** call, **[decomp]** speed |
| Countdown | only when `DoCountdown` is True (217 of 255 races); the 3, 2, 1, GO board; the cars stay held | **[verified]** flag |
| Racing | `StartRace` and `StartRaceTimers`; staging off; the lap and race timers run | **[exe]** calls |
| Finished | the player has finished or is out; the post-race flow runs while the others finish | **[exe]** |
| Post-race | the results card and the career glue; the world returns to free roam | **[exe]** call names |

- **Rolling start** (`RollingStart`, 38 races: bosses, challenges): no staging and no countdown. Every racer is
  placed on the grid already moving at `InitialPlayerSpeed` (40 or 60) **[verified]** field values; the unit is
  assumed to be m/s **[unconfirmed]**.
- **Countdown length** is not in the executable data read here (the board's timing is in the HUD package); this
  rewrite uses 3 s, one second per number **[unconfirmed]**.
- **Grid.** A standing start whose intro plays a NIS at the start stands the racers where that scene's car channels
  end. Otherwise the player stands at the race's `racestart` marker facing its heading and the opponents in two columns
  behind and beside it, [ai-racers-route.md](ai-racers-route.md) section 3.

## 3. Checkpoints and laps

A race has an ordered list of checkpoints (`Checkpoint[]`, box triggers) and a finish line (`racefinish`).

- **The order, and the moment a sprint ends** are in [race-goals.md](race-goals.md): the listed checkpoints, then the finish line,
  decided by the `basicrace` script, not the executable. The **wrong-way trigger** behind the start sends the player back to
  the grid: [race-wrongway.md](race-wrongway.md).
- **Reached in order only.** The racer keeps a counter of the checkpoints it has reached this lap. Reporting
  checkpoint `n` counts only when `n` equals the counter plus one; any other report does nothing to the counter
  **[exe]** (`NotifyCheckpointReached` stores the time and sets the counter only for the next index). Checkpoints are
  numbered from 1.
- **A report also stamps the checkpoint time** of that racer (per racer, per lap, per checkpoint) and restarts the
  racer's split timer **[exe]**.
- **Laps.** A circuit-type race (`IsLoopingRace`, `NumLaps` 2 to 10) runs its checkpoints again each lap and
  reports a lap finished when the racer crosses the finish line after the last checkpoint. `NotifyLapFinished`
  sets the racer's completed-laps number to the lap just finished, resets its checkpoint counter to 0, stamps the lap
  time, and re-ranks everybody **[exe]**. A sprint (`NumLaps 1`) has one lap, and the finish ends the race.
- **Finish.** After the last lap, `NotifyRaceFinished(racer)` sets the racer's progress to 100 percent, ranks the
  racers again, and, for a human racer, starts the end of the race **[exe]**.
- **The trigger test.** A rigid body can reach a checkpoint or the finish with its front or
  side. The PC box-trigger test projects the centre by one physics step of linear velocity.
  After a range check it constructs a moving oriented box from the rigid body's orientation,
  projected centre, half extents and displacement. It tests that box against a fixed box in
  the trigger's frame. [PC binary] The stored dimensions are full sizes along the heading
  and across, with the third extent the half height ([race-wrongway.md](race-wrongway.md)
  section 2). The active gate must be the next one expected. When a race leaves out the
  finish line the last checkpoint closes the lap.
- **Movement and ordering.** The remake retains the segment swept by the centre as a fallback
  for a skipped thin gate. Body overlap is an additional way to reach the same next gate
  and cannot award a second checkpoint on that tick. A teleport over the configured
  movement limit cannot claim either test. Placement, speed-trap scoring and wrong-way
  zones keep their own rules. [ours]

## 4. Progress and ranking

Each racer has a percent complete (0 to 100, the first float of its record; 100 on finish) and a completed-laps
number **[exe]**. After every checkpoint, lap or finish the status ranks all racers by this order **[exe]**
(`FUN_005e31d0`, the less-than used by the bubble sort):

1. A racer that has finished ranks ahead of one that has not. Two finished racers: the smaller finish time first.
2. A racer that is out of the race (knocked out, totalled, or busted: three flags in the record) ranks behind
   every racer still racing. Among those the order is by the time or distance they were eliminated at.
3. Otherwise more completed laps first, then larger progress first.

If `RankPlayersByPoints` is on (speed-trap races), racers are ordered by their points, larger first
**[exe]** (the second comparison branch reads a float that the speed-trap notification adds to); a tie falls back
to the order above.

Each racer's record then gets its rank (1-based) and a second number: its rank among racers that have a driver
(the first is rank minus the racers without one) **[exe]**; the rewrite has no racer without a car, so both are
the same.

**Progress [exe].** Use the distance to the next gate along the road path, subtracted from the
accumulated race metres up to that gate. The first lap starts at the grid. Later laps start
at the finish. Divide by the total main road length, including all laps, and clamp to 0..100%.
`StartPercent` offsets the HUD where set. See [ai-racers-route.md](ai-racers-route.md) section 2.
In the rewrite the ordered gate check chooses the leg before scoring. Each lateral branch maps
back to the main road between its split and rejoin. Standings, recorded stages, catch-up and career
adjustments share that progress. Without a usable road, project onto the checkpoint chords.

## 5. Timers and the time limit

- The race timer starts at `StartRaceTimers` (the end of the countdown, or the start of a rolling race).
- **Time left** is `max(0, TimeLimit + bonus_total - elapsed)`, and it is 0 (no limit) when `TimeLimit + bonus_total`
  is not above 0 **[exe]** (`FUN_005fe090`). `AwardBonusTime(seconds)` adds `seconds` to `bonus_total` and, for
  every racer, appends the current time left to that racer's bonus list **[exe]** (the checkpoints with extra time).
- 181 races have no limit; the tollbooth races use 40 to 70 s and a speed-trap race uses 30 to 60 s
  ([formats/gameplay-races.md](../formats/gameplay-races.md) section 3.2).
- **Tollbooth bonuses.** The `Checkpoint[]` of a tollbooth race holds `time_bonus_checkpoint` triggers among the plain
  ones; each has a `TimeBonus` (an `Int32`: 25, 35 and 160 s in `2.4.3`) that the player's clock gains when it is
  reached, through `AwardBonusTime` ([career-scripts-events.md](career-scripts-events.md) section 1.2) **[verified]**.
- **Time out.** When the time left reaches 0 in a race with a limit, the player has lost the race (the rank list
  puts everyone who has not finished behind): time expiry ends the race like a knock-out or a destroyed car
  ([career-scripts-events.md](career-scripts-events.md) section 1.2).

## 6. The race types

| Type | Rule beyond the common ones |
|---|---|
| Sprint (`p2p`, 0) | one lap; finish ends the race |
| Circuit (`circuit`, 1) | `NumLaps` laps, the checkpoints repeat; the finish line counts the lap |
| Drag (`drag`, 2) | [section 8](#8-drag-races) |
| Knockout (`knockout`, 3) | circuit laps; at the end of each lap the last racer is knocked out, [section 7](#7-lap-knockout) |
| Tollbooth (`tollbooth`, 4) | a sprint against the clock with time bonuses; opponents none or few |
| Speed trap (`speedtrap`, 5) | ranked by points, [section 9](#9-speed-traps) |
| Challenge (`challenge`, 8) | pursuit challenge, [section 14](#14-pursuit-challenges) |
| `checkpointrace`, `cashgrab`, jump types | in no race of this install; not implemented |

## 7. Lap knockout

On every lap finish, the last lap included, the status does this **[exe]** (`FUN_00611850`, for a race of type 3): count the racers whose
completed laps are at least the lap just finished. If that count equals
`(opponent_count + 1) - KnockoutsPerLap * lap` (the number of racers still allowed after this lap), every racer
that has not completed the lap and is not already out is knocked out, the player too. (`opponent_count` is the length of the
race's `Opponents`; the player makes the `+ 1`.) With 4 racers and `KnockoutsPerLap 1` the last of the 4 is out
when 3 have crossed the line at the end of lap 1, the last of the remaining 3 at the end of lap 2, and so on.
`KnockoutRacer(car)` totals the car's progress, takes it out of the ranking, and the car stops racing (its goal is
cleared). A player who is last at the end of a lap is out and has lost: once no human racer is left the race is over
**[verified]** (the script of the knock-out message). On the last lap the winner's crossing knocks out the other
remaining racer. Its car stays in the world then **[ours]**. Between networked players the server applies the rule.

## 8. Drag races

11 installed races with a point-to-point route. The strip may bend and its lane count may change.

- **Staging and start.** The countdown is the same board as other races, and the cars are held until GO. The player
  car has a drag steering helper: its steering is taken by the autopilot controller along the drag lane (target =
  nav position) unless the car is under 1 m/s, the game-breaker is active, or the car faces the wrong way; the
  left and right inputs only change lane ([ai-driver-control.md](ai-driver-control.md) section 6) **[decomp]**.
- **Drag tuning** of the controller and the AI opponents: the PID set of [ai-driver-control-pid.md](ai-driver-control-pid.md)
  (human drag 0.6 to 1.2 / 0.05 to 0.5 / 0.02 to 0.6), the look-ahead `[8, 40]` for a human and `[30, 100]` for AI,
  the drag speed table `[0.85, 1.0]` and the acceleration table `[0.82, 1.0]` of
  [ai-driver-speed-skill.md](ai-driver-speed-skill.md) **[decomp]**.
- **HUD.** The layout number 2 selects `HUD_Drag.fng` (3 and 4 are the split-screen `HUD_Player1/2.fng`, 5 and 6 the drag
  split-screen files, anything else `HUD_SingleRace.fng`) **[exe]** (`0x005694e0`); the drag HUD has a drag tachometer
  (`Hud_DragTachometer`, `DRAG_RPM_%d_LINES`) and turbo lines **[exe]** strings. The package objects are not bound
  yet except as section 10 says.
- **Vehicle behaviours.** The behaviour chosen for a car depends on its driver class and its drag flag: a human
  driver with the drag flag gets `InputPlayerDrag` (otherwise `InputPlayer`), the damage behaviour is `DamageDragster`
  and the engine `EngineDragster` for the drag flag **[exe]** (`0x0067f0d0`). The lead
  player shifts manually while driving a drag event. The saved gearbox and automatic cinematic driver are
  unaffected. AI drivers keep the ordinary automatic
  shift points, with the open rev range of [drag-chassis.md](drag-chassis.md). Use the installed shift window and next gear
  ratio for the player, as in [vehicle inputs](vehicle-input-induction-brakes.md). A successful upshift
  in that window counts once. Gear changes clear the prior bonus. During an active gear change, pause
  the three-second boost and suppress its torque and traction effects. The counter, HUD message and
  shift boost use the same decision. Staging retains the limiter and cannot earn a shift. After release,
  the engine can turn to the top of its curve. Heat rises from the last over-rev state and cools below
  the red line. Speedbreaker suspends heat. At full heat a blown engine ends the run once.
- **Crashes** **[exe]**. After a contact with a vehicle, object or wall, compare the affected car's own
  three-dimensional linear speed immediately before and after that response. Ignore ground contacts,
  immobile participants, animated cars and cars already destroyed. A car is totalled if its incoming speed
  exceeds 44.703 m/s and its speed drops by more than 17.8812 m/s. Both comparisons are strict. Evaluate
  each contact separately, including either car in a pair. Closing speed, impulse and speed loss across
  the entire tick are different measurements.
- **Elimination.** During a drag race the wrecked racer leaves the running order without a finish time.
  Only the local player's destruction posts the positional `totalled` sound at the car **[exe]**.
  The standings show `Totaled` for that racer. In two recorded PC losses the surviving rival's time was
  elapsed race time times 100 divided by percent complete **[verified]**. The rewrite uses the race's
  last available progress for this estimate **[ours]**. Camera timing and damage presentation are separate.
- **Traffic.** Ambient spawning is off. See [scripted traffic](drag-traffic.md) for the physical cars placed
  by the player's entry into each event sphere.
- **Steering path.** Follow the route through the current gates. Choose the closest selectable strip of
  the road profile in the direction of travel. A fresh lateral input asks for the adjacent selectable lane
  in that direction without crossing a barrier. Keep the chosen lateral offset when the road changes,
  fitting it to the next profile. Steering looks 8 to 40 m ahead over 0 to 100 m/s. Maintain the drag
  steering controller between physics ticks. The player retains the pedals and gear requests. Release
  steering at low speed, under Speedbreaker or while facing the wrong way. On an event with no usable road
  the previous straight strip remains a fallback. The route projection, input hysteresis and handling of
  forks are approximations. See [provenance](../provenance/race-mode.md).

## 9. Speed traps

A speed-trap race (31 races) has a `SpeedTrapList` of 4 to 10 triggers **[verified]**, ranks by points
(`RankPlayersByPoints`), and has an overtime penalty (`OvertimePenaltyPerSec 10`).

- A speed trap is a **sphere** (class `radiustrigger`: `Position`, `Radius` 20 to 30 m) with a `ThreshholdSpeed` in km/h
  (88 in `1.5.3`), not a box **[verified]**.
- A speed trap fires when the racer enters its sphere. `NotifySpeedTrapTriggered(racer, trap, speed_kmh)` converts
  the speed to m/s with the factor 0.27778, stores it in the racer's slot for that trap (the trap's index in the
  `SpeedTrapList`), and, for the human racer, flashes `+%0.0f` with the unit on the HUD **[exe]**.
- A trap pays only when the speed reaches its `ThreshholdSpeed` and beats the racer's previous best at that trap
  ([career-scripts-events.md](career-scripts-events.md) section 1.3).
- A racer's points are the sum of its trap speeds in km/h, less what overtime took; the largest score ranks first
  **[verified]**. The HUD and the post-race pages show this one score, in km/h or converted to mph.
- **Overtime [verified].** From the first racer's finish on, every racer still in the race loses `OvertimePenaltyPerSec`
  points (km/h) at each whole second of the race clock. A score never goes below zero. A racer that has finished
  loses nothing more. A LAN race has no overtime **[ours]**.
- The career's per-bin speed traps (the 39 milestone traps) are a different thing: they are free-roam
  challenges ([career-milestones.md](career-milestones.md)).

## 10. What the player sees (rewrite)

The race HUD is the package's own (`hud/race.rs`, `HudState::race`) **[exe]** names and **[install]** objects
(`docs/provenance/race-mode.md` section 9):

- `POSITION_GROUP` shows the place and the number of racers (two strings), `CurrentLapTime` the clock (`mm:ss.cc`: the
  time left under a time limit, else the time since GO **[unconfirmed]** for which one the original shows). The progress group
  under it says `COMPLETE 99 %` (the racer's percent cut off, `%d %%`) for a sprint, a tollbooth and a speed-trap race, and
  `LAP 2/4` (`%d/%d`) for every other race type, a circuit and a knockout **[exe]** (`docs/provenance/race-leaderboard.md`
  section 5). The lap group of the package is the tollbooth milestone group: not bound, hidden (the tollbooth's own branch of
  the original, which hides the place group, is not done).
- **Places on the grid [verified].** The progress along the road is measured during the countdown too, clamped to 0..100, so the
  car that stands further ahead is listed first; cars that tie (all behind the start) keep the player first.
- **The leaderboard** (`LeaderBoardGroup`, `hud/leaders.rs`, `hud/leaderboard.rs`; `HudState::leaders`) **[exe]**: four rows at
  the top right under the clock, in `HUD_SingleRace.fng` only (a drag race has none, nor has a race of one racer). The rows are
  the four best placed racers, first place first; the place number is in each row. Their value text swaps every 90 HUD updates
  (1.5 s at 60 per second **[unconfirmed]**) between the racer's name and a status, through the strings' `LEAVE` and `ENTER`
  scripts (160 ms each): the rows slide out, and back in with the other text. **The slide is that swap, not a reaction to a place
  changing.** The status is, in order: `BUSTED` for a busted racer, `K.O.` for one that is out; in a speed-trap race the points in
  `KM/H` or `MPH`; `-----` for the player; else the gap to the player, `-609 FT` when the racer is that far behind and `+609 FT`
  when ahead, from the racers' percent: `|difference| * 0.01 * race length`, in feet (times 3.28084) with the imperial setting
  or in metres with the metric one (`M`), with the locale's digit grouping (`-1,312 FT`). The race length comes from the same road
  path as progress, with the checkpoint chords as fallback. The player's backing plays `HIGHLIGHT` (orange) and the others rest
  in `INIT`. Rows past the racers are hidden. The player's name is the loaded alias, else `player`. Not read: what the
  original's second integer of a row holds (the rewrite shows the place), and the row of a player who is not in the top four (the
  rewrite highlights none and measures the gaps from the player anyway) **[unconfirmed]**. Tests: `hud/leaders_tests.rs`,
  `hud/leaderboard_tests.rs`, and with the install `hud/race_install_tests.rs`.
- `321_GO_GROUP` plays its `THREE`, `TWO`, `ONE` and `GO` scripts when the countdown step changes; its two strings take
  the digit or `Go!`.
- A drag race shows `HUD_Drag.fng` (`HudState::drag`). It reuses the names of the race HUD for its speed digits and
  unit, gear (`3rdPersonGear`), needle (`3rdPersonNeedle`, which is `Drag_RPM_Needle`), shift light, redline mask, turbo
  dial, nitrous group and speed breaker, and the same place, clock and countdown objects **[install]**, so the same
  bindings drive them. See the drag-specific scales and scripts below.
- The generic message group (`Hud_GenericMessage`: group `0xE0BA07EC`, player `0x32A7A521`, two strings named `0xDA768EA6`)
  carries every line the HUD says outside the countdown: the lines below, the split time ([split-time.md](split-time.md)),
  the speed-trap line, the race-over message ("You won", "You finished 3rd", "Race lost", "Challenge complete") and the
  challenge line. Only a solo speed-trap race needs the separate score card.
- **What a race says on the way** **[exe]**. Reaching a checkpoint has no line and no sound of its own in any race type:
  the original only notes the time (for the split time) and moves the goal on.

  | Race | When | Line | Script, icon |
  |---|---|---|---|
  | circuit, knockout | a lap but the last is done, and no line is up | `LAP TIME`, the lap's time | `0x8AB83EDB`, the clock |
  | tollbooth | a tollbooth with a time bonus | `TIME BONUS!`, `+` and the bonus | `0x8AB83EDB`, the clock |
  | tollbooth | 2 s after that, for 2 s | `NEXT TOLLBOOTH`, the time left, running | the same line goes on |
  | tollbooth | 10 s left, over any other line | `HURRY!`, the time left, running | `0x821E6378`, from 5 s `0x4F79CBA2`; both repeat every 1.2 s, no icon |
  | speed trap | a trap passed | the speed | `0x8AB83EDB`, the flasher |

  The times are written as the split time's are. In the rewrite: `scenes/world/race/lines.rs`.
- The finish line shows red flares from the start of the race: the finish trigger's `ParticleEffect` (`fxgame_flare_red`)
  at a point each side of the line, `FlareSpacing` metres from its centre ([race-finish-effects.md](race-finish-effects.md)
  section 1; `scenes/world/finish_flares.rs`). They stay while the post-race screens are up.
- The groups `TOLL_BOOTH_GROUP`, `SPRINT_GROUP`, `SPEEDTRAP_GROUP` and `RIVAL_GROUP` are not in the HUD packages: they
  are objects of the photo screen `InGamePhotoMaster.fng` and of no other package (checked against every package of the
  install, `hud/install_tests.rs`). They are the groups of the win photo, section 11. The `*Stat` strings,
  `Hud_RaceOverMessage`, `Hud_TimeExtension`, `Hud_WrongWIndi` and `Hud_Coundown` are strings of the executable's Lua and
  message tables, objects of no package. The tollbooth icon (`Tollbooth_Icon.tga`) sits in the lap group and shows with
  it; the speed-trap points have no object.
- The drag tachometer's face is `DRAG_RPM_<scale>_LINES` and its redline mask angle comes from the executable's drag
  table **[exe]**. Load the single-player HUDTEXDRAG pack and the four numbered RPM faces in DYNTEX.
  Normalize the RPM to the chosen face and clamp to 0..1. Needle rotation is 87.5 degrees times that
  fraction minus 43 degrees. The turbo needle turns from -200 to -270 degrees over -20 to 20 psi.
  Nitrous mask rotation goes from -48 degrees to zero and the engine heat mask from -26.5 degrees to
  zero. Activate the heat icon above 10 percent and pulse the bar and icon above half heat. Display
  the gear in white with reduced opacity during a shift. Use the same shift decision for the light, result and bonus. In the gear below top,
  show blue from 1.5 optimal ranges below the shift point up to the bonus window, green in the
  window, and red from the red line (the heat symbol replaces the red light above half heat).
  First gear requires grip. On an upshift play Early, Good, Perfect or Overrev on the shift group
  and update both the shadow and foreground strings. Suppress the advice during staging and shifts. A HUD preview with no live gearbox still estimates it at 95 percent of red line.
  The second `TAC_NUMBERS` string
  (`0xA48393EA`) is the gear digit's unlit ghost: the race HUD has the same pair, the gear (`0xB84589BE`, alpha 230) and a
  `8` at the same place (`0x07091622`, alpha 80), so it stays as authored.


## 11. Results

At the end of the race the player's placing (1 for first) and the time go to the post-race flow. In career mode the
result is applied to the Blacklist ([career-blacklist.md](career-blacklist.md) section 4.2): the event id is the
race's name without the vault prefix (for example `1.5.2`), the placing is the player's final rank (a player who is
out of the race, or whose time ran out, counts as last), and cash is paid on a first place
([career-economy-flows.md](career-economy-flows.md) section 7). Quick race has no career effect.
A won boss race in career opens the next step of the bin; the bounty and SMS glue is in the career crate.

**The flow after the finish** follows the career's race graph ([career-scripts-events.md](career-scripts-events.md)
section 1.1) **[verified]** in the Lua graphs and **[exe]** for the screens (`docs/provenance/race-mode.md` section 10):

1. `raceover`: the race-over message shows for `RaceOverMessageDuration`, 3 s: the HUD's generic message group says
   "You won", "You finished 3rd", "Race lost" or "Challenge complete" (Interact skips the wait).
   After a local drag wreck the player timer stops and the camera follows the car with the HUD hidden. The
   Totaled message starts when the driving camera returns. Both drag losses use the short generic message
   script without an icon, distinct from a green checkpoint line. The standings appeared 3.25 real seconds after
   the destruction sound in two PC runs. The wreck has a distinct message from a blown engine, which has
   no impact shot. Both disable propulsion and apply the service brake and handbrake. The car still has
   momentum during the shot. Race teardown releases these controls. See [the camera rules](game-moment-camera.md).
2. `postrace` after a win: the win photo, `InGamePhotoMaster.fng` (`frontend/photo.rs`): a tilted polaroid whose window
   is transparent, over the frozen world seen from the race's finish camera (a replay camera in the player's car space,
   [race-finish-effects.md](race-finish-effects.md) sections 2 and 3), with the finish line's flares behind the car.
   The selected picture fixes the title and result layout. Normal drag and sprint photos share the sprint text
   group. The rival group belongs to the career boss picture across disciplines. Race times show hundredths,
   omitting minutes below one minute. Timed results show finishing speed. A speed-trap race shows its total
   in the chosen units. Tollbooth photos show the run, speed and time remaining. Hide cash for a zero award
   and for Quick Race. **[decomp]** Its buttons are Continue (Enter), Race Stats (key 2) and
   Restart (key 1).
3. Race Stats, or a race that was not won, shows `PostRace_Results.fng` (`frontend/post_race/`): the **standings** page first
   (place, name, finishing time), and the second button (key 2) walks on to the statistics, the stages and back; the full
   rules are [race-results.md](race-results.md). The old lap table of one racer is now the stages page of a circuit. A win
   and a loss take the same screen: the Lua graph sends a loss to a "losing screen" hook that is a stub in this build, and
   the native summary offers retry and quit **[unconfirmed]**.
4. The screen answers `enterfreeroam` (Exit: Enter or the pad's first button), or `restartrace` (Restart: the key 1 or
   the pad's second button, to `prerace`, which starts the same race again) after the in-race question (header
   ATTENTION, OK and Cancel, Cancel focused). Exit goes to free roam, except for an event of the challenge series (the
   series screen) and a race started from the Quick Race menu (back to that menu, the world unloaded). The console
   footer's stats button, the online gamer card, mute and feedback buttons are hidden.
5. `outronis` (a cutscene at the race's `OutroNIS` marker), the outro message and movie: **not done, blocked**. Only
   one race of the install sets `OutroNIS` (`16_nis_rog_razor`, `EndingNis03`) and the final pursuit uses `EndingNis04`
   (the Lua graph); the install has no other outro. The rewrite has no NIS player: the cutscene bundles
   (`NIS/Scene_*_BundleB.bun`, 87 files) are read only as far as `docs/formats/animation.md` says, and the bust sequence
   falls back the same way.
6. `PostRaceActivity`: a won career race (or a prologue race) goes on to the race its `PostRaceActivity` names, which
   starts at once (29 races of the install chain this way: the prologue, the boss approaches); a loss leaves the chain
   **[unconfirmed]**. Tested by `race start 1_7_3_drag demo career`, which went to `4_2_1_sprint` on Continue.

A pursuit challenge shows `PostRace_Pursuit.fng` (`frontend/pursuit_results.rs`): the chase's length, escape time, cops
damaged and destroyed, roadblocks dodged and cost to state, the challenge's own row as `value / goal`. A speed trap in
free roam shows `SPEEDTRAP_GROUP` of the photo screen (the speed and the bounty). A chase that banks milestones shows `PostRace_MilestoneRewards.fng` (`frontend/rewards.rs`): the milestone and its
bounty one at a time (Accept steps on), and the car's bounty. The words are the rewrite's own
(`scenes/world/career/rewards.rs`).

## 12. Abandoning and restarting

`AbandonRace` ends the race for the player without a result; `RestoreStartPositions` puts every racer back on
the grid for a restart **[exe]** names. The rewrite supports `race stop` (abandon, no result) and, on the post-race screen, Restart.
The player's reset key keeps working in a race. The pause menu's Resume Race and Restart items and what a restart resets are in
[race-restart.md](race-restart.md).

## 13. What the rewrite runs (status)

| Part | Where |
|---|---|
| Gates, course, laps, ranking, the clock, knockout, speed-trap points, tollbooth bonus, catch-up | `libs/blackbox-race` (pure, tested) |
| The race parameters and the opponents' characters from the install | `crates/nfsmw-data/src/gameplay/params.rs` |
| Starting a race (from a zone, `race start`, or a quick race), the grid, loading the opponents' cars | `scenes/world/race/start.rs`, `load.rs` |
| The running race: positions, events, goals, catch-up | `race/flow.rs` |
| The opponents' route, its shortcuts, and far racers | `race/route.rs`, `shortcuts.rs`, `ai/racer_route.rs`, `ai/car/stand_in.rs` |
| The drag race's steering assist and lanes | `race/drag.rs`, `drive/grid.rs` |
| The result, the career glue and the clean-up | `race/finish.rs`, `career/events.rs` (`career_race_finished`) |
| The place, lap, clock, progress and 3-2-1-GO | `hud/race.rs` (the HUD package's objects) |
| The leaderboard | `scenes/world/race/card.rs` (`race_leaders`), `hud/leaders.rs`, `hud/leaderboard.rs` |
| The banner, the points and the race-over message | `hud/race_card.rs` (egui) |
| The post-race screen (three pages), the rewards screen | `frontend/post_race/`, `frontend/rewards.rs`, `race/report.rs`, `libs/blackbox-race/src/stats.rs` |
| The finish line's flares, the win photo's camera and backdrop | `finish_flares.rs`, `race/flares.rs`, `photo_shot.rs`, `frontend/photo.rs` ([race-finish-effects.md](race-finish-effects.md)) |
| The mods' view of the races | `modding/races_feed.rs`, `backends/races.rs`, `race/mods.rs` |
| The minimap blips (next checkpoint, racers, speed traps, race starts) | `race/blips.rs`, `hud.rs` |
| The console | `race list|start|status|stop|mod`; `race start <race> demo` puts the player's car at each gate in turn (a test aid, not original behaviour), so a whole race, its result card and its career glue can be run offscreen. The install test `every_install_course_can_be_finished_by_walking_through_its_gates` walks all 212 courses (laps included) through the same rules |
| Quick Race, Custom Race | `frontend/quick_race.rs`, `frontend/custom_race/` |

Differences from the original that the rules above call out: the countdown is 3 s; the lines above that have no package object are an egui card; the
post-race flow has no outro and no losing screen of its own; a player who is busted in a race
is not handled (the pursuit's own bust flow runs); `SharedCheckpoints`,
`TokenValue` (cash grab) and `BarrierExemptions` are not used; `Shortcuts` are used (`race/shortcuts.rs`,
[ai-racers-route.md](ai-racers-route.md) section 2; not compared with the original in a running game); the sudden-death, cash-grab, checkpoint-race
and jump types do not occur in this install.

## 14. Pursuit challenges

**Police in races.** A pursuit race (`PursuitRace`, 37 races) and a pursuit challenge have their own police. An ordinary race
has the ambient police of its data: `CopsInRace` is True for 108 races **[verified]**, and with it the race starts clear of cops,
locks them out for a while and then lets patrols in, with the chase rules of a race
([ai-pursuit-context.md](ai-pursuit-context.md), "Statistics in a race", "Start" and "End of a race"). A Heat Level chosen in
the custom race page replaces that: None bars the cops, a level starts a chase at the green light **[ours]**. In a race without
police the cops are barred (`CopManager::bar`, set each frame by `race_bars_cops`): none spawns or stays, a chase that is on is
ended when the race starts, and neither the lockout timer nor a 911 call lifts the bar. The bar ends with the race. While a race
runs the minimap shows its own route only: no garages, car lots, safe houses, free-roam speed traps or other races' start icons,
and no entry discs are drawn on the road.

A `challenge` race has no checkpoints, no finish and no opponents (`rewrite/scenes/world/race/challenge.rs`). It runs
as [career-scripts-events.md](career-scripts-events.md) section 6.1 says **[verified]**:

- The car goes to the race's start at `InitialPlayerSpeed` (a rolling start) and a chase begins at `ForceHeatLevel`
  once the car stands. [Opening units](ai-pursuit-scripted-spawning.md#challenge-opening) use the race's
  `CopSpawnPoints` and `CopSpawnType`. The heat row supplies reinforcements.
- The race's statistic (`MilestoneName`) is compared with `ThreshholdValue` every frame: the value must reach it,
  except the evasion time, which must be at or under it when the chase ends in an escape. Reaching it shows
  "Challenge complete" once.
- The challenge is won by escaping once the value is reached. A bust, or an escape short of the value, loses it.
- Statistics the world has: pursuit length, cops damaged, cost to state, bounty, infractions, evasion time. Roadblocks
  dodged counts a roadblock the car came within 40 m of and then went 90 m past **[unconfirmed]**. Spike strips
  dodged count when a car came within 40 m of a laid strip and went 90 m past it without driving onto it
  (`ai/spikes.rs`, `Dodges::track_spikes`) **[unconfirmed]**, so the `tire_spikes_dodged` challenges can be completed.
- A win in a career is passed to the Blacklist like a race win (cash 0). Every event of bin 19 but `19.8.31` won in
  the session sets the challenge series flag **[unconfirmed]**; the won events are not saved.
- The unlock ladder: a side-bin race (events `18.*`, `19.*`, `21.*`) is open when its record has `InitiallyUnlocked`
  (`19.8.1`, `19.8.32`, `19.9.70`) or a race won in the session lists it in `UnlockRaces` (`scenes/world/career/ladder.rs`).
  A locked one has no start icon and refuses entry. The won events are not saved, so a new run starts the ladder again.
- Not done: the final pursuit `1.8.1` (its win trigger), and the result screens (`PostRace_Pursuit.fng` is not bound; the race card
  says "Challenge complete" or "Challenge failed").

## Open questions

1. The countdown board's cadence (three numbers a second apart is read from the package's scripts, not from the Lua graph).
2. The amount of a tollbooth time bonus.
3. The exact progress formula (`+0x18` is written by the AI routing code, not read here).
4. Whether the player's loss on a knockout is decided at the end of the race.
5. The trigger test's axes ([formats/gameplay-races.md](../formats/gameplay-races.md) open question 1).

### Speed camera feedback

The player's scoring pass shows the rounded speed in the chosen unit with a plus sign.
Use the joint 2.4 second message animation and the speed camera icon animation, then
restore the takedown texture on the next takedown. Use the same remaining course
cameras for the minimap and the world (see world-activity-icons.md).

Race clocks show seconds and two hundredths below one minute, then minutes with
zero-padded seconds and hundredths. The pursuit stopwatch has its own format.

Use the standings' speed sum after any overtime loss. Convert m/s to km/h for
the HUD, then to miles per hour for an imperial display. The rotating leaderboard
shows totals for each racer. Reserve the separate score card for solo events
that have no leaderboard.

### Human drag steering at the wheels

The driving line chooses a lane. The lane controller already returns wheel demand
as a share of the available lock. When it owns steering, apply the non-player
steering path for that physics step. The normal pad range and rate would scale a
second time, especially at high speed. Keep the driver's gearbox, pedals, tyres,
contact response and launch. Steering returns to the selected device when the
assist is released. An input over the lane threshold changes the target once
until the input is released. The reversal and road edge rules above still apply.
