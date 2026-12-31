# Custom Race

The Quick Race menu's second icon ("Custom Race", `MODE_ICON_QUICK_RACE`) opens a chain of screens: the **mode select**, the
**track list**, the **options**, the **car select** (with the **Showcase**), and the transmission question; then the race starts.

- **Code:** `crates/nfsmw/src/frontend/custom_race/` (`mode.rs`, `region.rs`, `tracks.rs`, `settings.rs`, `options.rs`, `state.rs`,
  `car_list.rs`, `track_select.rs`, `track_options.rs`, `car_select.rs`, `showcase.rs`), `flow_custom.rs` (the start).
- **Where the exe and the decomp were read:** [provenance/custom-race.md](../provenance/custom-race.md).
- **Evidence tags:** **[exe]** read in `speed.exe`. **[decomp]** read in the CC0 decompilation
  [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw) (`uiQRModeSelect`, `uiQRTrackSelect`, `uiQRTrackOptions`,
  `uiQRCarSelect`, `uiShowcase`, `UnlockSystem`, `FEDatabase`, `VehicleDB`), read for understanding, no code copied.
  **[verified]** seen in the install or in the reference screenshots. **[ours]** this rewrite's choice.

## 1. The flow and the mode select

Larger grids and configurable race police are intentional remake extensions.
Parity work must preserve them; see
[race-reference-followup](race-reference-followup.md#intentional-custom-options).

Quick Race menu, Custom Race: `MainMenu_Sub.fng` with `Sub::CustomRace` (an icon row, title `custom race mode select`
`0x1F203817`). Six icons, in the order of the screenshots **[verified]**: Circuit, Sprint, Drag, Tollbooth, Lap Knockout,
Speedtrap. The decomp's `UIQRModeSelect::Setup` lists circuit, sprint (`P2P`), drag, knockout and speedtrap and gives the
tollbooth to a build variant only **[decomp]**; the install's PC build lists it **[verified]**.

| Mode | Icon | Name label | Track list title | Options title | Tutorial |
|---|---|---|---|---|---|
| Circuit | `0xE9638D3E` | `0x034FA2C1` | `0x3DE80A85` | `0xA6ED015D` | none |
| Sprint | `0x2521E5EB` | `0xB94FD70E` | `0xC2D85652` | `0xB80BFC8A` | none |
| Drag | `0xAAAB31E9` | `0x6F547E4C` | `0x136C5C90` | `0xEC86E188` | `drag_tutorial` |
| Tollbooth | `0x1A091045` | `0xA15E4505` | `0xE3AFADC9` | `0x141EDFE1` | `tollbooth_tutorial` |
| Lap Knockout | `0x3A015595` | `0x4930F5FC` | `0xD6D65640` | `0x0CC959B8` | none |
| Speedtrap | `0x66C9A7B6` | `0xEE1EDC76` | `0x3070453A` | `0xF2745852` | `speedtrap_tutorial` |

Accept on an icon picks the mode (`FEDatabase->RaceMode`) and opens the track list; Back returns to the Quick Race menu. The
tutorial button (key `2`, `PAD_BUTTON4`, footer `2 View Tutorial`) plays the movie of the selected mode full screen over the
menus and comes back to the mode select with the selection kept, as the challenge series does **[ours]**: the three movies
(`MOVIES/drag_tutorial`, `tollbooth_tutorial`, `speedtrap_tutorial`) are in the install **[verified]**. Which modes offer a
tutorial is the request's; the exe's own table was not traced.

## 2. What the screens remember

`custom_race/state.rs`: the mode, the region filter, the picked track and the options **of each mode**, and the picked car, as
the original keeps them in `cFrontendDatabase` (`RaceMode`, `TheQuickRaceSettings[i]`). They live for the session; nothing is
saved to the config file (the old `quick_race` config key and its four rows are gone with the old Quick Race screens).

**[exe]** On first entry per race type, use the [profile's selected car](../formats/career-save.md)
at file offset `0xF466` plus four times the original race type. A zeroed host profile has no choice yet.
Match an owned car or custom car by its actual stable handle, including duplicate vehicles. Keep separate
choices per mode during the session and forget them on alias changes. This reader leaves the profile bytes intact.

## 3. The track list (`Track_Select.fng`)

- **Title** the mode's `<mode> track select`; the kind line is the mode's name and icon; the counter is `n/total` (the package's
  own static "9/9" counter is hidden: the screenshot shows both overlapping, which is the original's bug, not copied) **[ours]**.
- **The list:** the races of the mode whose Blacklist bin is 1 to 15, in the region filter, **from bin 15 down to bin 1**, and within
  a bin in the board's event order **[decomp]** (`BuildPresetTrackList` walks bin `0x15` and then 15 to 1; `IsEventAvailable` refuses
  the collector's and the unlisted events, and the prologue, the challenge series and the online bins are not walked). The
  challenge series' tollbooth trials (bin 19) are not custom races.
- **Region** (`RegionFilterBits`): 0 College `0xA6850651`, 1 Coastal `0xA5C20E7D`, 2 City `0x8663FAEF`, 3 All Regions `0x632DD19B`
  **[decomp]**, the default being All **[verified]**. The shoulder buttons step with wrap-around (keys `Page Up` and `Page Down`, or
  a click on the arrows beside the label). A player with NFS: Carbon has Palmont between City and All Regions
  ([races in Palmont](carbon-races.md)) **[ours]**.
- **Left and right** step through the tracks with wrap-around; the track name is the label `TRACKNAME_<id>` or the event id.
- **Length** `%.1f` of the stored `RaceLength` in KMs or Miles (the Speed units setting) **[decomp]**, as the Quick Play brief does.
- **Record** **[exe]** (`FUN_007AADE0`): the sprint, drag and tollbooth show `Best Time:` with the best finish time (`m:ss.cc`); the
  circuit and the knockout swap the label for `Best Lap:` (`0xC5B5A177`) and show the best lap; the speedtrap swaps it for
  `Best Speed:` (`0x0512E823`) and shows the best speed through a speed trap in the Speed units setting. `0.00` and `0 MPH`
  for an event never raced, as the screenshots show **[verified]**. The records are `records.toml` next to the config file
  (`custom_race/records.rs`): the world notes the finish time and the lap times when a race ends (any race, as the original's race
  scores are) and each speed-trap pass; only a better one is kept.
- **Map:** `TRACK_MAP_<event id>` of `TrackMaps.bin`, eased to the route's box as the challenge series does
  ([challenge-series.md](challenge-series.md) section 3).
- **Locked tracks.** The exe keeps a score flag per race (bit 4 is "open in the quick race", `FUN_005DCA70` and the checker
  `FUN_005765A0`, `FUN_00576790`) and sets it for a fresh profile from the race's own flags: `InitiallyUnlocked` or either of
  the flags `0xB39ED8C3` and `0xEA855EAF` (`FUN_00600B20`) **[exe]**. In this install that opens 28 races of bins 1 to 15 from the
  start (drag, circuit, sprint, knockout, speedtrap and tollbooth ones), and `NeverInQuickRace` (`0xA4E6FCFD`, `FUN_005FC110`)
  keeps a race out of the lists (none here). The other races are opened by the bin scripts: the career action `UnlockRace`
  (`0x00612140`, registered by name; [career-blacklist.md](career-blacklist.md) sections 2.3, 2.6 and 4.1) sets flag 4 unless the
  race is `NeverInQuickRace`, and the scripts call it for the races open from the start, for the boss races of a bin when its
  rival is unlocked (`rival_unlocked`) and for the free races when the rival is beaten (`done`) **[exe]**. So a free track of bin
  `b` is open once rival `b` is beaten, i.e. the career's stage is below `b`, and a boss track already when the rival is
  unlocked (`tracks::Standing`). The lock sentence `Unlock this track by beating <alias>, Blacklist member <b>` (label
  `0xBD563BE5`, `BLACKLIST_RIVAL_<bb>_AKA`) names the bin **[exe, verified]**.
  A locked track hides the Accept hint and refuses Accept. The environment variable `NFSMW_UNLOCK_ALL` opens everything for
  testing, as the original's `UnlockAllThings` cheat does (`DAT_00926124` in the checker **[exe]**).
- **Accept** on an open track stores it for the mode and plays the package's leave script (`EVENT_HANDLER` forward); on
  `EXIT_COMPLETE` the options open. **Back** clears the pick and returns to the mode select.

**In the Custom look [ours]** (`track_select/page.rs`, `MenuStyle::Tracks`) the tracks are a list with the regions over it.
Up and Down step through the tracks, Left and Right through the regions, and the pointer picks either. The map of the
selected track stands on a tall sheet beside the list with the view moving as above, its name, length and record over the
foot of the map. A locked track has a padlock on its row and over its dimmed map, and says what opens it. A region without a
race of the kind says so. Accept opens the options at once, since there is no package to fade out.

## 4. The options (`Track_Options.fng`)

The rows run on the settings list widget; their values are `custom_race/settings.rs`. Rows per mode, in the exe's order **[exe]**
(`FUN_007AC8B0` circuit, `0x007ACAD0` sprint, `0x007ACCB0` drag, `0x007ACE50` knockout, `0x007AD0F0` speedtrap, `0x007AD310`
tollbooth; widget classes by their vtables):

| Mode | Rows |
|---|---|
| Circuit | Laps, Traffic Level, Opponents, Difficulty, Catch Up, Heat Level, Time of Day, Weather |
| Sprint, Speedtrap | Traffic Level, Opponents, Difficulty, Catch Up, Heat Level, Time of Day, Weather |
| Drag | Opponents, Difficulty, Catch Up, Heat Level, Time of Day, Weather |
| Lap Knockout | Opponents, Laps (greyed out, equal to the opponents), Traffic Level, Difficulty, Catch Up, Heat Level, Time of Day, Weather |
| Tollbooth | Traffic Level, Heat Level, Time of Day, Weather |

A Track Direction row comes first when the race can be reversed **[exe]**; no race of this install can (`racestartReverse` is 0
in all of them, `gameplay-races.md`), so it never shows. **Heat Level** is not in the exe's setup: it is in the install's
screenshot of the circuit options **[verified]** and is added at the end of every mode **[ours]**. **Time of Day** and **Weather** follow it **[ours]**. The stock rules leave the
three out.

| Row | Values | Default | Source |
|---|---|---|---|
| Laps | 1 to 8, wrapping | 1 | **[decomp]** max 8; default 1 **[verified]** |
| Opponents | 0 to 15, wrapping | 3 | **[verified]** user OG observation permits zero; **[ours]** extended maximum 15; default 3 **[verified]** (the screenshot) |
| Difficulty | Easy, Medium, Hard (`0x61973E01`, `0x3747F6D0`, `0x6198E2EE`) | Medium | **[decomp]** |
| Traffic Level | None, Minimum, Moderate, Maximum (`0x8CDC3937`, `0x73C615A3`, `0xA2CCA838`, `0x61D1C5A5`) | Minimum | **[decomp]** |
| Catch Up | On / Off | On | **[decomp]** |
| Heat Level | None, Minimum, Moderate, Maximum | Minimum | **[verified]** default |
| Time of Day | Default, Dawn, Day, Noon, Sunset, Night | Default | **[ours]** |
| Weather | Default and every kind that stays ([weather-modes.md](../weather-modes.md)): Clear, Cloudy, Overcast, Light Rain, Heavy Rain, Storm, Fog, After the Rain, Windy | Default | **[ours]** |

The titles are the labels `Laps 0x48494E83`, `Traffic Level 0xEB9DFC09`, `Opponents 0x3384A679`, `Difficulty 0x4D156786`,
`Catch Up 0x8B8E913A`, `Heat Level 0x251A34F8`. **Defaults** (key `1`, `PAD_BUTTON5`) asks `Are you sure you want to reset to
defaults?` (`0x8AEF5AE8`, Yes/No) and puts the current mode's rows back. The knockout runs as many laps as it has opponents.

**What the race gets** (`RaceOptions`): the circuit's and the knockout's laps; the opponents, the difficulty (33, 66 or 100) and
the catch-up switch for the modes that have the row; the traffic as `FillCustomRace` writes it, 0, 10, 30 or 50 **[exe]** (`ai-traffic-spawning.md`).
**Heat Level** (`race/heat.rs`) **[ours]**: the original's quick race has no police at all. Here the row says how strong the
police are that may join, and they follow the rules of a career race with police ([ai-pursuit-context.md](ai-pursuit-context.md)),
through the same code. None gives no cops and calls off any chase still on (a pursuit race keeps its own police). With Minimum,
Moderate and Maximum every racer has at least heat 1, 3 or 5, which picks the cars and their number from the race's heat table,
also on a track whose own data has no police. What follows from the career's rules:

- Nobody waits at the grid. The race starts from a menu, so the cops are locked out for 60 seconds, the countdown included, on a
  restart too. In the last seconds the dispatcher reports the race, which lets them in.
- Two patrols then drive the roads. They appear out of sight, as any patrol, and must see a racer before they chase: at 65 mph or
  more, after a hit, or during the report's time (at heat 4 and above being seen is enough).
- An opponent can be the one they chase and bust ([rival-pursuits.md](rival-pursuits.md)); a busted opponent is out of the race.
- Inside the race the chase's statistics stand still: no backup wave, roadblock, spike strip or helicopter.
- The end of the race does not end a chase. A bust gives the race up: after the arrest the menu offers Restart and Quit to
  Quick Race Menu, nothing is paid and there is no result.

**Time of Day and Weather** (`race/sky.rs`) **[ours]** hold for the one race and its restarts. Default asks for nothing: the race
has the time and the weather of the world, as before the rows existed.

- The race starts at the hour the World panel has for that name (6, 9, 12, 18 or 22) and the clock runs on from there. A restart
  starts at that hour again.
- The weather is there from the start and stays to the end, also for a player whose own weather is Continuous.
- What the panels hold by hand (clouds, rain, wet road) makes room for a chosen weather.
- Night needs the full day and night with its lamps. A race that asks for it has them, whatever the settings say.
- The settings are not written. When the race ends, the world has its own clock, weather and held values again.
- Like the other rows, each mode remembers its choice until the game is closed. The split-screen page has neither row.

The console `race start <race> heat=0..3 time=night weather=storm` sets them too. The split-screen race and the stock rules have no Heat Level and no
cops ([split-screen.md](split-screen.md)). A race of Palmont started from this screen follows the same rules.

**A race of sixteen [ours].** A race holds at most `MAX_RACERS` (16) racers, the player included, so 15 opponents at most. The
ordinary custom grid varies the player's physical slot while keeping racer ID zero as the human. Scripted career starts and
authored forced positions keep their placement. See [race-play-path-parity.md](race-play-path-parity.md) for evidence limits.
A single player with up to six opponents uses the [road grid](ai-racers-route.md#3-the-grid) for the slots
the intro does not cover. The extended grid and fallback keep two columns 3.5 m apart and a row 7.5 m behind
the last, so 16 racers take eight rows
and reach 52.5 m behind the start line; every slot is behind the line and no two overlap (a unit test). A racer whose slot has no
road under it is left off the grid and logged (`race: X could not be put on the grid`). The names come from the install's
`RACERNAME` pool (150 names), so 15 names never repeat. Generic opponents use [player-matched cars](career-racer-matching.md) where available, and characters repeat when the race has more opponents than the race lists. The HUD board keeps four rows: the three
best and the player's own when the player is placed lower (`hud/leaders.rs`). The results standings keep ten rows: the best nine and the
player's when the player is placed lower (`frontend/post_race/pages.rs`). The traffic budget does not count the racers (`ai/policy.rs`),
so the traffic of a race is the traffic setting's, whatever the number of racers.

Back returns to the track list, Accept opens the car select.

## 5. The car select (`Car_Select.fng` in its quick race mode)

The package is the career car lot's (`career_screens/`), opened with `Args::custom`; the logic is `car_select.rs`. At open the
package gets the message `0xDE511657` (the quick race look: the list header, the counter and the up/down arrows).

- **Lists** (`FE_CAR_FILTER_LIST_*`): Stock, Career, My Cars, Bonus, Preset (and a Debug list, not offered) **[decomp]**. **Stock**
  is every car of the catalogue with a folder and readable physics; **Career** the cars the loaded profile owns (empty with none
  loaded); **My Cars** the quick race garage: the profile's car records with the quick race flag `0x4` ([career-car-lot.md](career-car-lot.md)
  section 7) and the slots this build's own editor saved; **Bonus** the rivals'
  cars `BL2` to `BL15` and `BONUS_C6R`, `BONUS_SL65`, `BONUS_GT2`, `CASTROLGT`; **Preset** the career-start M3 GTR
  (`M3GTRCAREERSTART`). Up and down change the list with wrap-around, in that order; the original's own scroll skips Preset
  **[decomp]**, ours includes it **[ours]**. An empty list hides the car and cancels its pending preview **[exe]**. It shows the package's "No cars in list." panel (messages `0xD9420CD5` and
  `0x7C4583DC`, sentence `0x58BBED2A`; My Cars says to add cars from My Cars in the main menu, `0x0DA87B01`) **[decomp]**.
- **First car [exe]:** a fresh selection or the special default ride opens Stock. A screenshot of the Preset
  list at `1/1` establishes that list's contents only. Stock uses the [stable order and unlock sort](career-car-lot.md#12-the-order-of-the-lots-list).
  Select the remembered entry when present, otherwise the head of the list.
  **[observed]** With no alias the stock PC selector opens on the Lexus IS 300 at 1/32. **[ours]** A remembered selection
  whose vehicle disappeared falls back to the career-start preset. See [ride selection](../provenance/menu-ride-selection.md).
- **Car name [exe, observed]:** the logos replace the name strings. Hide and blank every copy of the
  car name and its shadow in the selector, including the duplicate that holds the debug caption.
  Apply the same rule to the other car selectors. See [header evidence](../provenance/menu-ride-selection.md#car-name-objects).
- **List header:** the label and picture of the list (Stock `0xD9D6B954`/`0x3A541F7F`, Bonus `0xD8A058F7`/`0xBE5AD8A2`, Preset
  `0x0D8500C3`/`0x03704F3D`) **[decomp]**; the counter, the manufacturer logo (`0x3E01AD1D`) and the model-name picture
  (`0xB05DD708`) as the Quick Play brief ([quick-play.md](quick-play.md) section 4); the three bars as the car lot's.
- **Unlocks:** a stock car is open when its rank is at least the stage, or it is one of the starters (RX-8, Impreza WRX, Mustang GT,
  SL 500, 997 S, IS 300, GTI, Gallardo, Cobalt SS, Punto) **[decomp]** (`QuickRaceUnlocker::IsCarUnlocked`). A rival's car `BLn` is
  open when the stage is below `n`; the C6R when the career is won; the SL65 when event 68 of the challenge series (`19.8.68`) is
  won and the GT2 when every event of the series is won (the two hidden ones, `19.8.31` and `19.9.70`, are not needed **[ours]**), from
  the wins `challenge_series.toml` keeps or the profile's own flags (`HasBeatenSpecialChallengeEvent`, `HasBeatenChallengeSeries`)
  **[decomp]** (the sentences say "completing event number 68" and "every event"). The C6R follows `HasBeatenCareer` (the
  career-complete flag, not the game-over one) and the Castrol GT `HasBeenAwardedCastrolGT` (profile flag bit 18); this build
  never awards it itself, so it opens only for a profile that has it. The collector's cars stay locked **[decomp, ours]**.
  A locked car shows `Unlock this car by beating <alias>, Blacklist member <n>.` or the bonus sentences of the Quick Play brief; Accept
  and Showcase refuse it.
- **Keys:** left and right the cars, up and down the lists, Accept, Back (to the options), `3` Showcase (`PAD_BUTTON0`).
- **[exe]** LAN omits Showcase. A lobby pick requires Accept. See [the selection handler](../provenance/career-flow.md#owned-car-buttons).
- **Accept** plays the package's leave (message `0x2E76EDFB`); on `EXIT_COMPLETE` the race starts after the transmission question.
  Back sends `0x93E8A57C` and returns to the options.
- **A saved car is itself everywhere** (`saved_cars.rs`) **[exe]**: a Career or My Cars car is shown, rated and raced with its own
  parts, paint, upgrades and tuning, not as the catalogue's car. The original builds the shown car and its bars from the car's own
  record and hands that record to the race. Two owned cars of one model are two entries, remembered by their slot. A career car's
  setup is read from the loaded career, with this build's extension of it, and is never written into My Cars.
- **A Bonus or Preset car** has the upgrades of its own `presetride` record in its bars and in the race **[exe + installed data]**.
- **The backdrop** and the Showcase show the picked car (`ScreenLogic::look`), with its preset or its saved setup.

## 6. The Showcase (`Showcase.fng`)

`3` on an open car plays the package's transition (`0x89D0649C`) and opens the Showcase over the same car. The package shows the
manufacturer logo and the model picture (the rival block of the career's Showcase stays hidden). The backdrop camera turns round
the car with the arrow keys, tilts, and zooms with `9` and `0` (`Look::Showcase`, `scene.rs`); footer: `Back`, `9 0 Zoom`,
arrows `View Car` **[verified]** (screenshot 5). The triggers zoom on a pad. Back returns to the car select with
the same car **[verified, PC]**. The PC package does not forward Accept to the handler. The camera, its rates and limits
are those of the garage's Showcase ([menu-backdrop-looks.md](menu-backdrop-looks.md) section 4.4).

**[host]** Up raises the inspection camera and Down lowers it, whether the source is the keyboard,
D-pad, left stick or right stick. The same pitch convention applies to orbiting a garage preview.
The user's vertical camera inversion still reverses the analog look input. See
[PC observations](../provenance/custom-race.md#showcase-vertical-direction).

## 7. Transmission and start

After the car: `Select your transmission.` (`0x6F5401D1`) with Manual (`0x317D3005`) and Auto (`0x8CD532A0`), the current setting
focused, the choice stored as the transmission setting, as the challenge series does **[exe]**. Every race but the drag
race asks **[decomp]**: `UIQRCarSelect` starts a drag at once with the stored setting, and skips the question for any race when
the player option `TransmissionPromptOn` (default on) is off; the exe's own car select could not be read to confirm it
(provenance, dead ends), but the manual shifting spec records the same rule. The race starts through the
loading screen (`Command::StartCustomRace`): the car (folder and preset, `CAR:PRESET` to the world's loader, or folder and
saved slot, put on the car once the world stands), the options above,
no career, and the pause menu's Quit goes to the Quick Race menu.

## 8. Open

- Heat Level's meaning in the reference screenshot: it shows the row, the exe's setup and its quick race have none.
- Nothing in this build awards the Castrol GT (`SetAwardedCastrolGT`, the original's easter egg); a profile that has the flag opens it.
- Split Screen is the same screens with a flag in the session state (`custom_race/split.rs`): [split-screen.md](split-screen.md) section 2.

## 9. Split screen

The Quick Race menu's Split Screen icon sets `state.split.on` and opens this mode select **[ours]**. In that flow (Custom Race and
Quick Play clear the flag again, as the original sets one player for them **[decomp]**):

- The mode select lists Circuit, Sprint, Drag and Speedtrap, titled `0x43C825ED` (`split screen mode select`) **[decomp]**.
- The track list is the same. For a Drag, Sprint or Speedtrap track, Accept skips the options and goes to Press Start **[decomp]**.
- The options page shows only the circuit's Laps (`settings::split_rows`); Direction never shows in this install (as above). No
  Traffic, Opponents, Difficulty, Catch Up or Heat Level rows. The race is made with one opponent, no cops and no catch-up
  (`Settings::split_options`); traffic and difficulty stay the race's own.
- Press Start (`PressStart.fng`) for player 1, then the car select for player 1, Press Start for player 2 and the car select for
  player 2 (the car select header names the player, `0x7B070984`, `0x7B070985`). Each player has their own car pick and gearbox
  answer (a drag race asks nobody and uses the transmission setting). Player 2's Accept starts the race (`Command::StartSplitRace`).
  The custom race's own picked car is untouched.


### Reverse events and recorded unlocks

Use the event's actual identifier for lookups, including a reverse suffix. The owner
of a free race is the bin listing its collection key in WorldRaces. BossRaces does
the same for a duel. The first number of the name is only a fallback for loose
collections without a bin. Use the owner for sorting and lock text. In a loaded
profile honour the quick-race flag 0x04 for that precise event. A career-only 0x08
does not by itself open a custom event. Preserve initial unlocks and progress-based
availability for saves without a complete score table, including the last completed bin.

## 10. Time Trial [ours]

Turn on **Time Trial** in Custom Race options for a single-player Sprint or Circuit. The only other
choices are the number of laps (Circuit) and **Ghost**. There are no opponents, traffic or police.
The clock stays at noon with sunny weather and a fixed cloud amount of 0.15. Turning the option
off restores the previous race options.
Career, Quick Play, split screen and the stock rules do not start a trial.

- Car Select shows the track best across cars and the best with this model. A Circuit time covers
  the whole race, including its start. Each lap count is separate. The track list still shows the
  original records, including times set before recordings were available.
- **Personal Best** (default) follows the fastest completed run in any car. **Best With This Car**
  follows only the selected model. **Last Run** follows the latest finish in any car. **Off** hides
  the ghost and keeps personal best splits. A missing target gives no ghost or splits. Quitting or
  restarting leaves all records alone.
- The Custom HUD shows the reference time in place of the position, or only progress and time on a
  first run. The Original HUD hides the position and its backing. Both use their regular center
  messages for splits and the finish. Color blind palettes add the words ahead or behind.
- Splits compare elapsed times at quarters of a Sprint and every half lap of a Circuit, excluding
  the finish. Negative green means ahead, positive red means behind. A new track best takes priority
  at the finish. Otherwise a first or faster run with this model earns a car best. The improvement
  always compares with the previous record of that kind, regardless of the ghost setting.
- These are local records, shared like the other track records. Upgrades, transmission, assists
  and installed mods can affect times and share the same model record. Changing cars, tuning or
  performance during a run, or using unlimited nitrous or Speedbreaker, prevents saving it.

### Recordings

Each track and lap count in `time-trial-v1` has one best file per car model and one shared
`track.last`. Until the first shared finish, Last Run reads the newest per-model last file. Each file
starts with the eight bytes `TIMETR01`, then two little-endian 32-bit words giving the JSON header
length and CRC-32. The header includes the full key, finish, splits, garage setup, preset and a
separate CRC-32 of the remaining bytes. A damaged pose stream leaves the times readable. A file with
an unreadable header is left in place. The writer flushes a sibling file before replacing the slot.

Each 58-byte little-endian sample stores race seconds and XYZ as four floats, two signed 16-bit
unit quaternions (body and tilt), four wheel triples (steer, spin, travel), signed byte steering
and a lamp, nitrous and cut mask. Sampling follows physics ticks. Playback uses the interpolated
race clock, cuts at resets and never advances during a pause. The native renderer blends the
visible skin after temporal effects, using the scene depth only for occlusion. No actor, lights,
shadows, reflections, audio or effects are registered for the recording.
