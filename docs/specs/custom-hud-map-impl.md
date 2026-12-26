# Custom HUD map: implementation notes

How the Custom HUD's map is built (the design is `docs/specs/custom-hud/map.md` and `fair-knowledge.md`; ADR 0013). This page records what the road data has, the rules the code follows, and what is
not done yet.

Code:

- `crates/nfsmw/src/hud/map_roads/`: the roads as simplified polylines in a uniform grid, built on the scene side.
- `crates/nfsmw/src/ui/theme/custom/map/`: the map component (modes, place, backdrop, memory, view, picture, icons,
  roads, route, marks, draw, cue).
- `crates/nfsmw/src/hud/map_face.rs`: the original's minimap window for the corner (section 9).
- `crates/nfsmw/src/hud/map_picture.rs`: the game's map tiles and calibration for the picture (section 9).
- `crates/nfsmw/src/hud/map_keys.rs`: the map's keys applied to the live settings.
- `crates/nfsmw/src/input/bindings.rs` (`hud_map`): the default bindings.

## 1. Road data and its classes

The map reads the traffic's road network (`TrafficWorld::road_graph()`, `blackbox_roads::RoadNetwork`). What it
has, from `docs/formats/road-network.md` (counts of this install) and the code:

| Data | What it says | Used for |
|---|---|---|
| Profile zones (`RNpf`) | lane kinds per node: traffic (1,634 zones), sidewalk, shoulder, median (160), barrier (75), road (471) | main against side |
| `NO_TRAFFIC` (1,356 segments) | traffic never drives the segment | the path class |
| `DECISION` (3,463) | a connector inside a junction, from each way in to each way out | through connectors only |
| `CURVED` (5,892) | a Bézier segment | sampling |
| `SHORTCUT` (0) | runtime only, set by race setup | nothing: see below |
| `RNrd` roads | a chain of segments; `scale` 1.0 everywhere, shortcut number 0xFF everywhere, a speech id | nothing |

**Classes** (`hud/map_roads/classify.rs`):

- **Path:** a segment flagged `NO_TRAFFIC`. Drawn by the Expanded map only, in the rule tone.
- **Main:** at least 4 traffic lanes (both ways together, the larger of the two end profiles), or a median or barrier
  zone (a divided road). 1.5 units wide, the theme's `line`.
- **Side:** everything else. 0.9 units wide, `line_minor`.

The lane threshold is **[ours]**, chosen so a street with one lane each way is a side road and one with two each way
(or a divided road) is a main road. How the install's roads split under it has not been counted or checked on screen
yet. **[unconfirmed]**

**No shortcut class.** `SHORTCUT` is zero in the file, and the rewrite's race setup never sets it (no code reads or
writes the flag outside `blackbox-roads`), so there is nothing to class by. If race setup starts setting it, a
`Shortcut` class drawn dashed is the follow-up.

**Junctions.** Drawing every `DECISION` connector fills a junction with a fan of curves. Only the connectors whose
direction turns less than 35° between their two ends are kept: they close the gap between the roads at the junction
and draw a plain crossing. The turning ones are dropped.

## 2. Simplification and the grid

- Each kept segment becomes a 2D polyline in render space (x forward, y left, metres, as `MapPosition`): a straight
  segment is its two ends; a curved one is cut in halves (at least into quarters, at most 1/256) until each piece's
  middle is within 1.5 m of its chord, then thinned with Douglas-Peucker at 1.5 m. The polyline stays within 3 m of
  the curve (each step allows its tolerance).
- One polyline per segment; segments are not chained into longer roads, so a bend between two segments is a butt
  joint. At map widths of one or two units it does not show.
- The grid has cells of 128 m over the roads' bounds; each cell lists every road whose pieces' boxes cover it.

## 3. Handover and the cache rule

- **Built once per network.** `scenes/world/open.rs` builds `MapRoads` from the traffic's network when the world
  opens, behind an `Arc` (`MapRoadsHandle`). Every HUD frame copies the handle into `HudState::map_roads`
  (`scenes/world/hud.rs`): a reference count, never a copy of the roads. Two handles compare equal only when they
  share the same roads, so comparing HUD states never walks them.
- **The car's place.** `HudState::minimap` is `None` when the `minimap` setting is off, so the HUD plugin copies it
  to `HudState::map_car` in `sync` before applying the setting. GPS directions still use this position when the map is off.
  The Custom feed hides the map for that context without changing the saved placement.
- **The local set** (`custom/map/roads.rs`) is the roads of the grid cells under a circle round the car, 1.4 times the
  view radius. It is queried again only when the car has moved more than 25% of the view radius from where the set
  was taken, the view radius has changed by more than 10%, or the network is another one. The margin covers both
  thresholds, so no road in view is missing between two queries. A frame with no change only projects the cached
  roads and builds their strokes. Off does not touch the set.
- **The race route** (`hud/map_roads/race_route.rs`). `RaceSession::route` (the opponents' `blackbox_roads::Route`)
  runs through every gate of every lap. When the session starts (`scenes/world/race/start.rs`), the first lap's legs
  (checkpoints plus the finish) are sampled like the roads (each step's piece of its segment's centre line, a missing
  leg as the straight line between its goals), thinned at 1.5 m, and each kept point keeps its distance along the
  route. A lap race (circuit, knockout) is closed: the line runs on to its first point. The result sits in the session
  as a `RaceRouteHandle` (an `Arc`), and `hud_frame` copies the handle into `HudState::race_route` while a session
  exists, `None` outside a race. The player's place on the lap is the route's length less `race_info.remaining_m`,
  modulo the lap's length, so splitting the line costs a binary search per frame. A pursuit challenge has no route
  and draws none.
- **Memory between frames.** The theme makes a fresh component every frame, so the local set, the zoom spring and the
  mode change live in a `MapMemoryCell` the `CustomFeedCell` holds (`custom/map/memory.rs`).

## 4. Modes, orientation and motion

| Mode | Draws |
|---|---|
| Off | nothing |
| Compact | the minimap: a circle with a radius of 11.1% of the box height in the bottom-left corner for 330 m, 0.6 more opaque than `map_opacity` |
| Centered | the on-screen map: a soft field of 44% by 23.5% of the box height (half sizes) for 860 m, at `map_opacity` |
| Expanded | 60% by 30% for 1700 m, at `max(map_opacity, min(map_opacity + 0.25, 0.85))`, plus paths and the stretch of the route already driven (at half the route's alpha) |

**Placement** (`map/place.rs`). An `Area` holds the centre, the half sizes, the car's place, the clip (a rectangle on the
screen, `Clip::Circle` in the corner), the clip of the strokes' middles, which keeps their width inside, and the soft
edges of the roads and of the route. The on-screen map hangs from the safe
area's top; its half width is held back by `SIDE_RESERVE` (178 units at scale 1) for the top columns, down to 90 units.
`cleared(frame, settings)` returns the frame with the bottom-left corner moved up by the minimap's height
(`HudBox::with_corner_clearance`), which the radio card stacks on. The settings name `centered` is kept.

- The view radius is the base over `map_zoom`; it is what the map's half width shows. The mark that must stay in view is
  held 10% inside the edge.
- Orientation: `minimap` rotating is heading-up (the map turns under an upright arrow); fixed keeps north up.
  Off hides both placements for that context.
- A mode change blends the old mode's overlay into the new one's over `Motion::map_mode` (300 ms, eased): the shape
  and the scale glide. Between the corner and the screen the old one fades out before the new one fades in. A zoom step glides on a critically damped spring settling in
  `Motion::map_zoom` (250 ms).
- Motion reduction: the shape, the scale and the zoom take the new value at once and the overlay fades back in over
  150 ms. This stands for the spec's crossfade: the old view is not drawn under the new one.

## 5. Layers and marks

Back to front, depths far behind the HUD's other elements (`DEFAULT_Z` is 1): the ground (61), the picture or the roads
(60), route (59), the panel's outline (58.6), marks (58), the
player's arrow (57). Line widths are in HUD units times the HUD scale, the same on screen at every zoom.

- **Route:** `HudState::route.path`, `guide`, 3.6 units, the stretch ahead of the car at the roads' opacity plus 0.4.
- **Race route:** `HudState::race_route` (section 3), `guide`, 3.6 units, under the GPS route. The stretch ahead of
  the player is at the route's alpha and the stretch already driven this lap at half of it; without the player's
  place on the route (no `race_info.remaining_m`) the whole lap is bright. Centered and Expanded both draw it.
- **Race:** the next gate (`race_info.next_gate`) as a nav ring held inside the map's edge when out of view; the
  checkpoint and racer blips use the package icons or fall back to dots. A speed-trap race
  replaces the nav ring with the nearest eight remaining camera icons. Use the package's
  race and free-roam camera variants and pin them to the ellipse with the minimap fade
  measured along each ray (`hud-minimap.md` section 7).
- **Places:** the discovered `HudState::markers`: race starts (accent diamond), safe houses (success square), shops
  and car lots (text dot). The route's end is a nav diamond, held in view like the next gate.
- **Police**, by the fair-knowledge rules, from `HudState::police_intel` only (the cop blips are never read): sighted
  cops as solid danger dots; the helicopter only while it has the player in sight; the police's last-known place as a
  hollow danger ring in Search and Cooldown only, fading from 0.8 to 0 over 20 s of age; roadblocks only once
  dispatch has reported them.
- **Colours are the active theme's tokens** (`theme.line`, `line_minor`, `line_faint`, `guide`, `success`, `caution`,
  `danger`, `info`, `primary`, `secondary`, `scrim`, `overlay`), read with `Tokens::colour_in` (the neutral default when a
  skin lacks the key); no colour is fixed in `map/` or `full_map/` (a test scans the sources). `UiThemes::refresh_skin`
  passes the theme's roles through `custom/tokens/roles.rs`, so the colour-vision palette and high contrast apply on
  top. Main and side roads lie on a dark under-stroke (`overlay`) 1.8 units wider, full with high contrast.
- **Ground** (`map/backdrop.rs`): `Parts::panel_at` with a slash and a fine outline in the corner; a soft light of the
  theme's `scrim` on the screen, with high contrast only.

## 6. Keys

`MapMode` (U) cycles off, compact, centered, expanded, then off. `MapExpand` (T) opens Expanded and goes
back to the mode it was opened from (Centered when Expanded was reached by the cycle). `MapZoomIn` / `MapZoomOut`
(I, K) multiply or divide `map_zoom` by 1.25 within 0.5 to 2. `MapOrientation` (O) flips `minimap` between
fixed and rotating (off becomes rotating). `ToggleHud` (F1) flips the `hud` setting. Tab and D-pad right are the phone's
inbox, as in the original ([fe-package-footer.md](fe-package-footer.md) section 4); map mode had Tab and orientation D-pad
right until 2026-11-19.

- The design page leaves Expanded out of the `MapMode` cycle; the PR 7b brief puts it in, so the pad (which has no
  `MapExpand` default) can reach it. The code follows the brief.
- **Persistence: session only.** The keys change the live `Settings`, like the console's `set`; nothing is written to
  the config file. The saved values stay those of `[custom_hud]`, `minimap` and `hud`.
- The keys work while the scene shows a HUD and never while a menu or the console has the input. No default shares
  an input with a driving action (`input/map_bindings_tests.rs`).

## 7. Performance

Frame time with the map on against off, measured with the existing bench, `--muted`, while driving: **perf: to be
measured.** The cost to watch is the stroke count: one quad per road piece in view (plus the fade band's pieces), a
few hundred roads in the Centered view, more in Expanded.

| Case | p50 | p99 |
|---|---|---|
| Custom, map `off` | to be measured | to be measured |
| Custom, map `centered` | to be measured | to be measured |
| Custom, map `expanded` | to be measured | to be measured |

## 8. The full-screen world map (PR 11c)

The Custom theme's full-screen world map (`ui/theme/custom/full_map/`, described in `ui-themes-custom.md` section 11)
draws the game's own art, as the Remastered map does, with this map's pieces for the route and the cursor:

- **Picture and icons** (`full_map/art.rs`): the world-map picture of the stage (or the race's own) and the icon textures
  of `frontend/world_map/control.rs` (`icon_name`, `blip_rgba`, `LiveBlip::icon`), placed from the blips' picture
  coordinates through the frontend's camera. No road is stroked.
- **Projection (route only):** a north-up `MapView` built from the city's calibration and the frontend's camera, its
  centre the screen's centre; a rectangle clip of the window with no soft edge.
- **Route and cursor:** `route_lines` for the GPS route and `ring` for the focused place.

The earlier version drew the roads (`road_lines`), the marks (`draw_marks`, `mark_parts`) and the arrows (`arrow`) by hand;
that is gone from the full map, and the HUD map keeps those pieces unchanged.

**Backdrop.** `chrome::backdrop` draws the theme's `scrim` over the whole window (depth 70) and the theme's `overlay`
plate under the picture's square (depth 69.5), both at the open fade `FullMapMemory::open` (eased over `Motion::map_mode`,
reset when the map closes). This replaces the single `surface` ground at 0.92 of its alpha, which dimmed the scene by about
55% and did not tell the full map from the HUD's. The numbers are in [map.md](custom-hud/map.md) section 11.

## 9. The game's picture and icons

The corner draws the original's minimap as it is; the on-screen map draws a redrawn copy of its picture, and its marks
with the game's own icons. The road network drawn as lines is the
fallback until the picture is ready, or without one ([map.md](custom-hud/map.md) section 4a).

- **The corner** (`map/game.rs`). `Minimap` moves the game's tiles, icons and arrow on the HUD tree every frame under any look
  (`hud/minimap.rs`). `Minimap::face` says where that window lies: the picture, the car's place on the tree, the size of a
  HUD unit and the zoom (`hud::MapFace`, `CustomFeed::map_face`). The component draws the picture round the car and copies
  the icons' and the arrow's nodes (`FengSubtree`) from the tree to the face with one scale, so that placing, pinning at the
  edge, fading and flickering are the original's code. `COMPACT_BASE_M` is the range of the original's window.
- **Handover on the screen.** The other HUD looks show the tiles of the minimap file in use (`<stem>_CHOP<n>`), a mod's or the joined
  pictures of two cities included. `hud/map_ink` reads the same tiles on a worker thread and registers a redrawn copy of
  each: a light grey, so that the player's arrow and the route stand out on it, with the roads' strength as alpha.
  `HudState::map_picture` holds their keys and the calibration, under the Custom style only and from the first time the on-screen map is asked for;
  `None` until they are ready. The stage's file is used in a race as well.
- **In the corner** (`map/picture.rs`, `on_panel`) each tile the panel reaches is one image with `UiNode::clip` set to the
  panel's `Leaning`; the presenter cuts the turned quad along it (`ui/present/blackbox/cut.rs`), so the edge is exact at
  every heading.
- **On the screen** (`on_screen`) the picture is drawn in blocks, and the ones the soft edge crosses in cells tinted by
  the fade at their middle.
- **Icons.** `map/icons.rs` finds the object by its name hash in the frame's HUD tree (`FrameCell`, the source the
  Original minimap reads) and takes its texture, its size on the HUD and its colour. `draw.rs` places it at the mark's
  projected place, turned to the mark's heading when the HUD state has one (the racers); an icon that is missing draws
  the shape. A mod theme that declares tokens draws the picture and the shapes: it has no frame cell.
- **Cost.** At most a handful of quads for the panel; about a thousand for the on-screen map.
