# The World panel: weather, camera, places, traffic, police, cars and testing

**F5** opens it. The frame, the keys, the controller and the overlays are in [devtools.md](devtools.md).

| Page | What is on it |
|---|---|
| **Weather** | the hour, the clouds, the rain and the wet of the road, for this session; how the sky and the night look is in Graphics, Sky |
| **Camera** | free camera, pause, the driving camera and how the chase camera follows, the keys for a picture |
| **Places** | go to the GPS destination, a map position or a kept place; keep places and views |
| **Traffic** | traffic on or off, how much of it, how far away it comes and goes, traffic lights; without a world too |
| **Police** | police on or off, the heat and its lock, start and end a pursuit, a roadblock, a helicopter or a 911 call at once; the share of patrols and what a pursuit allows |
| **Spawn** | any car of the install put on the road ahead, parked or driving, in its own colours or another; stop, let go or remove the ones that are there |
| **Testing** | endless nitrous and Speedbreaker, repair, damage, the physics rate, everything back to normal, named sets |
| **Overlays** | the performance overlay, the shot line, the car readout, and the size of the panels |

## Camera

- Auto-center, delay and return speed affect the two remake chase cameras.
- Distance, height, vertical FOV and speed zoom are independent preferences.
- Original camera modes retain their installed behavior. They are labelled separately
  from the remake chase cameras; original extra views remain directly selectable.
- Freecam detaches from the current view and preserves its FOV. Returning through F5
  or the normal freecam shortcut keeps the car where it was.
- Home centers the remake chase and releases a camera bookmark. F5 offers alternate keys.
- F4 hides the complete composed UI. F5 restores it. An alternate key is selectable. The shot line can stay.
- Pause stops simulation while freecam and the remake chase orbit remain usable.
- By default the game also pauses while any developer panel is open, so a screenshot or a toggle is not
  interrupted; *Pause under panels* on the Camera page turns it off. Multiplayer never
  pauses for it.
- A camera bookmark saves position, orientation and FOV in world or car-relative space.
  A car-relative view follows the car's position and heading.
- Normal F6 car swaps keep the driving camera following the new car. They never pin a view.
- With an explicitly selected bookmark or freecam, F6 can keep the new car at the last
  supported road position for screenshot comparisons. Bookmarks and freecam stay selected;
  Home returns to the driving camera.

## World and testing

Physics update rate defaults to **60 Hz (original)**. **144 Hz (comparison)** is
an optional offline comparison mode that changes numerical handling. Rendering
FPS has its own independent limit; neither physics choice caps rendering FPS.
The choice saves as `physics_rate_hz = 60` or `144` in `config.toml` and in alias
settings. CLI `--physics-rate-hz 60|144` and environment `NFSMW_PHYSICS_RATE_HZ`
can override it. Multiplayer always uses 60 Hz regardless of the local choice.

Bike steering defaults to **arcade**: a modification made for this game that leans a bike quickly from side to side at any speed and
holds a full-stick turn at about 1.6 g, so bikes keep to the road's bends ([the spec](specs/ride6-arcade-steering.md)). `reference`
gives the RIDE 6 behaviour of the bikes' data back. It saves as `bike_steering = "arcade"` or `"reference"` in `config.toml` and in alias
settings; `NFSMW_BIKE_STEERING` and the console command `set bike_steering reference` override it. It is part of the bike's tyres and
controller, so it reaches the bike loaded next (pick another bike or restart); there is no menu row. With `arcade` a bike also jumps and rides
loose ground better ([jumps](specs/ride6-bike-jumps.md), [rough ground](specs/ride6-bike-rough-ground.md)); `reference` has none of that either.

Air control (Options > Gameplay > Experimental > Air Control, `air_control = true`, `NFSMW_AIR_CONTROL`, console `set air_control on`) is off by
default. On, the player's car or bike can be steered with no wheel on the ground: the stick or W, S, A, D (or the arrows) pitch and roll, Q and E or the
right stick spin, and the mouse pitches and spins, like the open-world games of the genre ([the spec](specs/air-control.md)).

Traffic off removes ambient civilians immediately and suppresses their automatic spawns.
It retains police, race opponents and the cars you put there, and does not change the amount set below it. Police off ends
pursuits without awarding an escape and bars patrol/reinforcement spawning.

The amount, the range, the traffic lights and the police numbers are settings: they are written to `config.toml` as soon as they change.

A car from **Spawn** comes even while an open panel holds the world still. A parked one stands exactly where it was asked for, or a little
further on when something is in its way, with the handbrake on; the traffic manager neither counts it nor takes it away, and it stays when
you go somewhere else. *Stop* and *Drive* act on every car put there, *Remove* on the last or on all. Police cars that drive belong to the
pursuit and are not among them. A colour paints the body as the paint shop does; a car with a fixed livery keeps its own.

Heat can be started/set and locked from 1 to 10. Page Up and Page Down step from the car's live heat (the chase's,
or the heat it carries), so a chase that climbed on its own never drops; outside a chase, after an escape too, the
car carries the new heat into the next chase, which may then go above the event's range as a testing start does. Unlimited NOS fills an installed system;
it does not add an upgrade. Unlimited Speedbreaker keeps its normal activation rules.
Refill, repair and recover-to-road are explicit actions.

Gameplay-changing controls are available in local single-player career and free roam.
Override settings remain session-only, while normal career progress and rewards still save.
Multiplayer and co-op testing overrides are rejected. Teleport is barred during a race.

Teleport accepts map coordinates, a GPS destination, or a saved location/heading. It uses
normal road placement and stops the car. Return restores the previous teleport location.
Clear restores the environment
that existed before the F5 override and removes testing overrides.

## Persistence

Camera preferences, locations and bookmarks merge into `[extra_options]` in the active
per-user `config.toml`. Unrelated settings survive. Malformed files are left unchanged
and an error is shown. Isolated builds honor `BLACKBOX_PROFILE_DIR`.
Reload preferences reads the file explicitly; there is no file watcher.

Testing overrides, pause, freecam, hidden UI and selected bookmarks are session-only.
Named testing profiles are stored in `testing-presets.toml` beside the config. Saving
one does not make it active on startup. Profiles cover traffic, police, heat, charge
and pause controls. They leave the weather as it is.

The console shares this state: `extra camera` / `extra testing` lists values;
`extra camera auto_center off` saves a preference, while
`extra testing traffic_off on` applies a session override. Unknown keys and
invalid values are rejected. `extra clear` restores the normal testing state.

## Spark variants from mods

The collision sparks and the restored (Xenon) sparks have the same kind of mod variant as the nitrous and the tire smoke: a
**Collision spark variant** and a **Restored spark variant (sparks only)** row in the Gameplay options, shown only when a mod adds
a value (the 2012 content mod adds **NFS Most Wanted 2012**). They are not Extra options and are saved as
`option_collision_spark_variant` and `option_xenon_spark_variant` under `[mod_values.nfsmw]`. The `[xenon_effects]` tuning of
[vehicle-effects.md](vehicle-effects.md#tuning-config-file-only) still applies to the restored variant (`spark_intensity`,
`max_sparks`); the wind contrail and speed streaks are not part of any variant. See
[effect-variants-sparks-xenon.md](modding/effect-variants-sparks-xenon.md).

## Experimental rows in the options menus

The Gameplay and Video option pages list the rewrite's experimental rows under an **Experimental** title, and the rider rows
under **RIDE 6**; which rows are experimental, and why, is in [specs/menu-sections.md](specs/menu-sections.md) section 5. The F5
panel and the F8 graphics panel are not changed by it.
