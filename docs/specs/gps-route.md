# GPS route in the drive

The GPS sets a route from the car to a point on the road. The route is followed by the road navigator
(`libs/blackbox-roads/src/gps.rs`, the path search in `path.rs`), drawn as the original's direction arrow in front of the camera, and shown as a
blip on the minimap. Provenance of the algorithm: [ai-pathfinder.md](ai-pathfinder.md) section 7 (**[decomp]**), and
[world-map-ghidra.md](../provenance/world-map-ghidra.md) for the map side.

## Where it is set

| Source | How | Code |
|---|---|---|
| World map | M, click or Enter on a blip, then **Yes** on "Activate GPS?". The route goes to the blip's position. | `frontend/world_map/control.rs` (`ask_gps`), `Command::SetWaypoint` in `frontend/flow.rs` |
| Console | `gps <x> <y>` (render-space x, y as the map shows them); `gps off` clears | `scenes/world/commands.rs` |
| Mods | `Scene::set_waypoint(Some([x, y]))` (the trait method; the mod bridge does not expose it yet) | `viewer/mod.rs`, `scenes/world/scene.rs` |
| Drive to the first safe house | The drive's `cellusage` timer (`NavigatePlayerTo(target, MiniMapItem, 2000, true)`, [story-flow.md](story-flow.md) 2.5): the route goes to the activity's `gpstarget` box with a largest deviation of 2000 m | `scenes/world/career/drive_to_target.rs`, `WorldScene::route_to_within` |

The target keeps the car's height; the route search puts it on the nearest road segment. A point with no road, or with
no way to it, sets no route: the console says so, and the map closes on Yes without a route (no message yet).

## Behaviour

- **Engage.** The navigator is placed on the car's lane (centre lane), and the path to the target is searched with the
  GPS path type (`PathType::Gps`): one-way and barrier segments are not used. The route is tracking.
- **Every frame.** The navigator is re-placed on the car. If the car is on the route, the route is **tracking**. If not,
  it is **searching**: the navigator is placed on the route's point closest to the car. The deviation is the distance
  from the car to the arrow's look-ahead point; above `MAX_DEVIATION` (200 m) the route is **lost** and cleared.
- **Look-ahead.** `clamp(speed Ã— 3 s, 20 m, 80 m)`, the speed being the velocity's part along the route, moved towards at 10 m/s. The arrow points at the navigator, advanced
  by the look-ahead along the route. The advance is walked on a copy of the navigator: a path navigator retires the
  route's segments it walks past, and walking the car's own navigator ate the route ahead of the car each frame, so the
  car fell off its route, was snapped onto what was left, and within seconds the arrow pointed straight at the target
  (fixed 2026-11-18; `gps_sample` traces before and after). While tracking, the segments behind the car are dropped, so
  the route (and the HUD's next turn) starts at the car's segment.
- **Finished.** Within 30 m of the target the route is finished and cleared.
- **Arrow [verified].** The game's own `MARKER_DIRECTION_AID` model (`GLOBAL/InGameA.bun`) at a fifth of its size, drawn by
  `Gps::Render` (`0x0041A7D0`; every number below is a constant of that function):
  - *Place.* Fixed to the camera. With `h` half the native camera's finalized angle (before widescreen projection,
    halved again in split screen) and `s = 2 cos h`, it lies `s sin(h/2)` up and `s cos(h/2) d` ahead, in the middle from side to side.
    `d` is 1.5 while the rear-view mirror is on in the single picture and 1 otherwise. The size on screen so stays about the
    same when the field of view widens.
  - *Direction.* Flat in the world. It points from its own place to the look-ahead point, moved one second of the camera's
    speed further along the route's direction there. The first drawn frame points there at once; after that it turns
    the short way at 0.125 to 1 turns a second, linear in the angle left (0 to half a turn), and stops exactly on it.
  - *Pulse.* While searching, the size swings by a tenth, 1.5 to 3.5 times a second by the deviation (0 to 1). Once
    tracking, the running pulse goes back to its start at 1.5 a second. It does not bob.
  - *When.* In every driving camera, the bumper and hood views included; not in cut scenes, moment cameras or the pause menu.
    Turn and pulse run in real time.
  - The model is stored in physics axes: its point runs along -z, its thin axis is y (the installed model: thin along y,
    0.31 m; symmetric across x, 2.2 m; along z from the point at -1.78 m to the shaft's end at 1.24 m).
  - **[verified]** In a PC free-roam drive with GPS active the arrow vanished while the pause menu was open
    and returned on resume. The target stayed set for all three paused samples. The menu hides the guidance
    for every seat without clearing its route or restarting its turn animation.
  - **[verified]** Under daylight the original's underside has a stable dark gold face even by the car's lit
    tail lamps. Its wide face, bevel and side use the same texture with three vertex brightnesses.
    **[verified]** The PC arrow is a [World](world-material-routing.md) group (effect 0). Its draw
    supplies no separate lighting rig. The time-of-day ambient multiplies the authored vertex colour.
    Sunlight adds a directional contribution independent of that colour, before the texture multiply.
    The shader setup normalizes the light direction in model space. On this uniformly scaled marker
    that cancels both the model scale and its animated pulse while preserving authored normal lengths.
    **[ours]** Use the World vertex terms alone on the marker. Exclude scenery occlusion, projected
    shadows, weather enhancements to surface materials and local lamps, including the car's brake lights.
    The scene's post-processing still affects it. See [provenance](../provenance/world-material-routing.md).
  - **[verified]** At rest in a Punto outside the safe house the original camera reported 77.98Â°.
    The widescreen projection of that view gives an optical vertical FOV of about 67.27Â°. Inferring the
    native angle from this vertical angle and 4:3 gives about 83Â°, moving the marker too high.
    **[ours]** Use the finalized angle of the presented camera sample for original car views. Keep the
    4:3 conversion for custom cameras and the second player, which lack that sample. Camera movement
    between drawn frames drives the forward aim. The first frame uses car speed until there are two samples.
- **Minimap.** The icon of the place the route leads to gets the package's pulsing `GPS_GLOW` under it and stays on the
  rim however far it is, while the route is set ([hud-minimap.md](hud-minimap.md) section 7).
- **Trace.** An unattended career run records the route as it is set, its end and once a second the arrow against the
  route (`gps_route`, `gps_end`, `gps_sample` in [testing.md](../testing.md)).

## Verified in the executable (Ghidra, `speed.exe`)

- `0x0051FA10` sets the GPS target `DAT_0091CA4C` and sets bit `0x80` on the target's byte `+2`; `0x0051FA30` clears
  both. The map's GPS routine `0x0055B0C0` calls the setter (**[verified]**).
- The strings `MARKER_DIRECTION_AID`, `ShowGPS`, `EGPSFinished` and `EGPSLost` are in the executable.

## Not from the original, or not verified

- An end of the route that no place's icon marks (a point set by a command or a mod) shows the race **checkpoint** icon
  (`MMICON_CHECKPOINT`) above the glow.
- "GPS finished" and "GPS lost" are logged, not shown on the HUD.
- The target height is the car's height, not a surveyed road height.
- The look-ahead, arrival and deviation numbers are the pathfinder spec's **[decomp]** constants.

## GPS guidance **[ours]**

F8 → Effects → World and Custom → HUD → Map share the profile preference
`[navigation].gps_guidance`. Arrow (`arrow`) is the default. Road trail
(`road-trail`) draws only the ice-blue route. Both (`both`) adds the arrow.
Off (`off`) hides the two driving cues. Every choice keeps the destination
and the map route. Split views retain per-player arrows for enabled guidance
because a shared surface cannot show two different paths. Only an active
GPS route in a driving view can draw guidance.

- Read the two endpoint profiles in the direction of travel. Use the innermost forward traffic lane.
  On roads without traffic lanes use an explicit road or drivable strip on that side. Skip sections
  without a suitable lane. Share the endpoint and tangent of consecutive curves so the light flows
  through changes of lane count without a sideways step.
- Sample the existing GPS path in travel order in three dimensions. Keep distance
  along the curve stable as passed segments leave the route. Draw only the next
  155 m. Fade in beyond the car and out beyond 87 m. A soft pulse moves forward
  at 6 m/s. Turn markers use the bend ahead and do not depend on distinguishing hues.
- The drivable collision surface must be within 1.65 m of the path height. Leave
  a gap on a miss or a large jump. Use the existing depth-tested surface pass.
- A sustained search fades the cue before trying a new route to the same point.
  The original arrow mode keeps the game's ordinary route loss behaviour.
- The core stays the same width on straights and turns at a given distance.
  Larger chevrons precede turns. Use direct sunlight as an estimate of bright pavement.
  Raise the contrast on exposed straights while leaving night and sheltered roads unchanged.
  Fade over the last 16 m before an unavailable lane and fade in when a lane returns.
  The minimap still reads the GPS route as before.

## Open items

- Mod API: `map.set_waypoint` / `map.clear_waypoint` in [modding/api-world.md](../modding/api-world.md) are not bound.
- Route drawn on the minimap (only the target blip is shown).
