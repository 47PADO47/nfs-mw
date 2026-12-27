# Menu backdrop looks: which car, which room, which camera

What the 3D picture behind the menus shows, and where each part of it comes from. The first backdrop (one stand-in car in
the crib) is in [menu-backdrop.md](menu-backdrop.md); which screen asks for which look is in
`docs/specs/career-parity-menus.md` section 7 (not repeated here). Addresses, file offsets and dead ends are in
the [provenance file](../provenance/menu-backdrop-looks.md).

- **Sources:** `speed.exe` (Black Edition PC v1.3, image base `0x00400000`) read through the Ghidra MCP; `GLOBAL/FE_ATTRIB.bin`
  (class `frontend`) read with `blackbox-attrib`; `FRONTEND/PLATFORMS/*.BIN` read with `blackbox-solid`; offscreen renders.
- **Evidence tags:** **[exe]** read in the executable, not tested in game. **[verified]** checked against the install files or a
  render. **[ours]** this rewrite's choice. **[unverified]** a reading that no picture has confirmed.
- Auto names are not used here; they are in the provenance file.

## 1. The three looks

| Look | Shown for | Room | Car | Camera |
|---|---|---|---|---|
| `Look::Main` | main menu, options, quick race menus, alias manager | crib (`PlatformCrib.BIN`) | the career-start preset `M3GTRCAREERSTART` of `BMWM3GTRE46` | the front end's camera (section 4.4): the `main_fe` intro, then the pose of each screen |
| `Look::Car(car)` | the career menu, the quick play brief | crib | the look's car | the same camera as `Main` (a first menu of this look plays the `career_manager` intro) |
| `Look::SafeHouse(car)` | the safe house menu and the screens it opens | safe house (`CAREER_SAFEHOUSE.BIN`) | the look's car, turned as the safe house stands it | the same camera: the `career_safehouse` intro, then the screens' poses |

`MenuScene::with_look(dir, look)` builds the backdrop (`frontend/scene.rs`); `Frontend::sync_backdrop` swaps it when the screen
on top asks for another look. An unavailable named car gives way to the default car; if that is missing too, the flat dark
backdrop stays. An unavailable saved car uses the same fallback, without applying its
customization to the replacement. Saved parts and RGB handling are specified in
[career-car-select-presentation.md](career-car-select-presentation.md).

## 2. Which car

### 2.1 The default ride

**[exe, observed]** With no alias the main and career menus show the silver and blue career-start car,
`BMWM3GTRE46` with `M3GTRCAREERSTART`. The vehicle database creates that ride separately from the stock cars.
Starting directly at Main skips alias selection. On a fresh profile the Career submenu and the New Career
name prompt must retain the preset, as do the other main-menu submenus until a car is selected.
**[observed]** Returning from Career to Main retains the displayed current career car. Main still uses
its own camera and list spacing. Loading an alias at startup alone does not select that car.
See [ride selection](../provenance/menu-ride-selection.md).

**[ours]** Use that whole ride for a missing profile, record or vehicle and for standalone Free Roam without
a specified car. A named stock car remains stock. In particular `BMWM3GTR` is the grey street car and the bare
`BMWM3GTRE46` is red. Neither folder alone identifies the preset.

### 2.2 The profile's car **[ours, from exe + verified data]**

`CarLook::of_profile(profile)` reads only the loaded profile (`CareerHandle::with_loaded`), no files:

1. No profile loaded: the default car.
2. The settings' current-car handle (`settings.car_handle`) is the starter handle `0x38A3C42C`: the career-start preset
   (`BMWM3GTRE46` + `M3GTRCAREERSTART`). [exe: [career-flow.md](career-flow.md) section 3] `bstring_hash("M3GTRCAREERSTART")` is
   that handle **[verified]**, which is how every preset ride is told from an ordinary car (rule 4).
3. The handle is not in the stable (`stable.car_by_handle`): the default car.
4. Otherwise the look keeps the record's handle and keys, plus the lot's name for the record's front-end collection
   (`career.data.cars`, `LotCar.name`, matched on `frontend_key`). The names are turned into a `CARS/` folder and preset when
   the backdrop is built (`CarLook::resolve`, which reads the install's car tables):
   - a **preset ride**: a `PresetRides` entry whose name hashes to the handle gives the preset and its car type
     (`BL15` gives `GTI`);
   - a **stock car**: the car type whose lower-case name hashes (`vlt_hash`) to the record's vehicle key, else to its
     front-end key (the vehicle key of `bmwm3gtr` is `0xCD88083F`) **[verified]**;
   - else the lot name through `pick_folder` (`cobaltss` gives `COBALTSS`);
   - else the default car.

The lot name alone does not find the folder for six cars (`a3_20t`, `a4_32`, `m3`, `rx8speed`, `carrera_gt`, `imprezzawrx`
are front-end names, not folders), which is why the keys come first. **[verified: probe of `FE_ATTRIB.bin` against
`CarTypeInfos`]**

## 3. The stage files

`FRONTEND/PLATFORMS/<stage>.BIN` hold the room; the stage number maps to a file in [menu-backdrop.md](menu-backdrop.md)
section 1. Neither the car nor a camera is in the file: **no solid carries a position marker** (`markers` is empty in all six
files), and the placement is in the executable (section 4) and the `frontend` attributes. **[verified]**

| File | Solids | Drawn |
|---|---|---|
| `PlatformCrib.BIN` (stage 1) | five `BACKDROP_BACKDROP_*` (`v18`, this install's is a modified room): `BACKDROP_BACKDROP_CRIB` (the room, pivot scale 26.04, bounds -222..222 m by 217 m tall) and four `..CAST_SHADOW_MAP*` | all five; the doubled prefix is read as `BACKDROP_*` (`Stage::canonical_name`), and the crib draws every `BACKDROP_*` solid, so a file with more or fewer props than the stock one still shows its room |
| `CAREER_SAFEHOUSE.BIN` (stage 2) | `BACKDROP_CRIB` (the garage, 4,387 vertices, x -15..12.7, y -12..11.3, z 0..8.5), `BACKDROP_REFLECTION` (the garage mirrored under the floor), `BACKDROP_CURRGEN` (the bright sky outside the windows), `BACKDROP_CAST_SHADOW_MAP`, `..2` and `..3` (the room's props and some wall parts: the couch, the tank, the TV, the fridge, the posters, the pipes), `BACKDROP_CAST_SHADOW_MAP_NEXTGEN` (a high resolution caster sheet above the room), seven `STEAM EMITTER*` (particle markers) | all but the last two kinds |

The three `..MAP`, `..MAP2` and `..MAP3` solids are inside the room, and the mirrored garage repeats their groups (the couch, the TV, the posterboard, the roll door), so they are scenery, drawn like the rest **[verified: groups against `BACKDROP_REFLECTION`; the reference screenshot shows the tank]**. Only `..MAP_NEXTGEN` (z 22.7..24.5, above the room) and the emitter markers are skipped **[ours]**. Without `BACKDROP_CURRGEN` the windows show the clear colour and the floor loses
its bright reflection; with it the picture has the pale floor and the white windows the safe house is remembered for
(provenance, section 5). All solids are pre-lit like the crib (`Shading::Prelit`).

The room is drawn in the file's order (the three prop solids, `BACKDROP_REFLECTION`, `BACKDROP_CURRGEN`, `BACKDROP_CRIB`), before the car. The floor and the
windows are alpha-blended and the renderer draws blended parts in the order it is given them, so the floor must come after the mirrored
garage it is see-through over; with the reflection last, its windows lie on the floor at full strength as bright panes. The order is not
the mesh handles' order: they come from a free list that reuses what the last backdrop freed, so they are in the file's order on a fresh
renderer (`view-screen`) and can be reversed after another backdrop was freed. **[verified: `backdrop_tests`, descending handles; seen in the career flow: the reflection's windows lay on the floor as bright panes before the fix]**

**A solid's pivot matrix is not applied** **[exe]**. The platform draw hands the model renderer the stage's turn and
shift (section 4) as the whole world matrix; the solid header's pivot (`Solid::transform`) plays no part. The stock
crib's pivots are the identity, so this changes nothing there. Every drawn safe house solid has a pivot that negates
x (determinant -1), and applying it showed the safe house mirrored: the Castrol banner read backwards
**[verified: installed files, stock and modded]**. An earlier note here described a modified crib whose pivot scaled
its room 26 times; no install or mod checked now has that file, and the original would draw such a room unscaled.

**Which room the garage uses.** The front end holds one current platform and changes it only at a few points
**[exe]**: the career's start and a return from the world to the safe house set stage 2; a return from a world zone sets
that zone's stage (2 safe house, 3 auto shop, 5 car lot); the marker toggle in the shop swaps 3 and 4. Opening
Customize changes nothing, except that it leaves the backroom for the shop. So My Cars customizes in the crib it opened
from, with the camera easing between the customize poses there, and only an auto shop entered from the world stands
in `CUSTOMIZATION_SHOP.BIN`. My Cars also keeps the crib and its camera up while its car list is read.

## 4. How the original stands the car and the camera **[exe + verified]**

### 4.1 The car

The assembled `CarModel::floor_height` already includes the front-end 0.025 m tyre sink. The stage stand adds
rotation only; subtracting the same sink again lowers every menu car by another 0.025 m. **[verified: current
assembly and installed wheel records; visual reference acceptance remains open]**

The stand routine (`0x007A96C0`) places the car at the stage origin, turned about the vertical axis by a yaw taken from the
platform number (the front-end manager's `+0x18`):

| Platform | Yaw (degrees) |
|---|---|
| 1 crib, 4 shop backroom | 304.97 |
| 2 career safe house | 304.97 |
| 3 customization shop | 304.97 |
| 5 car lot | 340.0 (and tilts of -0.379 and -0.0002) |

(the same constant, `0x008B71A8`, serves four platforms; the car lot's is `0x008B71E0`.) The car's x and y are the two globals
at `0x009B9E50` and `0x009B9E54`, which are zero and never written. Its height is the mean wheel radius minus the mean wheel
height, less 0.025 (`0x008916CC`), so the tyres sink 2.5 cm into the floor. The front wheels are also steered 21.67 degrees
(`0x00905E20`) in the menu. The rewrite takes the yaw and the 0.025 and keeps the car's own `floor_height` for the rest
(`CarScene::stand_on`); the steering is not drawn **[unverified]**.

### 4.2 The camera

Each menu screen has a camera pose, found through `GLOBAL/FE_ATTRIB.bin`, class `frontend`:

1. The screen's collection name is the lower-case file name without the extension, prefixed by the context: `career_` when the
   career context bit is set, `carlot_` with the car lot bit, `customize_` with the customize bit (plus the part id),
   `quickrace_` or `quickracemain_` in the quick race menus, `options_` in the options, `online_` online, and no prefix on
   the main menu. A name with no collection gives `default`.
2. That collection holds a reference (field at layout offset 0) to an `angle*` collection, which holds the pose.

A pose is 11 values (layout offsets in brackets): pitch `[0x3C]`, yaw `[0x54]`, distance `[0x50]`, roll `[0x44]`, field of view
`[0x24]`, target x, y, z `[0x2C, 0x30, 0x34]`, the move's decay `[0x1C]`, duration `[0x20]` and order `[0x48]` (the last three
shape the move onto the pose, section 4.4). The camera is built each frame as follows
(`0x004769E0`, `0x0046B7E0`, `0x006CF0A0`; all angles are degrees):

- the eye is `-distance * (sin(yaw) * sin(pitch), cos(yaw) * sin(pitch), cos(pitch))` from the stage origin;
- it looks at the target;
- its up vector is world up turned about the view direction by the roll, against the right-handed sense: a positive roll lets
  the horizon fall to the right of the picture **[verified: the original's main menu (roll 7.3) and career menu (roll 24.7)]**;
- the field of view is the pose's `[0x24]` value, and 16-bit angle units (65,536 per turn) round every angle first.

`CameraPose` (`frontend/camera_pose.rs`) holds these and builds the lens.

### 4.3 The safe house pose

`MainMenu_Sub.fng` in the career context is `career_mainmenu_sub`, which refers to `angle10`; that pose is identical to
`angle_final_career_safehouse`, the pose the safe house's entry move ends on, which confirms the lookup. **[verified]**

| Pose | Pitch | Yaw | Distance | Roll | FOV | Target |
|---|---|---|---|---|---|---|
| `angle10` (the safe house menu) | 97.3 | 110 | 4.25 | 16 | 65 | -0.2, -0.5, 0.3 |
| `angle_entry_career_safehouse` (where the entry move starts) | 94.4 | -58 | 9 | -13.1 | 55 | 2.3, -0.3, 1 |
| `angle3` (`mainmenu`, the crib) | 97.7 | -3 | 5.5 | 7.3 | 55 | 1.2, -0.3, 0.3 |

The eye of `angle10` is at (-3.96, 1.44, 0.54): 4.25 m from the car, half a metre above the floor, behind and to the right of the
car's tail. That is the low rear three-quarter view of the red M3 with its wing and plate in a garage. **[verified: render]**
The other safe house screens have their own poses (`career_manager` `angle_career_manager`, `career_safehousebounty`
`angles_bounty`, `career_safehousemilestones` `angle21`, `career_safehouseracesheet` `angle_racesheet`,
`career_safehousereputationoverview` `angle20`, `career_safehouserivalchallenge` `angle22`, `career_car_select` `angle4_d`);
the rewrite binds each of them, also for the rival challenge on the road. Opened from the pause menu these pages have no menu
room behind them and ask for no pose **[ours]**. The custom race's car select uses `quickrace_car_select`.
Table of values: provenance, section 3.

### 4.4 The move onto a pose **[exe]**

The mover (`0x004769E0`, state 0) is given a start (its own pose when the move begins), a goal and the goal's decay `k`,
duration `d` and order `n` (`0x004770B0`). Every frame it adds the frame time to its clock, takes `t = clock / d` (1 once
`clock >= d` or when `d <= 0`) and blends

```
s = 1 - e^(-k t^2) * cos((n + 0.5) * pi * t^2)
pitch, yaw, distance, roll, fov = s * goal + (1 - s) * start      target = start + (goal - start) * s
```

`s` is 0 at the start, swings past 1 `n` times with a shrinking overshoot and is exactly 1 at `t = 1` (the cosine is zero
there), where the mover goes to state 2 and holds. The **field of view blends too** (the word at `+0xA0` is blended with
the others), and the blend ends by wrapping yaw and roll into 0..360 (pitch is not wrapped). `0x004770B0` first moves the
goal's pitch, yaw and roll by whole turns to the copy nearest the start (`0x0046B980`), so a move never takes the long way
round.

**The safe house intro.** `0x007A94C0` runs when the scene's intro flag (`+0x58`) is set (and for the garage by
`0x007A9620`): it builds the names `angle_entry_` + `career_safehouse` and `angle_final_` + `career_safehouse` (strings at
`0x008B74A0`, `0x008B74B0`, `0x008B722C`), sets the mover straight onto the entry pose (`0x0046B920`) and starts a move
to the final pose with the final pose's shape. While the flag is set `0x007B9EA0` records the screen's pose hash but starts
no move, so the intro is not cut short by the safe house menu's own pose (`angle10`, which has a 0.6 s ease). The intro routine clears the flag as it starts the intro, so only the screen recorded with it waits: a later screen
with another pose hash starts its move at once, from wherever the intro has got to; it does not wait for the intro to end
**[exe]**. Poses read
from `FE_ATTRIB.bin` (provenance, section 3.6):

| Pose | Decay | Duration | Order |
|---|---|---|---|
| `angle_entry_career_safehouse` | 8 | 0.6 | 3 (not used as a goal) |
| `angle_final_career_safehouse` | 9 | **3.15 s** | 1 |
| `angle10` (`career_mainmenu_sub`, the menu's own pose) | 8 | 0.6 s | 2 |

A later screen with another pose hash starts a 0.4 to 1 s move from wherever the camera is. The bound screens use
this mover; a screen without a pose of its own keeps the current one **[ours]**. **[verified: `real_install` test reads the values]**

`CameraMove` (`frontend/camera_move.rs`) implements the blend. The camera is one object for the whole front end,
`CameraRig` (`frontend/camera_rig.rs`), because the original's mover outlives its screens while a `MenuScene` is rebuilt
when the look changes (the main menu to the career menu): the front end and every backdrop hold a handle on it, the
backdrop's `update` advances it with the frame time and its `frame` takes the pose. The poses are read from the install
once (`nfsmw_data::frontend_camera::PoseBook`).

The stage's camera starts when the backdrop is initialized, before its asynchronous asset upload. Screen changes
made while loading therefore retarget this stage rather than a previous stage's mover. Camera time advances only
when the car is ready, keeping the intro visible. [ours]

The menu car now shares driving's local-reflection quality, resolution and brightness settings. The stationary
room is captured without the car, then reused until quality or resolution changes. Off and Simple shading
disable the capture, as in driving. This is a rewrite extension; exact original front-end reflection capture
behavior remains unverified. Authored front-end lighting remains separate from outdoor gameplay lighting. [ours]

**The crib.** The stage name of `0x007A1E70` is `main_fe` in the crib and `career_manager` with the career context bit 8; the
rewrite plays `career_manager` when the first backdrop of a session is the career menu's (`Look::Car`) and `main_fe` for
every other crib look **[ours]**. `main_fe` runs 6 s from `angle_entry_main_fe` (93.1, -58, 18, ...) onto
`angle_final_main_fe`, which is `angle3`, the main menu's pose. The career menu in the crib is the career manager's screen
(`career_manager` -> `angle_career_manager`: roll 24.7, yaw 64, 4.5 m, the strongly tilted side view of the car) **[verified:
a picture of the original's career menu]**; the safe house menu is `career_mainmenu_sub` -> `angle10`.

**Returning from the road.** Jump to Safe House restores the room with its entry move. The view
starts wide, sweeps round the front and side of the car and settles behind it. The menu appears during
the move. Resume Free Roam leaves through the loading screen. **[PC, later visit]** On restoring the
parked safe house, reuse its car, room and pose book and start its camera again. Let the menu handle
input during the move. Switching screens in the room does not start another entry. **[ours]**

**Screens.** A screen names its pose collection from its file name and arguments (`factory::pose_for`, the collection
names of section 4.2): `MainMenu` `mainmenu`, the career menu `career_manager`, the safe house menu `career_mainmenu_sub`,
the Quick Race sub menu `quickracemain_mainmenu_sub` **[unverified: which of the `quickrace_` and `quickracemain_` prefixes
the original uses where]**, Options `options_*`, the Quick Play brief, the challenge series, the track screens, the rival
challenge, the alias manager. A screen with no pose (dialogs, lists, the rest) keeps the camera. The stack gives the pose
of the topmost screen that has one (`Screens::pose`), and the front end hands it to the rig every frame
(`Frontend::sync_backdrop`): a pose that differs from the last one starts a move from where the camera is with the new
pose's decay, duration and order, so opening a screen and backing out of it both ease, to the pose of the screen that
is then on top. The first screen of a stage only notes its pose while the intro runs its first move, as the original's intro
flag does **[ours: the flag's other callers were not read]**.

A backdrop built from nothing (the menus coming up after free roam or a race) resets the rig, so its stage plays its intro;
a backdrop swapped for another look of the same stage keeps the camera. The Showcase has a pose of its own (`quickrace_showcase`, in the
car lot `carlot_showcase`), which the player turns by hand and which turns by itself when left alone, as in the garage's
Showcase; leaving it gives the camera back to the mover **[decomp]**. `view-screen --screenshot` starts the camera at the end of its intro (`CameraRig::settled`);
a scripted `play` run plays the intros.
The car stands as in section 4.1 in the crib too (yaw 304.97, platform 1).

**The room's turn.** The original draws a platform's solids through one matrix: a turn about the vertical axis by an
angle chosen from the platform number, then a shift along +y. The car stand, the camera and the particle placements stay
in the unturned frame. **[exe]**

| Platform | Turn (degrees) | Shift (m) |
|---|---|---|
| 1 crib, 4 shop backroom | 134.4125 | 0 |
| 2 career safe house | 302.8531 | 0 |
| 3 customization shop | 0 | 0 |
| 5 car lot | 0 | 0.075 |

The scenery light is not turned. With these values the crib's settled main menu matches the original's on the modded
and the unmodified installs: the car's heading, the silos to the right, the lamps and the forklift
**[verified: recordings]**. The earlier 180-degree crib turn was fitted to a scaled replacement crib and is withdrawn.

The safe house uses the executable's 302.85 degrees. It once seemed to contradict the recorded safe house menu, but
the remake was mirroring the room through the solids' pivots (section 3). Without them, the settled safe house shows the
recorded wall behind the car: the Castrol banner under the vent, the trusses and the tyre stack **[verified: render
against the recording]**. One file and one angle serve every career safe house; nothing in the draw depends on which
safe house the player is in **[exe]**.

### 4.5 Atmosphere **[exe + verified data]**

Each platform file has an `EmitterLibrary` chunk (`docs/specs/world-emitter-placements.md`) in the front end's section
2600. Its untriggered placements name `emittergroup` collections:

- the crib: `fxenv_small_steam1` (five on the floor), `fxenv_bird` (three, about 50 m away and 11.5 m up) and a third
  group of three on the floor (key `0xC8A23629`);
- the safe house: `fxenv_small_steam2`;
- the shop: `fxenv_smokestack`, `fxenv_small_steam2` and the third group;
- the backroom: `fxenv_small_steam3` and a group with key `0x48D22C27`;
- the car lot: `fxenv_leaves1` and the third group.

The car lot also has named `FX_HAZEFOG_EMITTER_*` and `FX_LEAF_EMITTER_*` placement proxy solids. The room
colour pass omits the proxies. The emitter library still supplies the live fog and leaf effects.

The menu runs them with the world's ambient effect system (`frontend/room_fx.rs`), at their authored matrices in the
unturned frame. The crib's steam then rises behind the car on the right under the silos, where the original's does
**[verified: recordings]**. Its density is the installed PC groups'. The modded reference's thicker Xbox 360-style
smoke comes from mod assets and is not reproduced. While particles run, the menu draws every frame instead of
keeping a still picture **[ours]**.

## 5. Light, cost and leaks

- The car is lit by the front end's light rig, the same as the crib's (`original_lighting::frontend`). The original's safe house
  default matches it ([car-lighting.md](car-lighting.md)). The room is pre-lit. **[ours]**
- Per platform or per screen? The light research found one front-end rig (world-space entries, ambient zero) in the car lot, the
  safe house and the shop, with the back room's theta negated; the crib uses the same default, so the crib and the safe
  house need no different light. No per-screen light was found; the executable's light selection (`car-lighting.md`) was not
  re-read for this look. **[exe, from the lighting spec; unverified for the crib by a picture]**
- Building a backdrop reads the car and the room and uploads them: 64 to 130 ms for the crib looks and 90 to 190 ms for the
  safe house on a warm run (the first build of a session also reads the car tables, about 0.5 s). Nothing is added per frame:
  the safe house camera is one matrix. **[verified: install test timings]**
- `MenuScene::close` frees the car and the room's meshes and textures; the host parks and restores backdrops
  through it. Building and closing every look three times in a row leaves no mesh or texture behind
  (`frontend/look_tests.rs`). **[verified]**

### 5.1 The world outside **[ours]**

A room has its own fixed surroundings, whatever hour, weather or chase the world was left in: dry, no night, no sky state, sun
glare, street lamps, particles or lens drops, no grade by the hour and no pursuit look. `viewer/indoors.rs` sets them all:
`enter` before a room uploads (its reflection is captured once, in the light set by then) and `hold` before every frame of
any scene that is not the world. The world sets its own again before its next frame. A new per-frame value of the world goes
into `hold` too. `room_light_tests` compares the pictures of the rooms at noon and on a rainy night.

## 6. Checking a look offscreen

`nfsmw view-screen <screen>.fng --look main|car|safehouse [--car FOLDER[:PRESET]] --screenshot out.png` fixes the backdrop to a
look whatever the screen asks for (both options are hidden). Without `--car` the look shows the default car. Examples:

```
nfsmw view-screen MainMenu_Sub.fng --look safehouse --screenshot safehouse.png
nfsmw view-screen MainMenu_Sub.fng --look car --car BMWM3GTRE46:M3GTRCAREERSTART --screenshot career.png
```

## 7. Not done, not verified

- The original's reflection of the car in the floor (`BACKDROP_REFLECTION` is the room's; the car's own mirror image is drawn by
  the front end's reflection pass) is not drawn. **[unverified]**
- The intros and the screen moves of section 4.4 are played; the user's rotate and zoom of the car on some screens (state 1) are
  not, and the poses of the screens that `factory::pose_for` does not list (the rap sheet pages, the safe house sub
  screens other than the rival challenge, the customization shop) are not used: those screens keep the camera.
- The field of view is read as the horizontal angle of a 4:3 picture and kept as the vertical angle it implies at every window
  shape (65 degrees across give 51.1 up). The original does not say; the executable only converts the angle to 16-bit units
  for the view (`0x00476E10`). The car looks about 1.4 times as tall in the original's picture than with 65 read as vertical,
  which the 4:3 reading puts at 1.33. The original's main menu picture (1920x1080, pose `angle3`, 55 degrees) has the car
  0.40 of the picture high and the render of this reading 0.44, so the original's angle is a little wider still. A picture
  at a known window shape would settle it. **[unverified]**
- The pictures of the original show the main menu's car red and the crib's floor sand-coloured; the render stands the white
  career-start preset (section 1) on a dark floor strip with other textures. Neither is looked at here; the car and the
  textures are other work. **[unverified]**
- The poses of the other platforms (customization shop, back room, car lot) are in the attributes but their rooms are not drawn.
- One group of `BACKDROP_CRIB` (96 indices) and of `BACKDROP_REFLECTION` (213) names the texture `0x00163C76`, which is in neither the stage file's
  texture pack nor found elsewhere yet; it draws white. **[unverified]**
- `BACKDROP_CURRGEN` is the sky only by its shape and its effect; the original's draw order and blending for it are not read.
## Visible stage geometry and shadow proxies

**[observed installed data and captures]** Crib platform variants include emitter
markers and `LIGHT HELPER 3`. These are helper geometry and stay out of colour
views. Keep `BACKDROP_CRIB`, `BACKDROP_CURRGEN` and `BACKDROP_CAST_SHADOW_MAP`
in the colour view. Despite its name, the last solid contains the textured
warehouse: 55 material groups include brick, concrete, graffiti, lamps, fences
and girders. Excluding it removes the warehouse from the captured main menu.
It also supplies the separate caster input. Only the safe-house NEXTGEN sheet
is a hidden high-resolution proxy. Mesh names alone do not establish visibility.
The platform turn is the executable's per-platform angle (section 4.2, "The room's turn"); the earlier fitted
180-degree crib turn is withdrawn.


## Shared platform textures

**[observed installed data]** Stage-local texture packs do not resolve every
material. `BACKDROP_CURRGEN` references `DEFAULTALPHA` (hash `0x66994F4A`),
found in `GLOBAL/GLOBALB.LZC`. Its DXT3 image has zero alpha and additive blend.
The `GREY` reference (`0x00163C76`) resolves from the front-end pack; it is an
opaque DXT1 texture. Missing them produces opaque white geometry in both rooms.

Resolve stage-local textures first, then only unresolved diffuse references
from shared global and front-end packs. Keep local replacements authoritative,
retain each texture's authored blend mode, include shared sources in the room
cache key, and release supplemental uploads with the room. Never replace a
missing texture with fabricated image data or change installed files.
