# Modding

Native plugin mods for the Rust rewrite of NFS: Most Wanted and, later, other Black Box games. The decision and
its reasons are in [ADR 0005](../decisions/0005-native-mod-plugins.md). This folder is the catalogue of what a
mod can do.

Status: **partly built**. `bb.commands`, `bb.input`, `bb.time`, `bb.map` and `bb.menus` work in NFS:MW, and so does
`nfsmw.pursuit` (heat, the chase, busted, the `nfsmw.*` events, and the cop tables: a wave a mod sets applies to the next
chase). The game interaction interfaces are partly built: `bb.vehicles` (the player's car: state, teleport, repair),
`bb.hud` (a centred message), `bb.camera` (read and the gameplay views) and `bb.world` (track, district, rain, traffic)
work; `bb.audio` is offered but every play is unsupported until sound names are looked up; traffic spawn at a point is
unsupported. `bb.config` 1.0 gives a mod its settings, merged from a file in its folder and its `[mods.<id>]` table in the game's config ([api-config.md](api-config.md)). `bb.settings` 1.0 adds options to the gameplay settings, or values to the game's own, and the game's "Nitrous variant" option takes a mod's variants ([api-settings.md](api-settings.md), [nitrous-variants.md](nitrous-variants.md)). `bb.ui` 1.0 registers named UI themes whose slots a mod redraws with panels, text and images; the registry
builds them, but the live game draws them only after the presenter wiring (see [api-ui.md](api-ui.md)). The status of each row is in [api-world.md](api-world.md#game-interaction). `nfsmw.career`
is offered with no state, so a mod can detect it; `nfsmw.races` runs over the world's races. The four interior events (`INTERIOR_ENTERING`,
`INTERIOR_ENTERED`, `INTERIOR_EXITING`, `INTERIOR_EXITED`, ABI 14 to 17) are sent for a mod interior; the interior's key
in them is open until the world names it. Content mods also work: cars and music files declared in a mod's `cars/` folder and `[music]` table (see
[Using mods](#using-mods) and [api-content.md](api-content.md#cars)). The rest of the catalogue is design only: every
"Implemented in" cell names the game module that will implement the entry (a path that exists today) or says "new"
when the module is new.

## Files

| File | Covers |
|---|---|
| [api.md](api.md) | How to read the catalogue, shared types, lifecycle, events, commands, hotkeys and abilities, time of day |
| [api-world.md](api-world.md) | Map blips and the world map, menus, game interaction (vehicles, player, HUD, audio, camera, world) |
| [api-roads.md](api-roads.md) | Roads (`roads/`): which textures are roads, and the wear, stains and leaves each city has |
| [api-surfaces.md](api-surfaces.md) | Variation maps and decals (`surfaces/`): walls that differ from place to place, graffiti, posters and dirt |
| [api-config.md](api-config.md) | Configuration (`bb.config`): a mod's settings from its own file, from the game's main config, or both; the `config` key of `mod.toml`; the `[mods.<id>]` table; the merge rules |
| [light-kits.md](light-kits.md) | Player car light kits, colors, animation, pricing and placement |
| [api-settings.md](api-settings.md) | Settings (`bb.settings`): add an option to the gameplay settings or values to the game's own, the merge rules, when a list is hidden |
| [api-replace.md](api-replace.md) | Replace or add models and textures of the world by sets (`replace/<id>.toml`, `bb.content` 1.2): kinds and their options, fits, textures, conflicts, how to add a kind; world patches |
| [road-textures.md](road-textures.md) | The 2012 road, ground and sign textures as a replacement set of the 2005 world (`nfsmw-2012-content`): the table of which 2005 texture becomes what, how a picture is made from the 2012 install on demand, sizes, formats and cost |
| [effect-variants.md](effect-variants.md) | The "<kind> variant" options (nitrous, tire smoke, collision sparks, restored sparks): how a mod adds a value, `<KIND>/<ID>/profile.toml`, the tire smoke profile, and a checklist for adding a kind |
| [effect-variants-marks-rain.md](effect-variants-marks-rain.md) | The skid mark, rain splash and wet road variants (`SKIDMARKS/`, `RAINSPLASH/`, `WETROAD/` profiles) and the rain drops as a replacement set of the lens picture; the 2012 mod's values and what they are made from |
| [effect-variants-sparks-xenon.md](effect-variants-sparks-xenon.md) | The collision spark and restored (Xenon) spark variants: `SPARKS/<ID>/` and `XENON/<ID>/` profiles, the strength gates of impacts and scrapes, what the game keeps of its own (the restored variant is the sparks only: no contrail, no streaks) |
| [nitrous-variants.md](nitrous-variants.md) | The "Nitrous variant" option, a variant's `profile.toml` (sounds, flame tint, screen effects) and how a mod adds one |
| [sky-variants.md](sky-variants.md) | The `sky` kind of the replacement API: a profile of cloud domes (pictures of the cloud cover) for the hours and the weather, and a moon picture, drawn as the clouds of the Enhanced sky; the profile format and where it is in the game |
| [api-ui.md](api-ui.md) | UI themes (`bb.ui`): named themes, the slot numbers, the draw primitives, the SDK |
| [api-handling.md](api-handling.md) | Handling (`bb.handling`): hooks that replace how the player's tyres, suspension and controls work (the tyre hook here; [suspension](api-handling-suspension.md) and [controls](api-handling-controls.md) on their own pages), its wire layout, what the host guarantees and the mod must return, faults and the online refusal; the car in physical numbers (`bb.vehicles` 1.3 `spec`); writing your own handling mod |
| [api-traffic.md](api-traffic.md) | Traffic cars: `role = "traffic"` and the `[traffic]` table (class, weight, limit, speed, patterns), how the traffic manager picks them, the `traffic` console commands, `bb.traffic` |
| [api-content.md](api-content.md) | The VFS overlay, content registries (cars, cop waves, music, fonts, scenery, interiors), settings storage |
| [lean-content.md](lean-content.md) | Streaming and lazy files: how a mod that converts another game's files keeps its disk use and start-up small (`bb.content` 1.1), with the measured sizes of the 2012 import |
| [car-customization.md](car-customization.md) | What the auto shop does with a mod car (paints, rims, spoilers, vinyls), the `[customization]` table of a car manifest, and the files a mod's own car needs |
| [bikes.md](bikes.md) | Two-wheeled mod cars: `kind = "bike"` and the `[bike]` table (every number of the two-wheel dynamics in SI units, no defaults, the ranges), the two wheel solids, how a bike is driven (input mapping, no reverse, the fall), what is not done |
| [drive-script.md](drive-script.md) | `--drive-script` for offscreen runs: the segment syntax, the keys, and `fall=` (throw a bike's rider now: a repeatable crash for the rider's fall and get-up) |
| [car-stats.md](car-stats.md) | The `[stats]` table of a car manifest (mass, engine, gearbox, tyres, brakes, nitrous in SI units), the upgrade levels, the shop's bars |
| [car-sound.md](car-sound.md) | The `[engine_sound]` and `[car_sound]` tables of a car manifest: the car's own engine loops, the built-in engine, shifts, turbo, backfire and pops |
| [ride6-bike-upgrades.md](ride6-bike-upgrades.md) | RIDE 6 bikes: aftermarket exhausts, rims, brake discs and bar pads and the engine, chassis and brake upgrades through the vehicle components model: the data, the part packs shared by all bikes, the garage and shop binding, sizes, commands to see each |
| [ride6-road-equipment.md](ride6-road-equipment.md) | RIDE 6 bikes: the side mirrors and the homologation kit as solids of their own with one optional component slot (group `road`), 159 of 293 bikes, how to switch it | Built; checked offscreen on five bikes |
| [ride6-bike-dash.md](ride6-bike-dash.md) | RIDE 6 bikes: the instrument cluster's screen live: `RenderBackend::update_texture`, the `[bike.dash]` table, the painter and its cost, the `live_dash` setting | Built; checked offscreen |
| [ride6-bikes-disk.md](ride6-bikes-disk.md) | RIDE 6 bikes: what the conversion costs on disk and in time, what is duplicated, why streaming from the IoStore files is not built |
| [ride6-bikes-batch.md](ride6-bikes-batch.md) | Importing all 319 RIDE 6 bikes: the vehicles and their bindings, the car-id and name rule (27 characters, hash for long ids), `export_all.py`, `import-all`, `geometry`, `ids` and `remanifest`, `built.json`, the report with the 26 refused vehicles and the parts a bike lacks |
| [ride6-bikes-sound.md](ride6-bikes-sound.md) | The `sound` module of the RIDE 6 bikes mod: decoded recordings in, `CARS/<ID>/SOUND` files and `[engine_sound]` / `[car_sound]` tables out, the overrun-backfire table |
| [cop-cars.md](cop-cars.md) | Police cars in mods: `role = "cop"`, the `[[cop]]` wave entries (count and chance per heat level), the unit class, the `[[light_bar]]` siren lamps and their flash patterns, how the original assigns cops to heat levels, what each system gives a mod cop car, the developer tools |
| [car-lamps.md](car-lamps.md) | The lamps of a mod car: the head, brake and reverse lamp markers on its body solid, the `[[lamp_flare]]` sprites (picture, size, colour, angle and distance fall-off, lit state), the lamp placeholder textures (head, brake, tail, reverse), what the 2012 cars get |
| [car-collision.md](car-collision.md) | The collision and impact geometry of a mod car: its `BOUNDS.BIN` (what it holds, what the game checks), the damage zones and numbers, how to make one |
| [car-damage-parts.md](car-damage-parts.md) | The hinged parts of a mod car (`[[damage_parts]]`): solids that turn on a hinge or fall off as the zones around them are damaged |
| [translations.md](translations.md) | A mod's own messages in the player's language (`lang/`, `bb.i18n`), and language packs |
| [api-nfsmw.md](api-nfsmw.md) | The NFS:MW-only extension: career, heat and pursuit, cop tables, race events |
| [examples.md](examples.md) | Four example mods (hotkey, fast clock, car and music pack, bounty hunter), with layout, manifest, build and install |
| [ac-handling.md](ac-handling.md) | The `ac-handling` mod: an Assetto Corsa-style handling model for the player's car on the `bb.handling` hooks (tyre, suspension, controls), off by default; install, the switches, the four optional units (suspension, thermal, aids, steering), sliders and console subcommands, presets, the per-car `tuning/<id>.toml` schema and the car id rule, what is and is not modelled, performance and known limits |
| [mods/nfsmw-2012-content/README.md](../../mods/nfsmw-2012-content/README.md) | The `nfsmw-2012-content` mod: the 73 cars of NFS: Most Wanted (2012) (93 bundles, 20 of them liveries), converted in the background from your own install named in the mod's `config.toml`: settings, what is converted, limits |

## Two layers

| Layer | Crate | Interface ids | Works in |
|---|---|---|---|
| Generic | `libs/blackbox-modding` | `bb.*` | every Black Box game that offers the interface |
| NFS:MW | `crates/nfsmw-modding` | `nfsmw.*` | NFS:MW only |

A mod that uses only `bb.*` interfaces lists `supported = ["*"]` in its manifest and can run in NFS:MW and in
NFS Underground 2 once that game offers the same interfaces. A game offers the `bb.*` interfaces it can
implement; a mod asks for them with `[requires]` or `[optional]` and must cope with an absent optional one.

## Folder layout of a mod

```
mods/<id>/
  mod.toml        manifest (required)
  <library>       .dll / .so (optional: a content-only mod has none)
  files/          VFS overlay, mirrors the install layout (CARS/MYCAR/..., MUSIC/...)
  textures/       loose DDS files that replace single textures by name or hash; see ../texture-packs.md
  cars/           one <id>.toml per car the mod adds (role, heat, name, [stats], [customization]); see api-content.md#cars
  music/          audio files and .m3u playlists; the contexts are in [music] of mod.toml
  lang/           <locale>/*.ftl translations of the mod's text, and language packs; see translations.md
  content/        other declarative registrations (TOML), planned
  replace/        sets of models and textures that take the place of the game's; see api-replace.md
  config.toml     the mod's own settings, read through bb.config (or the file named by `config` in mod.toml); see api-config.md
```

`mods/` is `<config dir>/mods/`. The manifest fields, discovery, ordering and failure rules are in the ADR
(section 3).

## Minimal manifest

```toml
[mod]
id = "example.hello"
name = "Hello"
version = "0.1.0"
[api]
blackbox_modding = "0.1"
[games]
supported = ["*"]
[library]
windows = "hello.dll"
linux   = "libhello.so"
[requires.interfaces]
"bb.commands" = "1.0"
```

`[mod]` also takes an optional `config = "settings/mine.toml"`: the mod's own settings file, a path inside the mod's folder
(default `config.toml`; see [Configuration](#configuration)). `description = "..."` says in a sentence what the mod does; the Mods panel
shows it.

A manifest can also declare **settings** (`[[setting]]`: toggles, sliders and lists the game draws and saves, no code needed), the **other
games** whose files it reads (`[installs.nfsc]`), and mods it clashes with or is better with (`[conflicts]`, `[recommends]`):
[mod-requirements.md](../specs/mod-requirements.md).

## Configuration

A mod's settings live in a TOML file in its folder (`config.toml`, or the file named by `config = "path/in/the/folder.toml"` in
the `[mod]` table of `mod.toml`), in a table of the game's main config file (`[mods.<id>]`, written `[mods."my.mod"]` when the
id has a dot), or in both. The host merges them, the main config winning key by key (tables merge, other values and arrays are
replaced), and `ctx.config()` hands the mod the result as TOML text, to parse with its own TOML library. `has_file()` and
`has_main_section()` say which sources exist. The text is read when the mod calls, which a mod does at load, so an edit of
either file is seen at the next start (or developer reload). The main config's `mods` key is still the string
`mods = "all"`, or a `[mods]` table with `mode`, `allowlist`, `disabled` and the `[mods.<id>]` tables; the table's lists win over
`mods_allowlist` and `mods_disabled`. The full rules, the SDK and the ABI are in [api-config.md](api-config.md).

```toml
# in the game's config file
[mods]
mode = "all"

[mods.nfsmw-2012-content]
source = 'D:/Need For Speed Most Wanted 2012'
role = "both"
```

## What a mod can do (capability map)

| Wanted capability | Interface | Catalogue |
|---|---|---|
| Run and register console commands | `bb.commands` | [api.md](api.md#commands) |
| Read and answer events | `bb.events` | [api.md](api.md#events) |
| Hotkeys and abilities | `bb.input`, `bb.abilities` | [api.md](api.md#hotkeys-and-abilities) |
| Day and time cycle | `bb.time` | [api.md](api.md#time-of-day) |
| Map blips, world-map markers | `bb.map` | [api-world.md](api-world.md#map-blips-and-the-world-map) |
| Extend menus | `bb.menus` | [api-world.md](api-world.md#menus) |
| Read the mod's own settings (its file, and its table in the game's config) | `bb.config` | [api-config.md](api-config.md) |
| Add a gameplay setting, or a value to one (a nitrous or tire smoke variant) | `bb.settings` | [light-kits.md](light-kits.md) | Player car light kits, colors, animation, pricing and placement |
| [api-settings.md](api-settings.md), [effect-variants.md](effect-variants.md), [nitrous-variants.md](nitrous-variants.md) |
| Interact with the game (player car, spawn traffic and cops, HUD message, sound, camera) | `bb.vehicles`, `bb.hud`, `bb.audio`, `bb.camera`, `bb.world` | [api-world.md](api-world.md#game-interaction) |
| Read the driver's pedals, switch the player's engine off and start it with a sound | `bb.engine` | [api-engine.md](api-engine.md) |
| Replace how the player's tyres produce forces (an arcade tyre, a drift model, a thermal model), how the springs and anti-roll bar act, or how the pedals and steering are filtered (aids, brake bias, a steering model); read the car's mass, geometry, tyres and gearing | `bb.handling`, `bb.vehicles` 1.3 | [api-handling.md](api-handling.md), [suspension](api-handling-suspension.md), [controls](api-handling-controls.md) |
| Add traffic cars to the roads; list them and place one at a point | `bb.content` (`role = "traffic"`), `bb.traffic` | [api-traffic.md](api-traffic.md) |
| Add cars (player and cop) | `bb.content` | [api-content.md](api-content.md#cars) |
| Add music, fonts, scenery and map packs | `bb.content`, VFS overlay | [api-content.md](api-content.md) |
| Add interiors | `bb.content`, `bb.map` | [api-content.md](api-content.md#interiors) |
| Career, heat, pursuit, cop tables, races | `nfsmw.career`, `nfsmw.pursuit`, `nfsmw.races` | [api-nfsmw.md](api-nfsmw.md) |

## Rules every call follows

Summary of ADR sections 1 and 4; the details are in [api.md](api.md#conventions).

- Main thread only, inside a mod callback. Elsewhere the call returns an error.
- Strings are UTF-8 slices valid for the call only. Nothing is freed across the boundary.
- Objects are generation-checked 64-bit handles; a stale handle is an error, not a crash.
- Units: metres, seconds, radians, render space (x forward, y left, z up).
- A panic in mod code is caught by the SDK and counts as a fault; five faults quarantine the mod.
- Native mods are fully trusted code. Install only mods you trust. `--no-mods` turns all of them off.

## Using mods

Mods are native libraries that run with your privileges. Install only mods you trust. Nothing in the game
downloads or fetches a mod.

- **Where:** one folder per mod under the config folder of the game: `%APPDATA%\nfsmw\config\mods\<id>\` on
  Windows, `~/.config/nfsmw/mods/<id>/` on Linux. The folder holds `mod.toml`, the library and `files/` (see
  [Folder layout](#folder-layout-of-a-mod)). `--mods-dir <path>` adds a second folder to search.
- **Which load:** the `mods` setting is `all` by default (every mod in the folders), `allowlist` (only the ids in
  `mods_allowlist`, a list in the game's `config.toml`) or `off`. Set it in the game's `config.toml` (`mods = "allowlist"`, or
  `mode = "allowlist"` in a `[mods]` table, which can also hold `allowlist`, `disabled` and each mod's own settings: see
  [api-config.md](api-config.md)) or in the environment (`NFSMW_MODS=off`). `--no-mods` loads none, native mods included; use it first when reporting a bug.
- **Developer runs:** `--mod-dev` loads copies of the libraries from the local data folder, so a rebuilt library can
  replace the original while the game is running. Reloading a mod during a run is not in the console yet.
- **Checking:** the start-up log names each loaded mod, its version and the SHA-256 of its library, and each refused
  mod with the reason. The F12 console command `mods` lists the same: each loaded mod with its state (`loaded`, or
  `quarantined` after five faults) and each refused mod. The Mods panel (F3) shows every mod with what it changes and which mod wins an
  overlap; `mods <id>` and `mods who <file, model or texture>` say it in the console.
- **Files:** each mod's `files/` folder is added to the game's install as a layer. A file in it replaces the file of
  the same path in the install or in a lower layer, and a new path adds one. Layers order by `[content] priority`
  (higher wins), then by load order (a later mod wins a tie). Mods do not write to the
  install.
- **Textures:** each mod's `textures/` folder replaces single textures with loose DDS files, by the same priority, and never
  undoes a higher mod's own files. Use it for upscaled or repainted textures rather than shipping whole texture packs in
  `files/`, so two texture mods can be combined. The rules are in [texture-packs.md](../texture-packs.md).
- **Content:** a mod's `cars/<id>.toml` files add cars, each a car of its own (not a copy of a stock one) with the mod's own
  `files/CARS/<ID>/` folder (geometry, textures and collision bounds), as player cars, cop cars, or both. A mod's `music/`
  folder joins the custom music library in the contexts its `[music]` table names, and plays even with the custom music
  setting off when `always = true`. A car or a track that fails a check is logged with its reason and left out. The cars are
  registered at start-up, or later when a mod calls `bb.content` (see
  [api-content.md](api-content.md#content-registries-bbcontent)), and a change to a car that is already registered needs a
  restart. The garage shows a mod's display name and brand and hides its cop-only cars. The auto shop offers the car the
  paints and parts its own `[customization]` table lists ([car-customization.md](car-customization.md)); a manifest's
  `[stats]` table is what the car is and how it drives ([car-stats.md](car-stats.md)), and `[engine_sound]` and `[car_sound]`
  are how it sounds ([car-sound.md](car-sound.md)).
- **Now:** a mod gets the frame events (`FRAME_START` in the start of the frame, `SCENE_TICK` after the scene's
  update, and `MOD_UNLOADING` at exit), and its `files/` layer. It also gets the game's interfaces. A mod that requires an
  interface the game does not offer is refused with its reason. In NFS:MW the `nfsmw.*` events of the chase (pursuit
  started and ended, heat changed, busted, escaped, infraction recorded) go out in the same step, just before
  `SCENE_TICK`; see
  [api-nfsmw.md](api-nfsmw.md#events-01).
  - `bb.commands`: `register` adds a console command. It shows in `help` under the mod's id, runs after the built-in
    commands and before the scene's, and is removed when the mod unloads. Tab completion does not list it yet.
    `run` queues a console line for the next frame; its output goes to the F12 log, not back to the mod.
  - `bb.input`: `register_hotkey` takes a keyboard key as its default binding (`key:F5`, the text the `bind` command
    takes). The callback runs in the frame the key goes down, unless the console has the keyboard. The hotkey is not
    in `keys` or the remap screen yet, and an empty binding leaves it unbound. Abilities (`bb.abilities`) are not
    offered.
  - `bb.time`: `get`, `set_hour` (wrapped into 0 to 24), `set_day_length` (a rate clamped to 10 to 3600 real seconds
    per hour; `0` holds the hour) and `freeze`. The clock is the world's day clock, and a menu has none, so a call
    there is `not ready`. A mod's read at load is `not ready` too: the mods start before the scene exists, so the
    clock is first copied in at the first frame. A mod reads it on its first event, as `mods/hello` does.
  - `bb.menus`: `register` adds a row to a Mods page under Options, which is listed only while a mod has rows. A row
    is a toggle, a slider, a list or a button. A change is saved under `[mod_values."<id>"]` in the config file and
    calls the mod back. `ctx.menus()` in the SDK adds these rows with closures, and reads and sets them. Pages of their
    own are not offered yet.
  - `bb.map`: `add`, `update` and `remove` blips for the cop, helicopter, race (sprint, drag, circuit, knockout,
    tollbooth, speed trap), auto shop, car lot, safe house, racer and checkpoint styles. The blips show on the minimap and the world
    map. The icon points forward, as `bb.map` has no heading.
