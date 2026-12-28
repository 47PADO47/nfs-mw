# Custom HUD: the Custom menus

Custom covers the menus as well as the HUD (the owner's decision, [ADR 0013](../../decisions/0013-custom-hud.md)
decision 1). The menus are written from scratch with the Custom tokens and faces, inspired by Remastered's
vertical lists but sharing no code with them. Built in PR 11a and PR 11b (`crates/nfsmw/src/ui/theme/custom/menu/`).
Index: [README.md](README.md).

## 1. How the frontend feeds them

Today `frontend/logic.rs::Cx::vertical_look()` decides whether the frontend publishes its entries to the
`MenuListCell` (`ui/theme/menu_list.rs`) for a list look: it is true only when `ui_style` is Remastered and no mod theme
took over. It has 26 call sites. PR 11a generalises it to the **list looks**, Remastered **or** Custom, so the frontend
publishes the same `MenuListCell` entries for Custom. The FEng screens keep running underneath, as they do for
Remastered; only the drawing changes. The rename keeps one predicate, not two copies of the call sites.

## 2. Look

- **Layout:** a list down the left of the content box ([layout.md](layout.md)) under the page's title; what a page says
  about the selected row; the keys (from the live bindings, `ui/prompts.rs`) at the bottom right, each of which can be
  clicked. Ten rows show at once.
- **Title:** the stencil, over one brush stroke in the accent that is drawn as the page opens.
- **Tabs:** a page that is divided into views (families of spoilers, finishes of paint, regions of a race list, the racers
  of a results page, the lists of a car select, the tabs of the messages, the map's filter) shows them as one row under its
  title, with room above and below (`menu/tabs.rs`). The open one is a chip of the accent that glides from tab to tab. The
  keys that go through them stand at both ends as the player has them bound, for the device in use, and the pressed one
  jumps with the chip; a key with nothing further is dim. Tabs that do not all fit show the open one with its neighbours;
  they have no count, as the one count on a page is that of a list that scrolls: over the right end of the rows, or past
  the last key when the tabs reach that far. A click opens a tab, or presses the key. The tabs travel with the page's
  hints (`ui/theme/tabs.rs`, `HintPlace`), and the foot does not say the same keys again. The keys are the shoulder
  buttons the original goes through its views with; the map keeps left and right.
- **Foot:** the keys stand in one order on every page and on the map: what the selected row does, the page's other keys,
  and the way out at the end of the line (`frontend/screens/legend.rs`). Over two or more answers the accept key says
  Select, since "Accept" beside a selected Decline or No would say the opposite of what it does. The other looks keep the
  order of the original's packages.
- **Rows:** a menu of places to go is set large in the display face, a page of settings in the label face on dark
  slats with the values in a column. The selected row is the one solid slab of the accent on the page; the slab glides
  from row to row, leaves an afterglow, and a light crosses it once as it lands. A row's words are dark only while
  the slab is under them (`Parts::on_slab`), never ahead of it. A disabled row is dimmed.
- **Words come in when they change.** A name, a line or a price fades in when it says something else, not when the
  selection moves: the car's name stands still while the player goes through what can be done to it (`menu/pace.rs`).
- **About the selection:** beside a page of settings a card says what the selected setting does
  (`frontend/options_about.rs`, `options-about.ftl`). In a narrow window it is a line at the bottom left.
- **Pictures:** an entry that has a picture (the icon menus' own textures) shows it before its label in every HUD theme;
  a list in which some entry has one keeps one label column, and an entry without a picture draws a ringed
  dot (`menu/picture.rs`). A list has pictures only when its screen gives them: the pages behind a rival have the game's
  own (`RACE_EVENTS`, `MILESTONE_MAIN`, `MAIN_ICON_BOUNTY`, `MAIN_ICON_RIVALBIO`, and `RIVAL_RACE` for the challenge), and
  the rap sheet, which the game has none for, the look's own icons. Lists of values, of parts and of names have none.
- **The look's own icons** (`notify/icon/`) are solid shapes painted as one picture each, so no line shows where two of
  their parts meet. A padlock, a tick or a cart at the end of a dimmed row keeps at least 0.72 of its colour.
- **Values:** a cycling value stands between small chevrons, a slider is a bar with its number.
- **Backdrop:** the menu's scene ([menu-backdrop.md](../menu-backdrop.md)) with a shade behind the list that runs out
  towards the scene, narrow where the rows have no values. On the main menu the camera turns the car out from behind
  the list (`CameraRig::make_room`).
- **Results:** the pages after a race and after a pursuit start with the figure (the place, or the time) and a few
  facts, then the lines. The player's row stands on a tick of the accent, and every other racer has the gap to the
  player. The racers a page can be about are its tabs.
- **One rival:** the reputation overview, the rival's races, milestones and bounty, and the way into the next boss race are
  lists with the rival beside them: the picture, the car and what the rival still asks for (`menu/rival_sheet.rs`). A race
  shows its map, a milestone its goal and the time or the figure to beat.
- **A rival's page** (`SafeHouseRivalBio.fng`, `menu/rival_bio.rs`): the game's own picture of the rival (`RIVAL_nn_BG`)
  over the whole window, their tag (`RIVAL_nn_GRAF`) sprayed on it, and at its dark side the rank as the title and, at the
  foot, the name, the alias, the car, the strength and the bio in a column of at most 390 units. Opened from a menu it is
  there at once. Section 2.2 has the introduction of a new rival.
- **A race on the road:** Interact at a race's marker opens the race on a narrow sheet at the right, over the game, which stays
  in view (`menu/event.rs`; [../career-engage-event.md](../career-engage-event.md)). It has the kind and what a win pays, the
  name, the whole route, the laps, the length and the police, and the player's best; a race never driven says so instead
  of zeroes. Accept and Decline stand side by side, as the package's buttons do, and Left and Right choose. The dark panel
  the original puts over the game is left out. A press held over from the marker answers nothing.
- **Marker cards:** a row of cards, as the package has, dealt from the left after the congratulations. Nothing can be picked
  until they are all there, and a card turns over before the next pick (`story-flow-2.md`, "The marker screen's timing").
  The selected one rises and says under the row what it is; a turned one shows its marker and a check (`menu/cards.rs`).
  At the right of the title stands where the shop has something new, from the congratulations on (`story-flow-2.md`, "The
  marker screen's timing"). The package has four pictures and lights some; here only those places are named.
  Left and right choose, as in the original.
- **Told pages:** a region that opens and the end of the career are the game's picture over the whole window with the words
  at its foot (`menu/story.rs`). The win screen's texts change when the package's do and end on the logo.
- **Photos:** a won race's photo and a speed trap's keep the frozen world as the picture (`menu/photo.rs`), with a
  print's thin frame or the police camera's corner marks and the figures at the bottom left. The prompts keep as far off
  the frame at the right as the text does at the left. The page opens on the shutter's
  sound, not at a fixed time: a white flash, then the frame, the title, its brush stroke, the figure and the facts within a
  second. The picture settles from overexposed, and a flash at the camera lights the car at night
  ([../race-finish-effects.md](../race-finish-effects.md) section 3.1). Only the corner with the text and the edge under the
  prompts have a shade. For a win a light runs along the stroke every 5.5 s, with a little grain, and the picture moves in
  slowly; a speed trap's photo has neither the stroke nor the movement. The buttons answer from the moment they do in the
  original, whatever still moves. **Reduced flashes** (F8 > Sky) makes the flash one soft light.
- **Title screen:** the game's own picture and logo, and the prompt on a stroke of paint once the button is taken.
- **Motion:** the title and its stroke come first, then the rows from the left in a short stagger that gets tighter down
  the list, so a page of ten is up as soon as a page of four: all of it within a quarter of a second. Section 2.1 has the
  way from one page to the next. Motion reduction: everything at rest.
- **From page to page [ours]:** a press answers at once. The packages under the look are not on screen, so their entrance
  and leave scripts (about half a second each, in which the original takes no input) are run ahead: the next page is up in
  the frame of the press and listens a frame or two later (`frontend/screens/quick.rs`). A button held over from the page
  before is dead until it is let go while the others work, so one press never goes two pages on. The last press made while
  no page listens is kept for 0.4 s and carried out once, but never answers a question (a dialog). Pages that tell
  something at their own pace (a photo, a message, the marker cards, the loading screen, a new rival) keep the package's time, and so
  does the ticket of an arrest, which ends in a choice that costs money. The other results answer like any page.
  Original and Remastered keep every wait.
- **Scale:** menus have their own scale (1.0) and take `[custom_hud] text_size`, `high_contrast` and `palette`, not
  `[custom_hud] scale` ([visual-identity.md](visual-identity.md) section 6).

### 2.1 In and out [ours]

One movement for every page, and none of it holds up a press: a page listens while it moves.

| Part | Time | Where |
|---|---|---|
| title, then its stroke | up by 0.17 s and 0.24 s | `list.rs`, `backdrop.rs` |
| rows, one after the other | 0.14 s each, the last one done by 0.25 s | `list.rs`, `row_start` |
| tabs, bars, cards, a car's facts | 0.17 to 0.24 s | the page's own file |
| a question (dialog) | 0.16 s | `dialog.rs` |
| results: the amount counts up | 0.55 s, the facts under it from 0.06 s | `report.rs` |
| what a chase paid is counted out | 1.0 s for one line, 2.9 s at most (section 2.2) | `count_out.rs`, `theme/tally.rs` |
| a page that leaves | 0.13 s, 20 units to the left, over the next page | `frontend/screens/leaving.rs` |
| the dark under the page | 0.18 s, from the shape of the page before | `shade.rs` |
| the HUD, when a menu opens over the game or closes | out 0.13 s, in 0.18 s | `hud/passage.rs` |

- While the HUD fades in, new pictures (words, numbers, icons) are made for at most 1.5 ms of each frame; the rest wait
  for the next frame. The first frame after a scene used to make all of them at once and took three times as long.
- A page that is gone has no list any more, so the picture it was last drawn as is kept and fades over the next one. It is
  a picture only: the next page has the input from its first frame. Most of it is gone in the first 0.05 s, and the words
  of the next page start just after it, so the two are never read in one another. The line at the foot (what the row does,
  the keys) is in one place on every page and changes over at once.
- The dark under the words belongs to no page. It goes over from the shape of one page to that of the next, so there is no
  bright frame between two pages.
- The clock stands still while the game loads something: a frame counts for 1/20 s at most, so a page opened by a slow
  frame still comes in. The movement takes the same time at every frame rate.
- Nothing comes in again when a value changes, a dialog closes or a page of results is turned: the title and the amount
  stand, only the lines that changed come in.
- A loading screen, the title screen, a photo, a message of the story and the credits have an end of their own and are not
  faded.

What the original does, from the packages' scripts and the messages they end with (1200 ticks a second). "On" is the time
from opening to the first press it takes, "off" from the press to the next page **[install]**:

| Screen | On, ms | Off, ms | | Screen | On, ms | Off, ms |
|---|---|---|---|---|---|---|
| rewards of an escape | 16 | 416 | | track select | 16 | 500 |
| pursuit statistics | 416 | 416, a page turn 417 | | track options | 266 | 250 |
| ticket of an arrest | 500 | 50 | | challenge series | 500 | 500 |
| race results | 16 | 50 | | race briefing | 16 | 500 |
| main menu | 16 | 533 | | car select | 1016 | 50 |
| its second level | 500 | 533 | | inbox | 16 | 416 |
| options | 266 | 250 to 300 | | a message | 416 | 416 |
| pause menu | 416 | 433 | | jukebox | 500 | 500 |
| pause options | 433 | 416 to 450 | | rap sheet | 1850 | |
| controls | 266 | 50 | | rival's races, milestones, bounty | 500 to 750 | |
| win photo | 2016 | 433 | | dialog | 250 | 50 |

### 2.2 Counting out [ours]

What an escape paid (`PostRace_MilestoneRewards.fng`) is told in beats, as the original tells it line by line, only quicker:

| Beat | When | Picture | Sound, from the game's own files |
|---|---|---|---|
| a line | the first after 0.28 s, then one each 0.34 s; many lines share 1.8 s | it lands with the picture of what it pays for and a short light, and its amount runs into the total within 0.24 s | the one the package plays for a line |
| a milestone or a record | the next line waits 0.20 s longer | its picture starts larger, and a light runs along the line in the accent | the same, and the one of the picture's move |
| the total | 0.42 s after the last line | the figure is hit: it turns to the accent as it falls to its size, and the brush draws its stroke under it. The facts beside it give way | both |

- Up to eleven lines fit over the footer: many stand closer together, and their text goes with them. With all of them the
  total still comes 2.5 s after the page.
- The total keeps the accent. The page behind it says the chase's duration in white: it is a fact, not what was won.
- One press finishes the count at once: what is left lands together with the hit on the total. The next press continues.
- It is told once. Back from the statistics page everything stands, and there is no sound.
- With motion reduced it is not counted out: everything stands at once, with the total's sound.

**The sounds of a page that is run ahead.** The packages play their sounds from scripts. Custom runs a page's scripts ahead
to where the page listens (section 1), so the ticks of the statistics' rows all came in one frame and were heard as one.
A sound that a script repeats now keeps its distance from the first one; a page that closes takes its remaining ticks with it.

### 2.2 A new rival [ours]

The bio of the Blacklist sequence introduces the rival. The package plays its introduction and its sounds unseen, at its
own pace, and the look shows its own at the same times (`ui/theme/rival_intro.rs`; the clock is read off the title's
scripts, `career_screens/blacklist_introduction.rs`).

| Seconds | The original | Sound | The Custom look |
|---|---|---|---|
| 0.38 | the picture fades in | | the picture, dark |
| 0.80 | "next rival" slams | 159 | "next rival" hits |
| 1.08 | "blacklist" and the rank slam | 90 | the rank hits, a stroke is drawn under it |
| 3.42 | "next rival" goes | 156 | it is whipped away |
| 3.58 | "blacklist" goes | | it follows |
| 4.15 | splashes of paint | 158 | the rival is lit |
| 4.42 | the rank comes back at the top | 159 | the title hits |
| 4.58 | the name slams, then the alias | | the name sweeps in, then the alias |
| 4.78 | the tag | | the tag is sprayed |
| 7.92 | all of it leaves | 156 | the name makes room |
| 8.33 | the page of facts | 130 | the facts and the bio come in under the name |

A press before the facts are there brings them at once, with that page's one sound and none of those still to come; the
next press goes on. Leaving takes 0.12 s, in which the page goes dark. Without motion the parts fade in at the same times.

## 3. Screens

| Slot (id) | Custom component | PR |
|---|---|---|
| `MainMenu` (20) | `MainMenu`: the list of the main entries | 11a |
| `Categories` (21) | `Categories`: the option categories, in and out of the pause menu | 11a |
| `PauseMenu` (22) | `PauseMenu` | 11a |
| `SafeHouseMenu` (25) | `SafeHouseMenu` | 11a |
| `OptionTable` (23) | `OptionTable`: rows with values | 11a |
| `Dialog` (27) | `Dialog`: a centred plate with the message and its buttons; the notice of a lost controller (`ControllerUnplugged.fng`), without a button, in Custom alone | 11a |
| `ControlsList` (28) | `ControlsList`: actions and their live bindings | 11b |
| `Jukebox` (29) | `Jukebox` | 11b |
| `Credits` (30) | `Credits` | 11b |
| `Blacklist` (40) | `Blacklist` | 11b |
| `LanMenu` (31), `LanHud` (32) | `LanMenu`, `LanHud` | 11b |
| `RaceResults` (33) | the results of a race (`PostRace_Results.fng`), what a chase paid (`PostRace_MilestoneRewards.fng`), its statistics (`PostRace_Pursuit.fng`) and the ticket after a bust with its two payments (`Infractions.fng`), `menu/report.rs`. Remastered leaves them to the packages | |
| `RaceResults` (33) | the marker cards of a beaten rival (`SafehouseMarkers.fng`), `menu/cards.rs`. Remastered draws the package | |
| `CarLot` (41) | the car selects on `Car_Select.fng`: the career's, the car lot, the custom race's (also in split screen and for the LAN lobby) and the garage's Add Car, and Quick Play's brief, `menu/showroom.rs` ([car-select.md](car-select.md)). Remastered leaves them to the package | |
| `Garage` (46) | the garage's pages of parts, `menu/garage.rs` ([garage.md](garage.md)). Remastered leaves them to the packages | |
| `TrackSelect` (24) | the lists of races (`Track_Select.fng`, `ChallengeSeries.fng`), the custom race's options (`Track_Options.fng`) and the pages about one rival (the reputation overview, `*RaceSheet.fng`, `*Milestones.fng`, `*Bounty.fng`, `InGameRivalChallenge.fng`), `menu/tracks.rs`, `menu/rival_sheet.rs`; the race a marker on the road offers (`EngageEventDialog.fng`), `menu/event.rs`. Remastered leaves them to the packages | |
| `RegionUnlock` (43) | a region that opens (`SafehouseRegionUnlock.fng`) and the win screen (`GameWon.fng`), `menu/story.rs`. Remastered leaves them to the packages | |
| `Loading` (47) | the loading screens, `menu/loading.rs`, and the title screen (`MW_LS_Splash.fng`, `WS_MW_LS_Splash.fng`), `menu/story.rs` | |
| `Photo` (48) | the photo of a won race and of a speed trap (`InGamePhotoMaster.fng`), `menu/photo.rs`. Remastered leaves it to the package | |
| `WorldMapChrome` (26) | a Custom full-screen map: the game's world-map picture and icon textures (as Remastered draws them) with Custom chrome and the GPS route | 11b |
| `RadioCard` (10) | the radio card, rewritten in the new style | 11b |

The rap sheet at the end of the career uses the rap sheet's slot too. Its two login pages go straight on
(`RapSheetLogin_ENDGAME.fng`, `RapSheetLogin2_ENDGAME.fng`), as the normal ones do. The last page
(`RapSheetMain_ENDGAME.fng`, `rap_sheet/desk/warrant.rs`) tells itself at the original's pace: the mark goes down the six
pages, each read beside its row, to a seventh row with the warrant, whose level goes from the city to the whole country, and
then the page closes. Accept or Back closes it earlier.

Split screen's Press Start keeps its package. With PR 11b the old Custom `map_legend.rs` (the legend over the recoloured FEng world map) is
retired.

## 4. The HUD options page

The main menu and pause menu use the same category list. Gameplay opens with **Interface style** and
**Show HUD** in Original and Custom. Changing style rebuilds the current page with focus on the same setting.
When leaving the page, the category list follows the new style.

| Page | Original | Custom |
|---|---|---|
| Gameplay | HUD placement and Gauge pack | Placement is part of split-screen setup only |
| Player | Camera, Camera shake, Wider view at speed, Units, Gauges, race switches and both maps | Same camera, unit and gauge controls. Position and time, Leaderboard and both maps move to HUD |
| Control Options | Controller vibration | Controller vibration |
| Audio | Standard audio controls | Also Alert sounds and Alert volume |
| HUD | No category | The groups below |

The Remastered interface keeps its existing pages and controls. The config keys, limits, steps and save
format stay the same in all three styles. [HUD settings](../../hud-settings.md) lists the keys.

| Custom HUD group | Rows in display order |
|---|---|
| First rows | HUD detail, HUD size, HUD opacity, Text size, Accent colour |
| Map | Map position, Free Roam Map Mode, Race Map Mode, Map zoom, Road visibility |
| Driving | Race panels, Position and time, Leaderboard, Pursuit details, Free roam details, Markers on the road, Car readings, Driving alerts |
| Accessibility | Colour blind mode, High contrast, Reduce motion |

Basic and Detailed apply the existing six preset options at once. The row reads Custom when those options
differ from the selected preset. Turning off Race panels hides both panels without changing the two choices below it.
The two map rows change only their own context. The shared orientation shortcut still sets both for the session.
The help card explains the selected row. To inspect the page use
`view-screen Options.fng --options --category hud --ui-style custom`.

## 5. Tests (PR 11a, PR 11b)

- `vertical_look` (renamed) is true for Remastered and Custom without a mod theme, false otherwise; the 26 call sites
  still publish for Remastered exactly as before.
- Each Custom menu component builds from a fixed `MenuListCell`; the selected row's plate and
  bar; a disabled row.
- The HUD rows cycle and clamp their values and write the live settings.

## Icon checks

**[install, host]** Online stays disabled but has a car and globe. The stock PC install lacks
`MAIN_ICON_ONLINE` (0x20563D30). In both interfaces draw the added pictures with the same open
line work, padding and dark edging as the nearby pictures. Use the loaded Options gears for
Discord, Mods and Control Options. HUD uses the installed gauge in the Controls ring. Match the
loaded menu textures in Original and render the new outlines at higher resolution in Custom.
The extra HUD page remains exclusive to the interfaces that offer it.

Use the installed Top 15 picture on the Blacklist row. In Custom, for an active challenge
from 14 down to 1, change just the digits to match the row's stage. Leave the picture untouched
at 15, after the career is won or outside the active stages.

The remaining icon rows keep their installed or bundled art. Lists of values, individual parts,
saves and profile names remain text lists. See [comparison](../../provenance/menu-ride-selection.md#custom-menu-icons).
