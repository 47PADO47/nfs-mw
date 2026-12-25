# Race mode (`libs/blackbox-race`, `crates/nfsmw/src/scenes/world/race`, `ai/racer.rs`)

- **Specs:** [race-mode](../specs/race-mode.md), [ai-racers](../specs/ai-racers.md),
  [ai-racers-route](../specs/ai-racers-route.md), [ai-racers-catchup](../specs/ai-racers-catchup.md); data in
  [formats/gameplay-races.md](../formats/gameplay-races.md).
- **Restricted sources read:** `speed.exe` v1.3 in Ghidra (read only: no function was renamed, retyped or changed in the
  project), the install's `GLOBAL/gameplay.bin` through the Rust reader (**[verified]**), and the repository's
  existing specs. The decompiled class sources (`GRaceStatus.cpp` and friends) were **not** read in this pass:
  fetching them was refused by the environment, so nothing below is **[decomp]** unless a spec of this repository
  already carried it.
- **Evidence tags:** [docs/README.md](../README.md#evidence-tags). **[exe]** = read from the machine code or data of
  `speed.exe` (understanding only; no code or bytes are copied); **[verified]** = measured on the install.
- **Implemented:** 2026-10-20, from the specs, without the executable's code open.

## 1. How the executable was searched

1. `search_strings` for `Racer`, `Checkpoint`, `Countdown`, `Staging`, `Drag` and the `MMICON_` family.
2. The references to a string, found with a small inline Ghidra script (`ReferenceManager.getReferencesTo`), name the
   function that uses it. The inline scripts run as Java; Python scripts fail to compile in this server.
3. `get_functions` with `decompiled_code` for each function (only for reading; the output is not kept). The functions
   that Ghidra has not created (`LAB_` addresses) were read with `disassemble_bytes`.
4. The attribute-hash constants inside the functions were matched to field names by hashing candidate names with the
   repository's own `vlt_hash` (a throwaway test, not kept).

## 2. The script binding table, `FUN_0061e750` **[exe]**

One function registers every Lua-callable name with its native routine. The `GRaceStatus` group (the global race status,
`DAT_0091e000`) and the neighbouring game calls:

| Name | Routine | Name | Routine |
|---|---|---|---|
| `NotifyCheckpointReached` | `0x006117f0` | `NotifyLapFinished` | `0x00611850` |
| `NotifyRaceFinished` | `0x006119f0` (no function yet) | `NotifyRacePlacement` | `0x0060aa00` |
| `NotifySpeedTrapTriggered` | `0x0060a7b0` | `KnockoutRacer` and `TotalRacer` | `0x00611440` (the same routine) |
| `SetRacerGoal` | `0x00611700` | `SetRacerLapsLeft` | `0x00604db0` (no function) |
| `StartRace` | `0x0060dbd0` | `StartRaceTimers` | `0x00604ef0` (no function) |
| `SetAllStaging` | `0x0060df70` (no function) | `NotifyCountdownDone` | `0x0060e160` (no function) |
| `InitRacers` | `0x0061dbe0` (no function) | `CalculateRanking` | `0x006058b0` (no function) |
| `SetNextCheckpointPos` (method) | `0x005fe660` | `AwardBonusTime` (method) | `0x005fe600` |
| `AddCheckpoint` (method) | `0x005f5c20` (no function) | `ClearCheckpoints` | `0x005eeb40` |
| `AddRacer` | `0x00601f90` | `ClearRacers` | `0x005e30a0` |
| `EnterSuddenDeath`, `SetActivelyRacing`, `SetTaskTime`, `DisableBarriers`, `EnableBinBarriers`, `SetHasBeenWon`, `SetRoaming`, `SetIsLoading` | small routines `0x00604030` to `0x005dbf00` | `AbandonRace`, `JumpToCarLot`, `JumpToSafeHouse` | `0x0060deb0`, `0x00605250`, `0x006052b0` |
| `ShowRaceOverSummary` | `0x006120c0` | `EnterPostRaceFlow` | `0x00611f20` |
| `ShowWinningPostRaceScreen` / `ShowLosingPostRaceScreen` | `0x0060e240` / `0x0060e230` | `RestoreStartPositions` / `SaveStartPositions` | `0x0060aa50` / `0x00604e90` |
| `AllRacersDone`, `AllHumanPlayersDone`, `GetNumRacers`, `GetRacerIndex`, `GetRacerElement`, `GetRacerCharacter`, `RacerIsHuman` | `0x006051f0`, `0x0060e0a0`, `0x00604e00`, `0x0060dae0`, `0x0060db60`, `0x00604de0`, `0x00611e20` | `IsRaceCompleted`, `IsRaceUnlocked`, `UnlockRace`, `AddEngagedRace` | `0x006051b0`, `0x00605170`, `0x00612140`, `0x00604b50` |
| `IsActiveSpeedTrap`, `IsActiveMenuGate`, `EnterGateZone`, `ExitGateZone`, `EnterEngagableTrigger`, `ExitEngagableTrigger` | `0x00611e80`, `0x00604e40`, `0x00611fb0`, `0x00611ff0`, `0x00604f80`, `0x00604fd0` | `SetCopsEnabled`, `NoNewPursuitsOrCops`, `ForcePursuitStart`, `PreventPlayerBeingBusted` | `0x00604f40`, `0x0060aab0`, `0x0060aac0`, `0x0060ae00` |
| `SetPlayerStartPosition`, `WarpPlayerToTrigger`, `ResetTrigger`, `WarpToMarkerWhenRoaming`, `ShowTriggerIcon`, `HideTriggerIcon` | `0x00611670`, `0x00611570`, `0x00604d10`, `0x00605930`, `0x00604d20`, `0x00604d30` | `ForceAIControl` / `ClearAIControl` | `0x006123b0` / `0x00612420` |

The Lua state graphs call these; the bytecode was not decompiled (open item). The race type of a collection is
`EventIconType` looked up in the 11-entry table at `0x008f5cd8` (string pointer, type number) in this order:
`circuit` 1, `p2p` 0, `drag` 2, `knockout` 3, `tollbooth` 4, `speedtrap` 5, `cashgrab` 7, `checkpointrace` 6, `challenge`
8, `speedtrapjump` 9, `milestonejump` 10 (the strings sit at `0x008a3b0c` to `0x008a3b9c`) **[exe]**.

## 3. The race status object `DAT_0091e000` **[exe]**

Offsets inside the object (inferred from the routines above; names are this repository's):

| Offset | What |
|---|---|
| `+0x18 + n * 0x194` | racer record `n` (404 bytes); the racer count is at `+0x1958` |
| `+0x1960` | an event is underway (non-null while a race runs; the autosave reads it) |
| `+0x1964` | state flag; `1` is the idle value (`CalculateRanking` does nothing then) |
| `+0x1968` | the race parameters (`GRaceParameters`): `+4` a cached type byte (`+0x2b` of the record it points to), `+8` the attribute collection, `+0xc` and `+0x10` lazy-load stubs |
| `+0x1970` to `+0x1978` | the race clock: start time, elapsed share and a running flag |
| `+0x1980` | the bonus time total (`AwardBonusTime` adds to it) |
| `+0x1990`, `+0x1994` | the next-checkpoint marker objects (`SetNextCheckpointPos` moves them to the checkpoint) |
| `+0x19b8` | the next checkpoint's object |
| `+0x19bc ...` | per-racer, per-lap time tables (`NotifyLapFinished` fills `(racer * 16 + lap) * 4`) |
| `+0x1c3c ...` | per-racer, per-lap, per-checkpoint time table (`((lap * 16 + racer) * 16 + checkpoint) * 4`) |
| `+0x454c`, `+0x4550` | traffic density and traffic pattern hash set by `StartRace` |

Racer record fields used by the routines read **[exe]**: `+0x00` the vehicle key, `+0x04` an AI-control flag, `+0x10`
rank, `+0x14` rank among racers with a driver, `+0x18` percent complete (set to 100 by `NotifyRaceFinished`), `+0x1c`,
`+0x1d`, `+0x1e` the three eliminated flags (knocked out, totalled, busted), `+0x21` finished, `+0x28` laps completed,
`+0x2c` checkpoints reached this lap, `+0x120` points (the rank-by-points key), `+0x14c` to `+0x154` the finish time,
`+0x158` to `+0x160` the lap clock, `+0x164` to `+0x16c` the checkpoint clock, `+0x150` the stored finish time.

## 4. Functions read, with what each does (own words)

- `0x005fde80` (ranking): copies the racers into a pointer list, bubble sorts it with the comparison below or, when
  the race's bit-9 flag (`RankPlayersByPoints`, attribute `0x5EC1880F`) is set, by the points float (with a special case
  when the two points add up to at most 1), then writes each record's rank and the rank among racers that have a driver.
- `0x005e31d0` (the comparison): finished racers by finish time; a finished racer before an unfinished one; racers with
  an eliminated flag after the others (compared by the number `0x00565f20` returns, the time or distance of
  elimination); otherwise more laps first, then larger percent.
- `0x006117f0` (`NotifyCheckpointReached`): finds the racer, stores the checkpoint time and the lap clock in the tables,
  then calls `0x00600660`, which advances the racer's checkpoint counter only when the reported number is the counter
  plus one, restarts the checkpoint clock, and resets the intermediate flag.
- `0x00611850` (`NotifyLapFinished`): stores the lap time, sets the completed laps with `0x00602200`, re-ranks, and for a
  knockout race (type 3) applies the knockout rule of the spec section 7 using `0x005facd0` (the opponent count) and
  `0x005fc6e0` (attribute `0x181462DA`, `KnockoutsPerLap`). The knocked racers go through `0x00611440`.
- `0x006119f0` (`NotifyRaceFinished`, disassembled): sets the racer's percent to 100 (`0x42C80000`), re-ranks and, for a
  human racer that is not AI-controlled, takes the finish path.
- `0x0060dbd0` (`StartRace`): clears the race flag, starts the race timers, posts the `Game_StartRace` event
  (`0x00897200`, also posted from `0x004c2340`), reads the traffic density (`ForceTrafficDensity`, attribute
  `0x5E161BBA`; a drag race, type 2, sets it to 0), the traffic pattern name hash, sets the heat of every racer's car to at
  least `ForceHeatLevel` (attribute `0xE4211F4F`), turns the AI-control flag off for the racers and calls the helpers that
  place the racers.
- `0x005fe090` (the race clock): time left = `TimeLimit` (attribute `0x7585F041`, `0x005fc260`) + the bonus total
  (`+0x1980`) minus the elapsed time; floored at 0; 0 when the limit plus the bonus is not above 0.
- `0x005fe600` (`AwardBonusTime`): appends the current time left to each racer's bonus list and adds the seconds to the
  bonus total.
- `0x005fe660` (`SetNextCheckpointPos`): stores the checkpoint object and moves the two marker objects to its position;
  the markers are removed when the object is null or the race has no checkpoint markers.
- `0x00611700` (`SetRacerGoal`): gives a racer's AI a goal object: it asks the racer's vehicle for its AI interface,
  puts the goal's position and orientation into it, and, when the racer is the local player, moves the next-checkpoint marker.
- `0x0060a7b0` (`NotifySpeedTrapTriggered`): reads the speed (km/h), the stat `speedtrap_speed`, converts with the factor
  `0.27778` and stores the m/s value for the racer and the trap; for the human racer flashes `SPEEDTRAP_FLASHER_ICON` with
  the text `+%0.0f %s`, using one of two unit strings by the metric setting.
- `0x0060aa00` (`NotifyRacePlacement`): posts the event `0x20D60DBF` with the racer, rank and race.
- `0x005faa20` (race type): returns the cached type byte, or looks `EventIconType` up in the table of section 2.
- `0x0060dae0` (`GetRacerIndex`): the 1-based index of a vehicle in the racer list, -1 when it is not there.
- `0x005dc260` and `0x005dc2f0`: the two time table writers named in section 3.
- `0x005694e0` (HUD file by layout number): 2 `HUD_Drag.fng`, 3 `HUD_Player1.fng`, 4 `HUD_Player2.fng`, 5
  `HUD_Drag_Player1.fng`, 6 `HUD_Drag_Player2.fng`, any other `HUD_SingleRace.fng`.
- `0x0067f0d0` (vehicle behaviour names): for a human driver with the drag flag (`+0x144 == 1`) the input behaviour is
  `InputPlayerDrag`, else `InputPlayer`; the damage behaviour is `DamageDragster` for the drag flag; the engine
  behaviour is `EngineDragster` for the drag flag and one engine type; `SuspensionSimple` for the driver classes 3, 4
  and 6; `RBRemote` for class 6 (remote); `InputNIS` and `EngineSpline` for scripted cars.
- `0x00795290`: reads three comma separated lists of ten numbers, `CIRCUIT_TIER_POINTS`, `SPRINT_TIER_POINTS` and
  `DRAG_TIER_POINTS`, from a `conf` block into `DAT_009b3e20` (the online ranking's tier points).

## 5. Strings and their users **[exe]**

| String | Used by |
|---|---|
| `MMICON_AIRACER_%d` (`0x008a1f88`) | `0x0059d500` (the minimap's blip builder, at `0x0059d8b8`) |
| `MMICON_CHECKPOINT` (`0x008a0174`) | `0x0059d500` (at `0x0059d9bc`) |
| `MMICON_COPCAR_%d` (`0x0089d924`) | `0x0059d500` (minimap) and `0x00531060` (world map) |
| `MMICON_SPRINT_%d` (`0x008a0280`) | `0x0059d500` (minimap), `0x00530df0` (world map) and a table at `0x008f3ad4` |
| `MMICON_ROADBLOCK_%d` (`0x0089d938`) | `0x00531350` (world map only) |
| `MMICON_DRAG_%d`, `MMICON_SPEEDTRAP_%d`, the other race icons | no direct reference (built from the table at `0x008f3ad4`) |
| `HUD_Drag.fng` (`0x0089fbdc`), `HUD_Drag_Player1.fng` | `0x005694e0` |
| `EngineDragster`, `DamageDragster`, `InputPlayerDrag` | `0x0067f0d0` |
| `RACERNAME_%03d` | `0x005dc829` (the racer name lookup) |
| `scroll_racers_%d` | `0x00558b20`, `0x0055c450` (online lobby lists) |
| `SPEEDTRAP_FLASHER_ICON`, `+%0.0f %s`, `speedtrap_speed` | `0x0060a7b0` |
| `Checkpoint %d` (`0x008a38ec`) | no reference found |
| `RaceResultStat` | `0x00872c36` (inside a type descriptor table) |

## 6. Attribute names confirmed by hashing **[verified]**

`EventIconType` = `0x0F6BCDE1`, `KnockoutsPerLap` = `0x181462DA`, `TimeLimit` = `0x7585F041`, `RankPlayersByPoints` =
`0x5EC1880F`, `SpeedTrapList` = `0x822179D1`, `ForceTrafficDensity` = `0x5E161BBA`, `CashValue` = `0xD8BAA07B`,
`ForceHeatLevel` = `0xE4211F4F`.

## 7. Data findings that fix a rule **[verified]**

- A tollbooth race's `Checkpoint[]` list holds the `time_bonus_checkpoint*` triggers in line with the plain checkpoints;
  each carries `TimeBonus` as an `Int32` (25, 35 and 160 s in `2.4.3`).
- A speed trap is a `speedtrap` collection of class `radiustrigger` (a sphere): `Position`, `Radius` (20 to 30 m) and
  `ThreshholdSpeed` (88 km/h in `1.5.3`). It is not a box trigger.
- The stored `Dimensions` of a checkpoint are half sizes: the first checkpoint of `10.2.1` stands 22 m above the road it
  crosses with a stored height of 40, which a full-size box would miss, and the AI racers cross it as half sizes only.

## 8. Dead ends and what was not read

- The decompiled class sources (`GRaceStatus.cpp`, `GRace.h`, `AIVehicleRacecar.cpp`): fetch refused; the specs that
  carry them (`ai-driver-speed-skill.md`, `ai-driver-control.md`) were used instead.
- The Lua state graphs and their countdown timing; `InitRacers` (`0x0061dbe0`), `SetAllStaging` (`0x0060df70`),
  `NotifyCountdownDone`, `StartRaceTimers`, `CalculateRanking` and `AddCheckpoint` have no function in the project, so
  only their first instructions were seen.
- The inline script for string references printed old compile errors from other scripts in the user's
  `ghidra_scripts` folder; they are not from this work and were left alone.
- `MMICON_ROADBLOCK_%d` is **not** an object of `HUD_SingleRace.fng` (checked by hashing the name in the package), so
  the in-game minimap has no roadblock icon; the world map (`WorldMapMain.fng`) has `MMICON_ROADBLOCK_0` and `_1`.
- `HUD_Drag.fng` exists in the install, but none of the minimap race icon names is an object in it.

## 9. Countdown, start speed and HUD names **[exe]** **[install]**

- **`InitialPlayerSpeed`** (`vlt_hash` `0x3A0E4B19`) has one reader, `0x005fc4a0`, called only from `0x00600540`. That
  function fills a racer record from the vehicle's own state: the position, then the live speed (a virtual call that
  returns a float) into the same slot, and only when that speed is `0.0` it takes `InitialPlayerSpeed` instead. The
  attribute is therefore in the unit of the vehicle layer's speed, metres per second, and there is no conversion in
  between **[verified]** for the unit, **[inferred]** that the vehicle call is a speed in m/s (no scale factor is applied
  in this function). Other race attribute readers (`NumLaps`, `RollingStart`, `StartPercent`, `PlayerCarType`,
  `PlayerCarPerformance`, `PostRaceActivity`, `IsLoopingRace`, `RankPlayersByDistance`, `ThreshholdSpeed`, `StartTime`,
  `TOD`, `BustedLives`) sit in the same table of small getters at `0x005d9840` to `0x005da6e0`; `DoCountdown`,
  `RaceOverMessageDuration`, `TerminateRaceTime`, `SharedCheckpoints`, `TimeBonus`, `TokenValue` and `ResetsPlayer`
  have no constant in the executable, so they are read by name in the Lua graphs.
- **Countdown:** `StartCountdown` (used by `0x0044cc10`), `MCountdownDone` (`0x004b3a50`) and `NotifyCountdownDone`
  exist, but the cadence is in the Lua graphs. The FEng package `HUD_SingleRace.fng` carries the group
  `321_GO_GROUP` (fe-hash `0xA7B3AA16`) with the scripts `THREE`, `TWO` and `ONE` (1200 ms each: fade in 0 to 100 ms,
  hold, fade out 1100 to 1200 ms) and `GO` (3200 ms). Three number scripts started a second apart give the 3 s
  countdown **[inferred]**; `COUNTDOWN_SECS = 3.0` stays, now with this evidence.

## 10. Opening D-Day rolling handoff

In the stock PC `IntroNisDD`, scene vanish is frame 1290 at 30 Hz. The two car tracks extend to 45.067 s.
The last archived native scene sample at scene time 42.9311 s places the two racers side by side near the exit.
Over the preceding four seconds both cars move at about 33.3 m/s. The stock race starts at sim 43.605 s with
both cars together, and the first post-GO sample (at +0.184 s) has speeds 33.67 and 33.60 m/s and a 3.04 m gap.
The authored final-frame displacement agrees with that motion. The rolling start reader in section 9 retains a
moving car's incoming speed before falling back to the race attribute. The cut pose and speed preserve this
handoff for the single-player opening. Stage placement still uses the road surface for height and attitude.
In a remake trace with only the physical handoff, the Mustang already carried 33.345 m/s on its first tick,
but its controller asked for 0.533 m/s and full brake. The stock Mustang still carried 33.60 m/s at +0.184 s.
The remake reinitializes the governor and request at the staged car's actual release speed, following the
existing live-speed initialization of a driver that takes over a moving car.
- **Gate half sizes:** see section 7; no executable reader of the dimensions was found, the evidence is the install.
- **HUD objects** (fe-hash matches in `HUD_SingleRace.fng`): `321_GO_GROUP`, `POSITION_GROUP` (`0x0FC5B7A0`, two
  strings: place and racer count), `TIMER_ICON`, `CurrentLapTime` (`0x30D9802E`), the race information group
  (`0xB1C5ED0D`) with the lap group (`0x1A091045`, current and total lap strings) and the progress group
  (`0xE3DDCD09`, a percentage and `COMPLETE`). `TOLL_BOOTH_GROUP`, `SPRINT_GROUP`, `SPEEDTRAP_GROUP`, `RIVAL_GROUP`
  and the `*Stat` names are executable strings that are not objects in this package.
- **Post-race screens:** `PostRace_Results.fng` (`0x00642140` case 0, `0x00549460`, `0x0057ca60`),
  `PostRace_Pursuit.fng` (case 1) and `PostRace_MilestoneRewards.fng` (`0x00641fe0`) are pushed by name through
  `0x005257f0`; `EnterPostRaceFlow` and `ShowRaceOverSummary` (`0x006120c0`) are Lua-callable.

## 10. The post-race screens **[exe]** **[install]**

- **Packages** (`GLOBAL/InGameB.bun`): `PostRace_Results.fng` (149 objects), `PostRace_Pursuit.fng` (95),
  `PostRace_MilestoneRewards.fng` (51). `0x00642140` pushes the first or the second by its argument (0 or 1);
  `0x00641fe0` (`EShowMilestones`) pushes the third; both go through `0x005257f0`, which pushes a screen by name.
- **`PostRace_Results.fng`**: a title (`RACE RESULTS`), the racer's name between two arrows (`PLAYER`, with the shoulder
  glyphs `L1.tga` and `R1.tga`), a header (`Lap`, `Pos.`, `Time`) and 10 rows of three strings (the row `n` strings are
  the name hashes `0x38B136A7 + n`, `0x85AB7368 + n` and `0xD2A5B029 + n` for 1 to 9, and `0x4ED80BD8`, `0x3B19E0B9`,
  `0x275BB59A` for the tenth). The footer has Exit (Enter, `Cross.tga`), Restart (key 1, `Circle.tga`) and Stats (key 2,
  `Square.tga`). The package answers these to the game: `PAD_ACCEPT` (`0x406415E3`), `PAD_BUTTON0` (`0xC519BFBF`),
  `PAD_BUTTON4` and `PAD_BUTTON5`, `PAD_LTRIGGER` (`0x5073EF13`) and `PAD_RTRIGGER` (`0xD9FEEC59`); the roles of Exit,
  Restart and the arrows follow the glyphs and the labels, not a read of the screen class **[unconfirmed]**. What the
  columns count (a lap table of one racer, the arrows switching racer) follows the headers **[unconfirmed]**.
- **`PostRace_MilestoneRewards.fng`**: a milestone line (`0xE526D0D2`), a bounty line (`0xE1045A4F`), the total
  (`0x324F7792`), a big icon (`0xFCC8A`) whose script `0x5079C8F8` posts the messages that bring the lines in, and a row
  of ten small icons by milestone type. Its Continue button leaves through the package's own script, which ends with
  `EXIT_COMPLETE` to the game.
- **The flow** is the Lua graph's (`docs/specs/career-scripts-events.md` section 1.1): `raceover` (3 s), `postrace`
  (the native call that opens the result and reward screens), then `restartrace`, `enterfreeroam` or `flowreadyforoutro`.
  The strings `EnterPostRaceFlow` (`0x0061EA30`) and `ShowRaceOverSummary` (`0x006120C0`) are the native entries.
- **Not read**: the screen classes behind these (their handlers were not decompiled), the outro's cutscene call, and
  `PostRace_Pursuit.fng` (95 objects: the pursuit statistics, read by `0x00642140` case 1).
- **`InGamePhotoMaster.fng`** (91 objects): the groups the executable's race code names, `SPRINT_GROUP` (`0xE05794EB`),
  `RIVAL_GROUP` (`0x895E5289`), `TOLL_BOOTH_GROUP` (`0xC59184C1`) and `SPEEDTRAP_GROUP` (`0xFBE65EB3`), are objects of this
  package and of no other (`hud/install_tests.rs`). Each rests hidden and holds `WINNER`, a cash line and a time or speed
  line (the speed trap's: `CLOCKED IN AT:`, the speed and `BOUNTY: n`, with the camera frame `ROCKPORT POLICE VID CAM 01`).
  Its footer has Continue (accept), Race Stats (`PAD_BUTTON4`) and Restart (`PAD_BUTTON5`), with the PC keys Enter, 2 and
  1 drawn by the package. The Lua graph's `ShowWinningPostRaceScreen` hook is this screen **[inferred]** from the names.
  The rests-hidden groups are held at full alpha by the screen logic: their own fade script leaves the group's colour at
  0 (probed in a run of the package alone). The package's picture object (`photofinish_toobooth.tga`, 1024 x 512) is a
  polaroid with a transparent window; the game swaps its texture for the race's backdrop and shows the live world through
  the window from a replay camera. The reading is in [../specs/race-finish-effects.md](../specs/race-finish-effects.md)
  (provenance [race-finish-effects.md](race-finish-effects.md)).
- **`PostRace_Pursuit.fng`** (95 objects): rows of a label (`0x38B136A8 + n`) and a value (`0x85AB7369 + n`) reading
  `00:00.00 / 00:00.00`: Length, Escape Within, Cops Damaged, Cops Destroyed, Roadblocks Dodged, Cost to State
  Achieved, Unserved Infractions, Consecutive Pursuits Evaded, Unserved Infractions. The heading says `INFRACTIONS` (the
  package serves the infractions page too). The font has no `$` glyph (a string with one draws without its text).
- **`GameOver.fng`** (FrontB, 44 objects) is the career's game over (`All of your vehicles have been impounded...`), not a
  race's losing screen. **No other package** of the install is a race loss screen (the list of the 197 packages was read);
  the loss takes `PostRace_Results.fng`, as the Lua graph's stubbed loss hook leaves it.
- **The drag tachometer** (`0x0057C000`, called with the layout number): `DRAG_RPM_<n>_LINES` for the face and, by `MAX_RPM`
  band and red line, the mask angle: for a band below 7000: 39.25, 32.25, 26 and 19.25 from the red lines 6500, 6000,
  5500 and below; 7000 to 8000: 40, 34, 28.25, 22.5 and 17.25 (7500, 7000, 6500, 6000, below); 8000 to 9000: 42, 37, 32.25,
  27 and 22 (8500, 8000, 7500, 7000, below); 9000 and over: 41.5, 37, 31.5, 27 and 22.75 (9500, 9000, 8500, 8000, below).
  The race HUD's branch of the same function gives the angles `redline_rotation` has. The needle's update is a callback the
  decompiler does not resolve (the class at `0x008A261C` has a destructor and property setters only), and the constants
  `228.0` and `66.0` are in no function between `0x580000` and `0x5B0000`, so the sweep is still the race HUD's
  **[unconfirmed]**.
- **Chains and outros** (install, `nfsmw-data` test `post_race_activities_and_outros_are_read`): 29 races set
  `PostRaceActivity` (the five prologue races, and one or two races of each bin: `1_7_3_drag` goes to `4_2_1_sprint`, the
  last one of bin 20 names no race that exists); exactly one race sets `OutroNIS`, `16_nis_rog_razor` with `EndingNis03`.
  The NIS bundles are `NIS/Scene_*` (87 files: 26 arrests, `EndingNis03` and `EndingNis04`, 27 intros, replays, world
  map and FMV scenes). No code of the rewrite plays one.

### Race checkpoint volume

Read the PC world trigger manager's rigid-body box test and the corresponding CC0
reference in the world trigger source. The manager uses the car's oriented dimensions
and predicted centre before calling the collision geometry intersection routine.
A custom sprint exposed cars driving through the edge of a checkpoint while their
centres stayed outside. The implementation reuses the vehicle library's face-contact
test, with the ordered course and teleport rules in the race library. This does not
establish identical activation timing for every collision or dynamic trigger type.

### Race road endpoints and path length

Read the PC race length and leg searches, the path service, the navigator's segment filtering,
the player and vehicle distance queries and the per-racer progress update. Consulted the
corresponding CC0 world path search and AI vehicle reference. In live career sprint and circuit
runs recorded the lists of marked segments before spawning, their endpoints, alternate routes
and progress. At a split crossing on the sprint, skipping decision segments puts both searches
on the same main road. This differs from picking the closest connector by centre distance.
The grid search with barriers and fallback gate crossings remains a local implementation.

### Shortcut choices and scoring

Read the PC race length traversal, shortcut number and permission tests, racer shortcut skill,
navigator path distance, car distance adjustment and racer progress calculations. Checked the
CC0 path service and world navigator. Measured each candidate path as it was marked, plus the
race and per-leg distances on a career sprint, a two-lap circuit and a six-opponent custom sprint.
Live path traces show different branches taken by different opponents. The choice of stable seeds,
route splicing and route projection use the rewrite's own primitives. They do not reproduce the
original's global random stream or every dynamic replanning decision.

### Start height

Read the PC vehicle placement entry point and rigorous collision-height fallback, and
the reference world collision manager. The ordinary nearest-face query and the second
vertical check do not by themselves establish the entire grid setup. Verified over a live
custom circuit that the start position supplied to race length differs from the standing
cars' altitude by about 159 m. Measured the matching road graph and collision surface in
the install. Also found a prologue demo gate below its road. Seeding the existing vehicle
ray with the road height in these exceptional cases is a local recovery rule.

### Drag collision and result, 2026-12-16

See [race mode, section 8](../specs/race-mode.md) and [the standings](race-results-screens.md).
Read PC 1.3 machine code and data (proprietary, facts only), with dbalatoni13/nfsmw's
`SimTypes.h`, vehicle interfaces and PC symbol map (CC0, reference only). The original-style and
modded PC files agree over the inspected drag routines, constants and method slots.

- The drag flag selects the damage behaviour at `0x0067F0D0`. The collision listener at
  `0x006A87C0` runs ordinary damage then `0x0069C950`. The latter skips ground, checks
  destruction and animation, and selects the car's own velocity and immobility by participant.
  The magnitude helper at `0x00410180` and body speed at `0x006711B0` both use three axes.
  The two strict speed tests read `0x008A9A74` and `0x008AB58C`.
- Destruction at `0x0069C540` emits one vehicle event. The player sound handler is
  `0x004B3BD0` ([audio](scenery-effect-audio.md)). The standings writer at `0x005953F0`
  uses label `0xB7B75185` for a totalled car.
- Three recorded PC runs of the same drag event with mods provided a separate check. In both
  losses the player's sampled speed fell by over 18 m/s across a taxi impact, with one spatial
  sound event and a `Totaled` result. In the win the largest sampled drop from above the speed
  gate was under 16 m/s, with no such event. Sampling brackets the impacts, without resolving
  individual physics callbacks. Both surviving-rival result timers agreed with the projection
  in the spec within 0.00001 s at the original's result update.

## Human steering in drag races

PC v1.3 human vehicle update at 0042F140 selects the drag look-ahead table at 008EB498 with
endpoints 8 and 40 over 0 to 100 m/s. It advances the road navigator. The separate 00407FF0
gate checks drag style, speed, time-slowing ability and wrong-way state. Input dispatch at
0069CFE0 and 00408060 requests one of two directions. The navigator at 00786330 walks an oriented
road profile, checks the two lane masks and hands a signed offset to the lane change operation.
The existing drag steering controller supplies the steering output. The host samples its own
race route in place of carrying another live PC road navigator. Branch selection and response
timing still require comparison.

The captured 1.7.3 player held an offset close to +8 m for the first 350 m on a six-lane
section. The road then narrowed to four lanes and changed heading. The old straight aim
passed across the inside of that bend. Comparisons use the modified PC session and the road
network supplied by each installation.

## Drag transmission and shift result

The drag input table binds automatic shifting to PC 0068D090. It grants AI control first, then rejects automatic
shifting for manual profiles and for drag style. In the successful modified-PC run the first four upshifts
followed right-stick-up strokes at 0.97, 2.17, 3.76 and 6.06 seconds. Check the non-drag transmission again
after teardown. No saved binding or transmission value changes.

PC 006A0D90 and 00693010 use displayed rpm, first-gear wheel contact and signed slip below 4 m/s, and a
perfect window ending just before redline. 00692F10 uses the next gear ratio. The accepted shift at 006A0BF0
sets a three-second timer and 75 percent of the window score. 006B3C80 and 006B00F0 suppress the bonus
and pause its timer during a shift. The torque and heat paths at 00692F80 and 006930F0 and staging limiter
at 006B3D20 corroborate the vehicle input spec. These were checked against the existing independent
EngineRacer behavioral reference, with no transfer of the original implementation. The host mirrors the
powertrain and HUD decision on the lead drive. It uses its own result and sound dispatch for engine failure.

## Single-player drag instruments

PC 1.3 DragTachometer Update (0057D130) and CalcAngleForRPMDrag (005699F0) use the
face chosen by 00569730. The PC constants give a sweep of 87.5 degrees starting at -43.
The five setters 005A1230 through 005A1280 supply display RPM, the limiter and scale,
gear, launch zone and shifting state. TurboMeter Update (0057BB40) has a specific branch
for race type 2. NitrousGauge Update (00568330) compares the package name before choosing
the mask range. EngineTempGauge (0059E620 and 005685E0) binds ENGINE_METER and its icon
and switches scripts at 0.1 and 0.5. ShiftUpdater (00569780) controls the warning lights.

Installed data inspection found the single-player gauge bodies, needles and masks in
GLOBAL/HUDTEXDRAG.BIN. All four numbered drag faces are in GLOBAL/DYNTEX.BIN. They were
absent from the assets loaded for presentation even when the object tree said they were
visible. A PC drag capture shows the large tachometer on the left and boost on the right.

The PC drag shift updater (0x569780), shift potential (0x6a0d90), gear change (0x6a0bf0)
and potential bonus (0x693010) distinguish the approach band from a successful shift and
from an over-rev. The two text objects and the coloured pulse scripts were checked against
the installed single-player package. The bonus and first-gear traction check already belong
to the transmission. The readout must sample that decision before changing gear.

For a speed-trap pass the PC notification at 0x60a7b0 sends the speed unit and rounded
speed with the flasher icon, text script 0x8ab83edb and icon script 0x609f6b15.
A PC race recording shows the icon centred above the speed after the crossing.

The PC speed-trap race clock showed 18.04 and 1:08.54. The short form was also seen
during a drag start. This is display precision only.

A matched single-player camera pass had 347 KM/H in the PC notice and on the
leaderboard. In a remake pass of 257 KM/H the stored value of 71 m/s appeared
as 71 KM/H next to the correct notice. The board and notification now use the
same dimension. The fallback score card for a solo run is a remake addition.

### Drag steering ownership

PC InputPlayerDrag handles the two directional actions (0x69cfe0) separately
from ordinary pedal sampling (0x6a8e70). AIVehicleHuman checks its drag steering
state (0x407ff0) and passes the direction to the navigator (0x408060).
IsPlayerSteering (0x435240) returns false while this assist is active.
SuspensionRacer::DoSteering (0x69e9e0) tests that decision before entering
DoHumanSteering (0x69e820). The other path applies direct wheel demand and
still computes the Ackermann pair. The normal controller has already divided
by the maximum steering angle. See the input replay and lane tests. This is
independent of temporary cinematic AI control.

## Drag loss presentation

Two PC races on the same drag course ended in rear impacts. The player clock stopped at impact while
the master clock continued. The tracking view had no HUD. The normal driving HUD returned with the
localized destruction line before the standings. The package load followed the destruction cue after
3.254 and 3.249 real seconds on the same clock. A 3.25 s wait is an observed approximation. The
independent reference for RaceOverMessage::Update and its show handler distinguishes the destroyed
car message (0x4BA0D22F) from engine failure (0x7449D26D) and waits for the driving camera for the former.
The existing standings and retry routes still own the next input.

The independent Chassis state reconstruction overrides the chassis pedals on a blown engine or destroyed
vehicle. It supplies no gas and both brakes. The existing disabled-car controls supply those inputs. The
two recorded wrecks slowed from about 206 and 214 km/h just after contact to 70 and 64 km/h near the end
of the hold. The sampled engine demand can stay high while the chassis is braking. The implementation uses
the existing disabled state, so the engine sound during the coast remains to compare.

## Knockout of the player and speed-trap overtime

- `0x00611850` (lap finished) knocks out every racer record whose byte +0x1C is clear and whose laps are below the lap.
  That byte is set by `0x00600210` when a racer is knocked out; it is not a human flag, as an earlier reading had it.
  The common finish-line script calls it for the last lap too, before it reports the finish.
- The scripts of `speedtraprace` in the installed gameplay data: entering `prerace` clears `SuddenDeathMode`, the
  placement message sets it, and the race's second tick awards minus `OvertimePenaltyPerSec` to each racer still in
  the race. The common finish-line script sends the placement message for each racer that finishes.
- `0x005DC6D0` adds an award to the score at +0x120 of the racer record and stops at zero. The ranking (`0x005FDE80`)
  and the post-race pages (`0x00596E80`, `0x00597020`) read that field. The trap script awards the improvement in km/h.
- Not run in the original: read from the machine code and the installed scripts.
