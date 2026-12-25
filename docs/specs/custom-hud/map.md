# Custom HUD: the map

The game's own map, redrawn in the theme's colours: in a round face in the bottom-left corner, or as a faded overlay
over the upper middle of the view, with the route in the guide colour. A mod's map and the joined map of two cities show
as they are, since the picture is what the other HUDs show too. The marks are the game's own icons. Code: `crates/nfsmw/src/ui/theme/custom/map/`, notes in
[../custom-hud-map-impl.md](../custom-hud-map-impl.md). Index: [README.md](README.md).

## 1. Modes

`[custom_hud] map_mode = off | compact | centered | expanded`, default **`compact`** (the owner's decision,
[ADR 0013](../../decisions/0013-custom-hud.md), amendment of 2026-12-24). Changes apply on the next frame, with no restart.

| Mode | In the options | What is drawn |
|---|---|---|
| `off` | Off | No map. Event feedback (notifications, world markers) still shows. |
| `compact` | Minimap | A round map in the bottom-left corner, much more opaque than `map_opacity`: it is read at a glance, by day and by night. |
| `centered` | On-screen map | The map over the road ahead at `map_opacity`, fading out at the edge. The name is kept so that existing configs and the console keep working. |
| `expanded` | Large map | The same, wider and brighter, with the paths and the stretch of the route already driven. Opened on demand. |

**Turn cue** (top left, `map/cue.rs`; an extra, `free_roam_extras`): with a GPS route, the next turn's arrow and its distance, in every mode. The
distance is rounded to 10 m (metric) or 50 ft below 1000 ft and 0.1 mi above (imperial), following `speed_units`.

**Expanded** is the on-demand view. The `MapExpand` action toggles it and returns to the previous mode; `MapMode`
from Expanded also returns to the previous mode. `expanded` is also a value of `map_mode`, so a config can start with
it; the way back is then `centered` ([settings.md](settings.md)). Its road opacity is
`max(map_opacity, min(map_opacity + 0.25, 0.85))`.

## 2. Geometry and placement

| Mode | Half width × half height, of the box's height | Metres its half width shows at zoom 1 |
|---|---|---|
| `compact` | 0.111 × 0.111 | 330 |
| `centered` | 0.44 × 0.235 | 860 |
| `expanded` | 0.60 × 0.30 | 1700 |

- **Placement.** The on-screen map starts at the safe area's top, centred across. The minimap sits in the bottom-left
  corner of the safe area, with the ring of the gauge in the other corner round it. `map/place.rs` **[ours]**.
- **The edge** is soft on the screen, over 42% of the smaller half size, where the route keeps its strength closer to the
  edge than the roads do. The minimap's edge is sharp: the picture, the lines and the marks are cut along the circle.
- **Beside it.** The on-screen map's width is held back so that it clears the top-left and top-right columns (178 units
  each at scale 1), down to a half width of 90 units.
- **The car** is in the middle with north up. With the heading up it sits low, so most of the map is what lies ahead.
- Nothing makes room for the on-screen map: it is see-through, and the calls and cards draw over it.
- `[custom_hud] map_zoom` is 0.5 to 2.0, default 1.0. The overlay never captures input and never moves the camera.

## 3. Orientation

The orientation **reuses the existing `minimap` setting** (`MinimapMode`, `settings/minimap.rs`), so there is one
orientation switch for every HUD look:

| `minimap` | Custom map |
|---|---|
| `fixed` (default) | north-up; the player arrow turns |
| `rotating` | heading-up; the map turns under a fixed arrow |
| `off` | north-up (the map's visibility is `map_mode` alone) |

The `MapOrientation` action flips `minimap` between `fixed` and `rotating`; from `off` it sets `rotating`. The change
is the same setting Original and Remastered read, saved through the existing write path. **[ours]**

## 4. Layers

Back to front, all fading out at the map's edge:

1. **The ground** (section 4b).
2. **The map picture** (section 4a), at `map_opacity`. Until it is ready, and in an install without one, the road network is
   drawn as lines: main roads 1.5 units wide, side roads 0.9, paths 0.7 (Expanded only), each with a dark under-stroke.
3. **Routes:** the GPS route and the race route in the theme's `guide`, thicker than the roads and brighter, over a dark
   under-stroke; the stretch already driven at half alpha.
4. **Places:** checkpoints (the next one emphasised), discovered events, safe houses and shops from the existing blip
   data (`HudState::blips`, `hud/blip_style.rs`), drawn as the game's own icons (section 4a).
5. **Pursuit intel** under the fair-knowledge rules ([fair-knowledge.md](fair-knowledge.md)): sighted cops and the
   helicopter as solid marks, last-known positions as hollow marks fading with their age.
6. **The player's arrowhead**, at full HUD opacity, always on top.

### 4a. The picture and the icons

- **The picture.** `hud::MapPicture` holds the texture keys of the map's tiles and its calibration
  ([../../formats/minimap.md](../../formats/minimap.md)). The tiles are copies the HUD redraws once on a worker thread
  (`hud/map_ink`): the roads' strength becomes the alpha of a light grey texture and the blurred land behind them is held
  back, so the theme's tints give the colours. The race's own tiles are not used: they show less of the city, and the
  route is drawn separately. At the soft edge of the on-screen map the picture is cut into cells tinted by the fade at
  their middle; in the round face the presenter cuts it along the circle.
- **The icons.** The marks use the textures of the HUD package's own objects, found in the frame's HUD tree by name:
  `MMICON_CHECKPOINT` (the checkpoints and the route's end, in the route's colour), `MMICON_AIRACER_<n>` (a racer, turned
  to its heading), `MMICON_<TYPE>_0` (a discovered race start, by its type), `SHOP_0` and `CAR_LOT_0` (the theme's accent
  and `info` where the object is plain white), `SAFEHOUSEINDICATOR_0` (`success`), `MMICON_COPCAR_0` (a sighted cop, with
  the light bar cycling `info`, the minor line tone, `danger`, the minor tone, held on `info` with motion reduction) and
  the helicopter's group. A kind with no icon of the game's (the last-known place, a roadblock) or a package without the
  object draws a shape instead.

Line widths are in HUD units, so they are the same apparent thickness at every resolution.

### 4b. The ground

The minimap lies on a soft shade that fades out past its ring, as the gauge does (`custom/dial.rs`). The ring is the
heat's: the car's heat fills it, and while cops are near its edge takes their light, red and blue in turn, as the original's
minimap does (steady with motion reduction). On the screen the
map has no ground, apart from a soft light of the theme's `scrim` with high contrast. The countdown and the escape card stand
over the on-screen map, which steps back to a fifth of itself for them. The full-screen map (section 11) has a much
stronger backdrop; the two must not be mistaken for each other.

### 4c. Colours

No colour of the map is fixed: every stroke, shape and tint reads the active theme's tokens (the skin keys `theme.*`,
[../ui-themes-tokens.md](../ui-themes-tokens.md)), with the neutral default when a skin lacks one.

| Part | Token |
|---|---|
| Picture tint, main roads, the cross of the free cursor | `line` |
| Side roads, racers, the second car's arrow | `line_minor` |
| Paths (Expanded) | `line_faint` |
| The roads' under-stroke, the arrow's dark edge | `overlay` |
| GPS and race route, checkpoints, the route's end, the turn cue | `guide` |
| Player arrow, shop dot | `primary` / `line` |
| Race start | `secondary` |
| Safe house | `success` |
| Speed trap, roadblock | `caution` |
| Cops, helicopter, last-known place | `danger` |
| Car lot, the light bar's other flash | `info` |
| The ground, full-map scrim | `scrim` |
| Full-map plate under the picture | `overlay` |

How the player's settings sit on top of the theme (`custom/tokens/roles.rs`): a **colour-vision palette** replaces the
meaning roles (`guide`, `success`, `caution`, `danger`) with the palette's hues whatever the theme says, so the colours
the palette keeps apart stay apart; **high contrast** turns the linework white on near-black, darkens the scrim and the
overlay and brightens every meaning hue (the table's tuned hues for the built-in one, the theme's own hue moved a quarter
towards white otherwise). State is never told by colour alone: every mark has its own icon or shape, and the legend names
them. The built-in palettes (Bevy and Remastered `ui_theme`) declare the roles with the Custom brief's colours, so the
default look is unchanged; the Remastered palette's guide is its gold.

## 5. Road data and caching

`custom/map/roads.rs` builds the drawable roads from the game's road network (`blackbox_roads::RoadNetwork`):

- **Simplification.** Each segment becomes a 2D polyline: a straight segment is its two ends; a curved one
  (`segment::flags::CURVED`) is sampled with `blackbox_roads::curve` until the chord error is below 1.5 m, then thinned
  with Douglas-Peucker at the same tolerance. Done once per network load.
- **Classes.** `shortcut` where the network flags one (`SHORTCUT`, set at run time by race setup); otherwise no
  shortcut class exists. Main against side road is chosen from the road's lanes (`blackbox_roads` `lane` and `road`)
  in PR 7b; the exact rule is written here then. **[unconfirmed]**
- **Culling grid.** A uniform grid of 128 m cells over the network; each cell lists the polylines crossing it.
- **The local set** is the polylines of the cells under the view circle (radius plus a 25% margin). It is rebuilt only
  when the car has moved more than 25% of the view radius from the set's centre, or the zoom has changed by more than
  10%. It is cached between frames, never rebuilt every frame.
- **Per frame** the map only transforms the cached local set (translate, rotate in heading-up) and builds the
  `Polyline` quads. The route and the marks are rebuilt from the frame's state because they change.

## 6. The `Polyline` component (PR 7a)

Engine-generic, in `libs/blackbox-ui/src/components/polyline.rs`, with no game names:

- Input: points in layout units, a width, a colour, a join (mitre with a mitre limit, or bevel), an optional dash
  pattern, and a clip (circle, ellipse or rectangle) with a soft-edge width.
- Output: one image quad per segment, rotated to the segment, plus a join quad or triangle at each corner. The width is
  constant in screen units. Segments outside the clip are dropped; segments in the soft edge get their alpha scaled by
  the distance to the clip edge.
- Unit tests: quad corners for a straight, an L and a zigzag line; mitre limit falling back to bevel; clip drop and
  edge fade.

## 7. Motion

Zoom steps glide on a critically damped spring (`map_zoom`, 250 ms); a mode change glides shape and scale over `map_mode`
(300 ms), and a change of place fades the map out and in again.
Heading-up rotation follows the car's heading with no extra smoothing. Motion reduction turns zoom and mode changes
into 150 ms crossfades ([visual-identity.md](visual-identity.md) section 7).

## 8. Input actions

New actions (PR 7b) in `input/action.rs`, appended to `Action::ALL`, with names for the `[bindings]` table:

| Action | Config name | Keyboard default | Pad default | Effect |
|---|---|---|---|---|
| `MapMode` | `map_mode` | Tab | D-pad Down | cycle Off, Compact, Centered (Expanded is not in the cycle) |
| `MapExpand` | `map_expand` | T | none | toggle Expanded and back |
| `MapZoomIn` | `map_zoom_in` | I | none | `map_zoom` × 1.25, up to 2.0 |
| `MapZoomOut` | `map_zoom_out` | K | none | `map_zoom` ÷ 1.25, down to 0.5 |
| `MapOrientation` | `map_orientation` | O | D-pad Right | flip `minimap` fixed / rotating |
| `ToggleHud` | `toggle_hud` | F1 | none | hide or show the whole Custom HUD for the session |

Rules:

- **Never driving inputs.** The actions sit in the driving context but are read as button presses on their own; no
  driving action reads them, so opening the map never accelerates, brakes or steers. They are ignored while a menu or
  the console captures input (the existing `capture_menu` / `capture_ui` gating).
- **Free defaults.** In the driving layout the keys Tab, T, I, K, O and F1 and the pad's D-pad Down and D-pad Right are
  unbound today (`input/bindings.rs`: D-pad Up is Interact, D-pad Left the world map). D-pad Down is also the free
  camera's zoom and a menu direction, which are read in other contexts. A test in PR 7b checks that no default of a new
  action collides with a driving action.
- **Remappable** through `[bindings]` and the controls screen; the controls list shows them, and prompts use the live
  binding (`ui/prompts.rs`).
- **Persistence.** Zoom and mode changes made with the keys change the live `Settings.hud_options` for the run, like
  the console's `set custom_hud.*`. Whether they are also written to the config is decided in PR 7b. **[unconfirmed]**
- `ToggleHud` is a session toggle, not saved: a HUD hidden by mistake comes back on the next start.

## 9. Performance

Frame time with the map on against off, measured with the existing bench, `--muted`, while driving: **to be measured**
in PR 7b and recorded here.

| Case | p50 | p99 |
|---|---|---|
| Custom, map `off` | to be measured | to be measured |
| Custom, map `centered` | to be measured | to be measured |
| Custom, map `expanded` | to be measured | to be measured |

## 10. Tests (PR 7b)

- Mode cycling and Expanded's return to the previous mode.
- Orientation from each `minimap` value; the action's flip.
- The local-set rebuild threshold (movement and zoom) and that an unchanged frame does not rebuild.
- Default bindings collide with no driving action.
- Fair knowledge on the map: no cop mark without a sighting ([fair-knowledge.md](fair-knowledge.md)).
- Placement (`map/place_tests.rs`): the on-screen map at the safe area's top and clear of the top columns, the minimap in
  the bottom-left corner with the room it clears over itself, on 4:3, 16:9, 21:9 and 32:9 and at several HUD scales.
- Colours (`map/theme_tests.rs`, `custom/tokens/roles.rs`, `ui/theme/tests.rs`): the map's sources hold no fixed colour (a
  scan), a theme's tokens reach the roads, the route and the arrow, a theme with no roles gets derived ones, the
  colour-vision palette and high contrast adjust them, and a mod theme gets a complete set.

## 11. The full-screen map's backdrop

Pressing the map key opens the full-screen world map (`custom/full_map`, [menus.md](menus.md) section 3). It must read as
another layer from the HUD map, so it dims the whole scene and holds the map on a strong plate:

- the theme's **`scrim`** over the whole window (the built-in palettes: graphite at 66% alpha; high contrast: black at
  80%), which dims the frozen world everywhere, including beside the map's picture on a wide window;
- the theme's **`overlay`** plate (graphite at 91%; high contrast: black at 96%) under the picture, the screen-high square
  the map is fitted to. Over the picture the two add up to 97%.

Both fade in together over `Motion::map_mode` (0.30 s, eased; 0.15 s with motion reduction) from the frame the map opens,
and start from nothing again each time it opens. The HUD map's ground is 4% of the scrim's alpha
on the screen and fills no more than the corner under the minimap, so the two never look alike.
The full map's picture is the game's world map and its blips, cars and checkpoint are the game's icon textures
(`full_map/art.rs`); the picture's tint and veil, the route and the second player's car use the same tokens as the HUD map
(section 4c). `full_map/chrome.rs` `backdrop`, tested in `full_map/backdrop_tests.rs`.
