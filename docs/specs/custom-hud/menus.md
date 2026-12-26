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
- **Rows:** a menu of places to go is set large in the display face, a page of settings in the label face on dark
  slats with the values in a column. The selected row is the one solid slab of the accent on the page; the slab glides
  from row to row, leaves an afterglow, and a light crosses it once as it lands. A disabled row is dimmed.
- **About the selection:** beside a page of settings a card says what the selected setting does
  (`frontend/options_about.rs`, `options-about.ftl`). In a narrow window it is a line at the bottom left.
- **Pictures:** an entry that has a picture (the icon menus' own textures) shows it before its label in every HUD theme;
  a list in which some entry has one keeps one label column, and an entry without a picture draws the HUD icon set's
  pictogram (`menu/picture.rs`).
- **Values:** a cycling value stands between small chevrons, a slider is a bar with its number.
- **Backdrop:** the menu's scene ([menu-backdrop.md](../menu-backdrop.md)) with a shade behind the list that runs out
  towards the scene, narrow where the rows have no values. On the main menu the camera turns the car out from behind
  the list (`CameraRig::make_room`).
- **Results:** the pages after a race and after a pursuit start with the figure (the place, or the time) and a few
  facts, then the lines. The player's row stands on a tick of the accent, and every other racer has the gap to the
  player. The racer a page is about changes with the shoulder buttons, left and right, or a click on the arrows beside
  the name.
- **One rival:** the reputation overview, the rival's races, milestones and bounty, and the way into the next boss race are
  lists with the rival beside them: the picture, the car and what the rival still asks for (`menu/rival_sheet.rs`). A race
  shows its map, a milestone its goal and the time or the figure to beat.
- **Marker cards:** a row of cards, as the package has, dealt from the left after the congratulations. Nothing can be picked
  until they are all there, and a card turns over before the next pick (`story-flow-2.md`, "The marker screen's timing").
  The selected one rises and says under the row what it is; a turned one shows its marker and a check (`menu/cards.rs`).
  Left and right choose, as in the original.
- **Told pages:** a region that opens and the end of the career are the game's picture over the whole window with the words
  at its foot (`menu/story.rs`). The win screen's texts change when the package's do and end on the logo.
- **Photos:** a won race's photo and a speed trap's keep the frozen world as the picture (`menu/photo.rs`): a flash, a
  print's thin frame or the police camera's corner marks, and the figures at the bottom left.
- **Title screen:** the game's own picture and logo, and the prompt on a stroke of paint once the button is taken.
- **Motion:** the rows come in from the left 22 ms apart. Motion reduction: everything at rest.
- **Scale:** menus have their own scale (1.0) and take `[custom_hud] text_size`, `high_contrast` and `palette`, not
  `[custom_hud] scale` ([visual-identity.md](visual-identity.md) section 6).

## 3. Screens

| Slot (id) | Custom component | PR |
|---|---|---|
| `MainMenu` (20) | `MainMenu`: the list of the main entries | 11a |
| `Categories` (21) | `Categories`: the option categories, in and out of the pause menu | 11a |
| `PauseMenu` (22) | `PauseMenu` | 11a |
| `SafeHouseMenu` (25) | `SafeHouseMenu` | 11a |
| `OptionTable` (23) | `OptionTable`: rows with values | 11a |
| `Dialog` (27) | `Dialog`: a centred plate with the message and its buttons | 11a |
| `ControlsList` (28) | `ControlsList`: actions and their live bindings | 11b |
| `Jukebox` (29) | `Jukebox` | 11b |
| `Credits` (30) | `Credits` | 11b |
| `Blacklist` (40) | `Blacklist` | 11b |
| `LanMenu` (31), `LanHud` (32) | `LanMenu`, `LanHud` | 11b |
| `RaceResults` (33) | the results of a race (`PostRace_Results.fng`), what a chase paid (`PostRace_MilestoneRewards.fng`), its statistics (`PostRace_Pursuit.fng`) and the ticket after a bust with its two payments (`Infractions.fng`), `menu/report.rs`. Remastered leaves them to the packages | |
| `RaceResults` (33) | the marker cards of a beaten rival (`SafehouseMarkers.fng`), `menu/cards.rs`. Remastered draws the package | |
| `CarLot` (41) | the car selects on `Car_Select.fng`: the career's, the car lot, the custom race's (also in split screen and for the LAN lobby) and the garage's Add Car, and Quick Play's brief, `menu/showroom.rs` ([car-select.md](car-select.md)). Remastered leaves them to the package | |
| `Garage` (46) | the garage's pages of parts, `menu/shop.rs` ([garage.md](garage.md)). Remastered leaves them to the packages | |
| `TrackSelect` (24) | the lists of races (`Track_Select.fng`, `ChallengeSeries.fng`), the custom race's options (`Track_Options.fng`) and the pages about one rival (the reputation overview, `*RaceSheet.fng`, `*Milestones.fng`, `*Bounty.fng`, `InGameRivalChallenge.fng`), `menu/tracks.rs`, `menu/rival_sheet.rs`. Remastered leaves them to the packages | |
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
| Player | Camera, Camera shake, Wider view at speed, Speed units, Gauges, race switches and both maps | Same camera, unit and gauge controls. Position and time, Leaderboard and both maps move to HUD |
| Control Options | Controller vibration | Controller vibration |
| Audio | Standard audio controls | Also Alert sounds and Alert volume |
| HUD | No category | The groups below |

The Remastered interface keeps its existing pages and controls. The config keys, limits, steps and save
format stay the same in all three styles. [HUD settings](../../hud-settings.md) lists the keys.

| Custom HUD group | Rows in display order |
|---|---|
| First rows | HUD detail, HUD size, HUD opacity, Text size, Accent colour |
| Map | Map position, Free roam map, Race map, Map zoom, Road visibility |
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
