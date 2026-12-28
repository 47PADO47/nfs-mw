# UI themes: the Custom radio card

The Custom theme's first component, `RadioCard`, and the retirement of the egui radio card. It is the one slot the
Custom theme fills today (`ElementId::RadioCard`, number 10). The contract it sits under is
[ui-themes.md](ui-themes.md) section 9. This page records what was built in T9 and what T12 must wire.

The Custom theme is being rewritten from scratch ([ADR 0013](../decisions/0013-custom-hud.md)); the new design is
[custom-hud/](custom-hud/README.md). This page stays as the record of the first Custom pieces.

- **Sources read:** `crates/nfsmw/src/hud/radio.rs` (the egui card, its placement and fade), `hud/viewport.rs` (the
  placement math it reuses), `devtools/mod.rs` (the egui call site), `libs/blackbox-ui/src/components/` (`Panel`,
  `Stack`, `Text`), and the Original cells (`ui/theme/original/frame.rs`) for the shared-cell pattern.
- **Data inputs:** none new. The card shows the song on the air from `Audio::now_playing()`, as before.
- **Status:** built (T9) and wired (T12). The HUD plugin fills the feed each frame and the composer draws the card
  when the Custom theme resolves `RadioCard` ([ui-themes-compose.md](ui-themes-compose.md) section 5). Under Original the
  EA Trax chyron draws the slot as before.
- **Superseded in part (Custom HUD 2026, PR 11b):** the card's look, place and timing are now the Custom style's
  (section 11). Sections 1, 3 and 6 describe the T9 card as it was; the feed (section 2), the `Text` change (section 4),
  what T9 removed (section 5) and the wiring (section 7) still hold, and the T9 placement (`radio_placement::anchor`) is
  what the Remastered card reads.

## 1. What the card is

`RadioCard` is a `blackbox-ui` component. Its `build` emits neutral nodes only, no egui:

| Node | Source | Content |
|---|---|---|
| background | `Panel` | `radio.background` colour, black at alpha 170 |
| title row | `Text` in a `Stack` (column, row 1) | the song title, `radio.title`, scale 1.0 |
| credit row | `Text` (row 2) | `Artist - Album`, or the artist alone, `radio.credit`, scale 0.8 |
| time row | `Text` (row 3) | `m:ss / m:ss`, with `  PAUSED` when held, `radio.status`, scale 0.8 |

The strings come from `hud::Card` (`credit()`, `status()`), the same as the egui card used.

**Timing** (the egui card's numbers, unchanged): the card is up for 6 s after the announcement (`SHOW_SECS`). Its
alpha is 1 until the last 1 s, then falls linearly to 0 (`FADE_SECS`). It emits nothing at alpha 0 or when there is
no card. The announcement is a new song, a pause or a resume (`RadioHud::update`, which restarts `age`).

**Placement** (`custom/radio_placement.rs`): the authored spot is the top-left corner (-300, -228) in FEng units from
the canvas centre. `hud::viewport::parameters` gives the scale and offset for the screen and `HudLayout`, so the card
moves and scales like the HUD's left side. The corner is then clamped so the card stays 4 points inside the window,
as the egui card did.

**Size:** a fixed box of 230 by 48 units at scale 1, with 6 units of padding. The egui card sized its box to its
longest line. The presenter squeezes a longer line into the fixed width, so very long titles lose some size.

## 2. How it gets its state: the feed

The card reads a shared cell, `RadioFeedCell` (`custom/radio_feed.rs`), the same pattern as `FrameCell`:

- `RadioFeedCell::set(&self, hud: &RadioHud, screen: Screen, layout: HudLayout)` copies, once per frame, the song on
  the air (`hud.song()`), its age (`hud.age()`) and the anchor for `screen` and `layout`. It is `pub(crate)`.
- `CustomTheme` holds a clone. `RadioCard::layout` reads a snapshot, does the fade from `age`, and lays out the
  components with the faded skin. `build` emits what `layout` made.
- The cell is `Arc<Mutex<..>>`, so it is `Send + Sync` as `Theme` requires. A poisoned lock is still a whole feed.
- `UiThemes::radio()` returns the clone the plugin keeps.

**Wired (T12):** the HUD plugin calls `themes.radio().set(&radio_hud, screen, settings.hud_layout)` once per frame,
after `radio::update` has run, using the same `Screen` the presenter gets. It needs no clock. The card's timing comes
from `RadioHud::age`, which `radio::update` advances by the frame delta.

Layout receives `bounds`, but the card ignores it. Its place comes from the feed (the HUD layout), not from the slot
it is drawn in. The composer must not place it again: no `hud.viewport.apply` on the card's nodes, and no chyron
transform.

## 3. The Custom skin

`custom/skin.rs` holds the keys and their values, and `ui/theme/mod.rs::default_skin()` returns them (the registry's
one skin, shared by all themes; the Original components read none of these keys):

| Key | Value |
|---|---|
| `radio.background` | `[0, 0, 0, 170]` |
| `radio.title` | `[255, 255, 255, 255]` |
| `radio.credit` | `[200, 200, 200, 255]` |
| `radio.status` | `[150, 150, 150, 255]` |
| `radio.font` | `fe_hash_upper("FONT_MW_BODY")` (the prompts' body font) |

The colours are the egui card's. The font is the presenter's body font at its own size, which stands for the egui
title size (15 units). The detail rows are 0.8 of that, from `Text::with_scale`.

## 4. The `Text` change

The Custom card needs two text sizes, and `Text` had none. A font size is the font's own, and the presenter applies a
node's world transform to its glyphs. So `libs/blackbox-ui` `Text` gained `with_scale(f32)` (default 1.0). The scale
is on the node's transform, and the justification origin does not move. The wrap width is the rectangle in unscaled
text. A scale of 1 leaves every existing node unchanged, and the existing tests still pass.

## 5. What T9 removed

- `crates/nfsmw/src/devtools/mod.rs`: the `radio` and `hud` system parameters, and the block that drew
  `crate::hud::show_radio` when `settings.radio_hud == RadioHudStyle::Custom` (T10 renamed the check to `settings.ui_style == UiStyle::Custom`). Nothing else in `run_ui` changed. The
  scene panels, the metrics overlay, the console and the graphics lab are drawn as before, with the same arguments.
- `crates/nfsmw/src/hud/radio.rs`: `show` and its egui imports, `placement`, the timing constants, and the
  time-filtered accessors `RadioHud::card()` and `opacity()`. Their timing moved to `radio_card.rs`, and the
  placement tests moved to `radio_placement.rs`. `Card` (with `credit()` and `status()`) and `RadioHud` keep their
  data (`song()`, `serial()`, the new `age()`) and the `update` system, which still feeds the EA Trax chyron
  (`hud/plugin.rs`) and the feed.
- `crates/nfsmw/src/hud/mod.rs`: the `show_radio` export. It now exports `Card` and `RadioHud`.
- Nothing else referenced `show_radio`. The workspace search before the change found only the devtools call site.

The EA Trax chyron (`Original` `RadioCard`, `hud/trax.rs`, `EA_TRAX.fng`) is unchanged.

## 6. Tests

- `custom/tests.rs`: `CustomTheme::element` returns `Some` only for `RadioCard` (and `None` for every other catalogue
  slot and for an id outside the catalogue). The card builds one background and three text rows with the right
  strings; the background alpha is 170 and the title alpha 255 while the card is up; at half fade both fall to about
  85 and 128; it builds nothing when idle or past its show time; and its background sits where the PC layout puts it
  on a 1080p screen.
- `custom/radio_placement.rs`: the PC, Classic and Xbox 360 layouts, the edge clamp in narrow and odd windows, and a
  window with no height.
- `custom/skin.rs`: the font key is the prompts' `FONT_MW_BODY`, and fading scales only the card's alpha.
- `hud/radio.rs`: the data tests (a new song, a pause, a stop, an album-less song), with `age` in place of the removed
  `card()` and `opacity()`.
- `libs/blackbox-ui/src/components/text.rs`: `with_scale` scales the transform and keeps the origin and wrap width.

Runs: `cargo test -p blackbox-ui` (67 and 1 passed); `cargo test --bin nfsmw ui::theme` (47 passed);
`cargo test --bin nfsmw hud::radio` (4 passed). The devtools tests were not run, as their GPU tests crash at
baseline.

## 7. Wiring (T12)

- `RadioFeedCell::set` runs each frame the HUD draws, as in section 2. The HUD viewport is not applied to the card's
  nodes; the card places itself from the same `parameters`.
- The card is the `RadioCard` slot's component, in its own layer before the HUD. Under Original the EA Trax chyron
  draws the slot, as before.
- The card's `z` is the default 1, and the background is built before the text, so the text draws on top at equal
  depth. The composer sorts by `index`, and the card's nodes keep their build order (stable sort, equal indices).
- Owed: the end-to-end screenshot with `--ui-style custom` on a GPU machine (`ui-themes-compose.md` section 7).

## 8. The speedometer and the tachometer (retired)

**Retired in the Custom HUD 2026 (ADR 0013, PR 5).** Sections 8 and 9 record the first drive card; its files are
deleted, and the horizontal cluster of PR 6 now fills the drive slots ([custom-hud-cluster.md](custom-hud-cluster.md)).
The Custom HUD reads `CustomFeedCell` (`custom/feed.rs`); `DriveFeedCell` stays for the Remastered theme.

The Custom theme also filled `Speedometer` (2) and `Tachometer` (1). Each is a neutral component, with no egui, and the
rest of the HUD (the gear digit in the tachometer group, the minimap, the blips, the pursuit board) stays Original.

- **Data:** `custom/drive_feed.rs`. `DriveFeedCell::set(&HudState)` runs once per frame in the HUD plugin, after the radio.
  It copies the speed in the unit shown (`display_speed`), the unit, the rev fraction, the red line fraction and the gear.
- **Placement:** `custom/drive_layout.rs`. A column in the bottom-right of the canvas: the rev bar, with the speed card
  under it. These are fixed FEng positions. The HUD layout setting does not move them yet.
- **Speedometer** (`custom/speedometer.rs`): a `Panel` and a `Stack` of two `Text` rows: the speed, then the unit and
  the gear (`R`, `N` or the number).
- **Tachometer** (`custom/tachometer.rs`): a track `Panel`, and a fill `Panel` whose width is the rev fraction. The fill
  turns red from the red line.
- **Skin:** the `drive.*` keys in `skin.rs`. They are not faded with the radio card.
- **Tests:** `custom/drive_tests.rs`.

Still Original: the minimap (it needs the track geometry and the blips, so it is a separate piece of work).

## 9. The drive cluster (retired)

The Custom cluster replaces the Original tachometer, speedometer, gear, nitrous, turbo and speed breaker slots. It is
one card in the bottom-right corner, drawn in parts by six slots, all fed from `DriveFeedCell` (`custom/drive_feed.rs`):

- **Tachometer** (`tachometer.rs`): the card and a thin 32-segment rev gauge. Segments are cyan, amber from 85% of the
  scale (`WARN_FRACTION`), and red past the red line.
- **Speedometer** (`speedometer.rs`): the speed in large digits and the unit (KM/H or MPH).
- **GearIndicator** (`gear.rs`): the gear in a box (red on the shift light), and a strip of eight pips for R, N and 1 to 6.
- **Nitrous, Turbo, Speedbreaker** (`meters.rs`): one row each, a label and a thin bar. A meter the car does not have
  draws nothing. The boost bar fills to 30 psi, a scale and not a limit.

Layout: `drive_layout.rs`. The HUD layout setting does not move the cluster yet. The palette is in `skin.rs` (the `drive.*` keys).
Tests: `custom/drive_tests.rs`.

PR 5 of the Custom rewrite deletes this cluster and PR 6 replaces it with the horizontal telemetry cluster
([custom-hud/telemetry.md](custom-hud/telemetry.md)).
## 10. The Custom menus (Custom HUD 2026, PR 11a)

The design is `docs/specs/custom-hud/menus.md`; this records what was built.

- **Which screens publish lists.** `Cx::list_look` (`frontend/logic/look.rs`, the old `vertical_look`) is true for
  Remastered and Custom when no mod theme took over. The icon menus, the option pages and the dialogs (confirm, alert,
  name entry) ask it. In PR 11a the other list screens asked a Remastered-only predicate and kept their FEng packages
  under Custom; PR 11b replaced it with a per-screen one (section 11).
- **The slots.** `CustomTheme::element` claims `MainMenu`, `Categories`, `PauseMenu`, `SafeHouseMenu`, `OptionTable`
  and `Dialog` (`custom/menu/mod.rs` `SLOTS`) before the shared `hud_component`, which mod token themes keep using.
  `build_themes` hands the theme the `MenuListCell` (`CustomTheme::with_menus`). One component, `CustomMenu`, draws all
  six from the list: a dialog is a centred plate, the pause menu dims the whole window, a settings page has a value
  column, the rest is a list down the left of the content box. A slot with no list draws nothing.
- **Look.** Custom tokens (`custom.*`) and the OS fonts (`text.rs` `Label`, sizes `MENU_ROW` and `MENU_TITLE`); the
  selected row on a raised plate with a 3-unit accent bar; chevrons and a 10-segment slider for values; a scroll track
  for lists longer than eight rows; the list's message as the description line; the footer's hints from the live
  bindings at the bottom right. The menus have their own scale; `[custom_hud] text_size` and `motion_reduction` reach
  them as skin metrics (`custom/menu/look.rs`, merged by `UiThemes::refresh_skin`), the palette and high contrast through
  the `custom.*` colours. The selection plate glides 150 ms between rows (`custom/menu/glide.rs`), and jumps with
  motion reduction.
- **Pointer.** The frontend tests clicks against the look that draws the list (`frontend/screens/geometry.rs`
  `ListGeometry`, set each frame from the settings): the Custom geometry is `custom/menu/layout.rs` `MenuFrame`, the
  dialog's `dialog_row_at` and the footer's `hint_at`. Both looks show the frontend's eight-row window.
- **Not built.** The screens' crossfade over `mode_change`; per-row descriptions (a `MenuEntry` has none, so a
  disabled row's reason and the "Custom only" notes are a page line instead); the Original package's FEng screens are
  still what Original draws.
- **Tests.** `frontend/logic/look.rs` (the truth table), `custom/menu/tests.rs` (node output per state), `layout_tests.rs`,
  `glide.rs`, `look.rs`, `frontend/screens/geometry.rs`, `frontend/hud_options_tests.rs`, and `saves.rs` (the
  `[custom_hud]` table in a saved profile).

## 11. The Custom list screens, the LAN screens and the radio card (Custom HUD 2026, PR 11b)

The design is `docs/specs/custom-hud/menus.md` section 3; this records what was built.

- **Which screens publish lists.** `Cx::screen_list_look(ListScreen)` (`frontend/logic/look.rs`) replaces the
  Remastered-only predicate at its 17 call sites. Remastered answers yes for every screen, as before. Custom answers yes
  for `Controls`, `Jukebox`, `Credits` and `Blacklist` (the list of rivals, the bio, the safe house's entry and the
  reputation overview between them, which must follow the list so the boss race stays reachable), and no for `Markers`
  and `RepSheets`, which keep their packages. See [frontend-menus.md](frontend-menus.md) section 6.
- **The slots.** `custom/menu/mod.rs` `SLOTS` adds `ControlsList`, `Jukebox`, `Credits` and `Blacklist`; `CustomMenu`
  picks the page from the list's style: the credits roll (`credits.rs`), the Blacklist (`blacklist.rs`), a rival's bio
  (`rival.rs`), the playlist on the `Jukebox` slot (`jukebox.rs`), the list for the rest. `LanMenu` (`custom/menu/lan.rs`)
  and `LanHud` (`custom/lan_hud.rs`) read the LAN cell, which `build_themes` hands the theme (`CustomTheme::with_lan`,
  the `FrameCell`'s `lan()`, as Remastered reads it). Mod token themes keep the shared `hud_component` (the radio card)
  and fall back to Original for the menus and the LAN screens.
- **Key list.** A settings list whose value column holds the two bindings as two key caps (`keys.rs`), the primary on
  the left; the selected row's focused cap is raised with an accent line; an unbound key (`---`) is faint. The caps
  split the column at its middle, where the frontend's `along` press picks the binding. After the package's eight rows
  the list has a row for each HUD action (`HUD_ROWS` in `frontend/controls_screen.rs`): Map mode, Expand the map, Map
  zoom in and out, Map north-up / heading-up, Show or hide the HUD and Dismiss a notification, named by
  `input/hud_labels.rs`. They rebind as the other rows do (a press waits for the next key, Escape cancels), and the
  list keeps its own focus and scrolls its eight-row window to them. Remastered lists them too; the Original look draws
  the package's eight rows only.
- **Playlist.** The songs as settings rows with the mode right-aligned; the order of play beside the title's rule
  (`Parts::subtitle`), not on the description line.
- **Credits.** A scrim over the window, the title, and the roll centred in the content box between the title and the
  footer, fading over 40 units at either end; a line of capitals is a heading in the spaced face and the accent colour.
- **Blacklist.** Fifteen rows (rank, picture, name, bounty, status: success for complete, the accent for in progress,
  faint for locked), the selection plate gliding between them, the count of rivals beaten at the title's right, and the
  selected rival's card at the right (picture with an accent frame, name, alias, bounty, status) when the window has
  140 units for it. `BlacklistFrame` is shared with the hit test (`ListGeometry::row_at`). The bounty is the number the
  frontend writes, with no currency sign (no catalogue entry formats money).
- **Bio.** The picture on the left, then the name, the alias, the car and the strength (spaced headings over values)
  and the bio wrapped with the dialog's `wrap`, stopping above the footer.
- **LAN page.** The page's list as a Custom list (its own glide slot), the status line beside the title, the failure on
  the description line in the danger colour, and the chat on a plate right of the rows when 150 units are left. The LAN
  click map follows (`ClickMap::in_custom`).
- **LAN HUD.** From the content box's anchors at `[custom_hud] scale`, `text_size` and `opacity`: the feed on a plate at
  the bottom left (raised clear of the condition chip, the newest line lowest, each line keeping its fade, notices in
  the secondary colour), the countdown in the upper third with the vote on a plate under it, and the spectator's panel
  at the top right.
- **Radio card.** Rewritten (`radio_card.rs`): a Custom plate with the accent line at the content box's top-left anchor
  (`radio_placement::card_rect`, at the HUD scale, taller with the text size), the title in the label face, the artist
  and album in the secondary colour, the time in the numeric face, each row shrunk to fit. It reads the same
  `RadioFeedCell` for the song and its age, and the Custom feed for the window and the options. It fades in over
  `fade_in`, slides in from the left over `slide` (not with motion reduction), fades out over the last `fade_out` of its
  six seconds, and takes `[custom_hud] opacity`. `hud_component` still returns it for `RadioCard`, so a mod theme with
  tokens draws it in its own accent. The old `radio.font` skin key and the card's faded skin went with the old card.
- **Not built.** The crossfade between screens; a column header for the Blacklist's bounty; the screen's Defaults and
  Clear keys (`docs/specs/controls-remap.md` section 3), so a key is unbound or reset through `[bindings]` or the
  console.
- **Tests.** `frontend/logic/look.rs` (the per-screen truth table, and Remastered unchanged),
  `custom/menu/screens_tests.rs` (the key caps and focus, the pause scrim, the playlist's order line, the roll's fades and
  headings, the Blacklist's rows, card, narrow window and hit test, the bio), `custom/menu/keys.rs`, `credits.rs`,
  `lan.rs`, `custom/lan_tests.rs` (the LAN page and HUD), `custom/tests.rs` (the slots, the radio card's rows, fades,
  opacity, place and slide), `radio_placement.rs`, `frontend/screens/geometry.rs` and `frontend/lan/present/tests.rs`
  (the clicks), `frontend/controls_screen_tests.rs` (the HUD rows in the list looks and not in Original, the scroll to
  them, and a rebinding).
## 12. The Custom world map (Custom HUD 2026, PR 11c)

The design is `docs/specs/custom-hud/menus.md` section 3 (the `WorldMapChrome` row); this records what was built. Code:
`crates/nfsmw/src/ui/theme/custom/full_map/`.

- **The slot.** `CustomTheme::element` returns `FullMap` for `WorldMapChrome`, and `UiThemes::world_map_chrome` maps
  Custom to `Chrome::Drawn`, as it does Remastered. The frontend then treats both alike: the FEng map screen runs
  underneath and is not presented, the pointer is the map's own over the whole window, and the wheel and a drag zoom and
  pan anywhere. The old legend over the recoloured FEng screen (`map_legend.rs`, `WorldMapLegendCell`, the `legend.font`
  skin key and the per-blip rows of `frontend/world_map/legend.rs`) is gone. Mod token themes are unchanged: they share
  `hud_component`, which never drew the map.
- **The feed.** `FullMapCell` (`UiThemes::custom_world_map`), filled by the frontend plugin each frame the map is open
  with a `FullMapSnapshot`: the frontend's `WorldMapFrame`, the footer hints with the live bindings
  (`world_map::control::hints`) and the window's aspect. Remastered's cell gets the same frame. The frame carries the
  roads, the GPS route and the city's calibration, read from the HUD state at open with the blips (`control::open`); the
  map opens only from free roam (the M key), before the world freezes, so no extra resource is needed.
- **Placement** (`fit.rs`, `art.rs`). The picture and the icons are placed from the frontend's picture coordinates
  (`PlacedBlip::map`, `PlayerMark::map`, `LiveBlip::map`, 0..1 on the picture) through the camera (four zoom levels and a
  pan) onto the full-screen picture square (`Picture::FULL`, the window's height, centred), the placement the cursor
  picks blips by, so an icon lies where it is found. Only the GPS route's strokes need the world: world to picture
  (`Calibration::to_map`) and on through the same camera, as a north-up `MapView`.
- **What is drawn**, back to front: the theme's scrim over the window and its overlay plate under the picture's square
  (faded in as the map opens); the game's picture (`WorldMapFrame::texture`, the career stage's, or the running race's
  `event_picture`) sized by the zoom, tinted by `theme.line`, with a veil of `theme.scrim` at 40% of its alpha; the GPS
  route in the guide colour, the stretch behind the player at half alpha; the current tab's blips as the game's icon
  textures in the game's tints (`control::icon_name`, `blip_rgba`, the same files and tints Remastered draws, the focused
  one larger); the racers, police cars and checkpoint of `WorldMapFrame::live` turned to their bearing (`LiveBlip::icon`,
  `rgba`), the helicopter over them; the route's end as the checkpoint icon in the guide colour; the players' cars as
  `Minimap_Icon_Car` (the second player's in the `info` colour); a ring on the focused place or a cross at the pointer;
  then the chrome. The roads are the picture's: nothing of the map is stroked by hand but the route.
- **Chrome.** "MAP" in the spaced face with the three tabs under it (the current one bright on an accent rule) and the
  zoom at the top right; the legend plate at the right (the player, the GPS route when there is one, each style of the
  tab with its icon and how many are on the map, the focused style in the accent colour, the empty line when the tab has
  none; the legend key hides it); the focused place's card at the bottom left (its icon and name, its distance only when
  the player's place is known, and how to set the GPS); the menus' footer (`menu::footer_parts`).
- **Not drawn.** The roads of the HUD state and the network fit of earlier versions: the frame still carries `roads`
  (read at open), but the Custom map no longer draws them; the picture has them.
- **Tests.** `custom/full_map/tests.rs`: the projection and its agreement with the frontend's picking, the legend rows
  under each tab, the picture (its size under the zoom, the race picture replacing it), the blips', cars', helicopter's
  and route end's icon textures, the slot claimed, a closed map drawing nothing, the legend key, the focused card.
  `ui/theme/tests.rs`: Custom is `Chrome::Drawn`. `frontend/world_map/overlay.rs`: the frame carries the roads, the route
  and the calibration until the map closes. Remastered's map tests are unchanged.

## 13. The Custom pages of parts, races, messages and the rap sheet

These screens publish a `MenuList` whose entries are `MenuValue::Part`; the selected one has a `PartCard` with what the
page says besides its rows (`ui/theme/part_card.rs`). They share the rows, the filters over them and the marks at their
ends (`custom/menu/shop.rs`).

- **`Shop`.** The pages of the garage and the inbox: the card is a plate low at the right.
- **`Palette`.** The paint pages: swatches in place of rows (`swatches.rs`).
- **`Tracks`** (`tracks.rs`). The track select and the challenge series: a tall sheet at the right with the race's map
  and its facts.
- **`Letter`** (`letter.rs`). An open message: a sheet that scrolls when the text is longer than it.
- **`RapSheet`** (`record.rs`). The same tall sheet with a line or two, a row of facts and a table. The table's rows and
  text close up until all of them are on the sheet; a cell gives way to the one written from the other side.
- **Filters.** Left and right step through them, and a click opens one. Filters that do not fit over the rows leave only
  the open one between its two chevrons; a press on it goes on to the next.
- A narrow window (4:3) has no room for a sheet: the rows are then all there is.
