# Normal-play race follow-up

Spec: [race-play-path-parity](../specs/race-play-path-parity.md).

The user supplied three modded PC race captures and reported normal-play failures.
The third uses a stock Carrera GT, Hard, catch-up On, six opponents, no traffic
and police disabled. Installed localization identifies Rockridge & Union as
event `14.2.3`, 8264.796 metres. The player finishes second in 121.865 seconds;
the winner finishes in 120.977 seconds. These are observations of that setup,
not acceptance thresholds for every car, route or difficulty.

Source inspection finds that `Pausable` dropped NIS audio ownership and feedback,
despite bare-world audio tests passing. Independent vgmstream r2168 decoding
matches every channel and PCM sample of the inspected countdown stream. That
rules out the decoder for this stream; it does not establish audible playback
or complete A/V synchronization. Raw streams and recordings remain private.
Installed IntroNis02 and IntroNis04 rev files contain 202 and 323 points on
channel zero respectively; all fifteen other channels are empty. The extended
custom-grid primary-cue fallback is a remake policy, not proof of native actor
binding for every starting position.

The winning capture opens `InGamePhotoMaster.fng` about 0.050 seconds after its
finish callback with race simulation frozen. The recorded camera moves before
holding. Installed footer structure supplies the anchors for contextual prompts.
Host controller glyphs are a remake integration with the existing binding system.

The stock tuning refusal was reproduced with installed pause menus: after Accept
on the disabled entry, Back could not resume. The final pause flow opens the page
for a supported mode even when all categories are locked. It snapshots the driven
car without restoring the loaded career's selected car. Installed tests cover
entry, locked categories, Back/Resume, unchanged unrelated career data and owned-car
tuning persistence. See the [tuning contract](../specs/tuning-ui-lifecycle.md).

PC static analysis uses executable SHA-256
`80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`.
`GRacerInfo::CreateVehicle` at `0x005e8e60` supplies normalized `[1, 1, 1]`
through `VehicleParams::matched` at offset `0x28`. The constructor at
`0x00689820` passes that target to `Physics::Upgrades::MatchPeformance` at
`0x0067c310`. The matcher uses stock/max normalized endpoints and ordinary
package counts. This establishes maximum ordinary race hardware for valid
endpoints, independently of the action planner's later player matching.
`CreateVehicle` takes the vehicle key from the character's front-end preset
ride when one resolves, otherwise from its car type, and builds the `[1, 1, 1]`
target after that choice for both. At the constructor's call site
(`0x00689967`) the matcher call is guarded only by a non-null target pointer;
no preset or customization test was found there. The installed `presetride`
class has 25 records and none for the `OPM_*` presets that `16.1.1` names.
Unattended runs of `16.1.1` in the unmodded original (2026-11-18) put the
`gto`, `imprezawrx` and `rx8` opponents at 52 to 60 m/s ten seconds after the
green light, where the remake's stock-hardware opponents reached 40 to 44.
The quick action's default zero bias follows the existing `Physics::Info`
and `AIActionRace` reference declarations. No translated code is included.

The PC behavior selector at `0x0067f0d0` overrides suspension to Simple for
racer driver class 3, despite the stored `pvehicle` suspension field. This
corrects the earlier claim that Simple aerodynamic catch-up was inactive.
The engine and Simple suspension reference interfaces describe the existing
positive-torque, drag and downforce scales in the speed/skill spec. These are
per-instance modifiers, not changes to installed car data.
The installed full-course regression also exposed an integration omission:
the spawned `CarSim` never set its existing racer collision classification.
Stalled cars had zero supported wheels despite a road ray beneath them. The
terrain-mask contract already distinguishes racers (zero) from traffic (`0x40`).
Set that classification in the common racer spawn path, retaining police and
ordinary traffic classifications.
That classification correction alone did not clear the installed start failure.
The next diagnostic confirmed that the stalled cars were overturned, while their
cached road normals and ray hits agreed. The existing reference `RBVehicle` and
`Chassis` staging contracts apply to any staging vehicle, including AI racers.
The host had wired only brake pedals for held rivals, and the shared staging
flag incorrectly required a player launch configuration. The follow-up wires
physical staging and reuses spring-rest placement for race cars. Pitch and roll
remain physically simulated, and no player launch boost is granted to rivals.

The race candidate also reuses the project's spring-rest placement correction
from commit `0de4221094fe98beec458e80ee86640a2e71a1b3`, including its spec and
regressions. This removes the initial static-sag drop when a car is placed on
the road. It is independent of authored NIS body animation.

The initial capture did not decode opaque vehicle source keys into opponent
models. Later stock-race captures resolve model parents, as recorded in
[race-stock-pace](race-stock-pace.md). Native car-selection distribution, exact
grid randomization and remaining pace differences need separate verification.
The remake's controlled player-trajectory probe measures the production settings,
physical rivals and catch-up without claiming a complete behavioral match.

## Start grid of `16.1.1` (2026-11-18)

Install data (unmodded reference install): `16_1_1_circuit/16_1_1_startgrid` holds
only `Position` and `Rotation`. `16_1_1_circuit/opponent` names
`16_1_1_circuit/opponent/spawn` (a `carmarker`, 109 m ahead of the start) as its
`ForceStartPosition`; the remake used it as that racer's grid slot. The race's
`IntroNIS` is `IntroNis10`, a type 4 scene, whose `car1` to `car4` channels end
at (1634.50, 382.94), (1634.92, 380.12), (1635.14, 377.51) and (1634.18, 385.92).
An unattended observation of the running original, supplied with the task, put
the player and the three opponents at those points at the green light and had a
car at the forced-start marker only before the cars were placed. The other
standing-start intros end in rows about 3 m behind the start; the dedicated Blacklist character
introductions and the rolling D-Day intro were not used for a standing grid. No executable code was
read for this change.

## Opponent launch of `16.1.1` (2026-11-18)

Observation of the running unmodded original, given with the task (three
unattended runs: medium, no traffic, two laps, three opponents, standing start):
one second after the green light the `gto` is at 7.8 to 8.3 m/s, the
`imprezawrx` at 11.4 to 12.0 and the `rx8` at 7.7 to 8.1; the first checkpoint
follows at 7.47, 7.17 and 7.33 to 7.35 s. Also given: the opponents' base skill
is 0.4 and their catch-up behaves as the remake's. In the remake's trace the
opponents had full throttle and a requested speed above their own from the
first sample, so the pedals did not limit them.

Install data (unmodded reference install, maximum ordinary packages as the
remake reads them): `gto` 1693 kg, rear drive, peak 551 N m, first gear
2.97 x 3.3, red line 6200; `imprezawrx` 1480 kg, torque split 0.5, peak 550 N m,
first gear 3.2 x 3.0, red line 7000; `rx8` 1631 kg, rear drive, peak 489 N m,
first gear 3.7 x 3.5, red line 9000. A flat-ground full-throttle test of these
records (`drive/sim/racer_launch_tests.rs`, ignored, needs the install) on the
racer tire left the two rear-drive cars at their limiters in first gear with the
rear tires at 3 to 13 percent traction until about 2.5 s; on the simple tire
they reached 8.3 and 9.9 m/s at one second against 5.7 and 6.4, and the
`imprezawrx` was within 0.6 m/s on both tires at every mark.

The specs already state the two rules applied: the behaviour selector's Simple
suspension for race opponents (above) carries the simple tire of the police
chassis spec, and the driver specs give staging racers 0.8 gas and the staging
speed request, which the host replaced with full brakes and an unchanged
governor. No executable code was read for this change.

## Stuck opponent at the seventh checkpoint of `16.1.1` (2026-11-18)

Remake runs only. In five of six remake runs one opponent left the course about
50 m past the seventh checkpoint and drove for 30 to 45 s in a low dead end
north-east of it. Its think log showed it on its route the whole time: the
route's last leg went that way. The install's road graph forks 14 m before the
checkpoint; the race's barrier lines close the north-east connector, and the
leg's start had snapped to it, so the strict search failed and the fallback
lifted the lines near the gate. The other racers left that road only when the
corner threw them wide and the off-path check put them on the course road. The
barrier spec already has race routes avoid closed segments. No executable code
was read and nothing about the original's routing is claimed.

## Road slots outside the intro

Read the PC race initialisation, road cursor initialisation and advancement, the save and restore of car
poses at the end of the intro, and the marker override branch. The first four standing-start slots can be
covered by the intro. In three six-opponent custom sprint recordings across two courses, the last three
cars retained the road cursor layout. Checked against the first body samples at green. Walking the lane
at the original marker offset reproduced each of the nine horizontal positions within 0.1 m. Snapping
to the nearest lane centre introduced errors over one metre. The recorded player was in the front group
in each run. These observations cannot establish the distribution of player slots.

The PC selection function reads the requested character at its slot index. A demand for extra opponents
does not wrap that index in the caller. The remake repeats characters to support its larger fields.
An installed-data audit found that repeating a forced position placed three cars at the same spot in a
six-opponent prologue layout. A separate custom sprint on a boss course left the player and three AI
cars at the end of its alternate quick intro. The career scene has different staging.

On the unmodified installed road and collision files, four generated layouts placed a rear car over a
gap or just below the ground. Checking the opposite lateral offset on the same road, and using the late
height test for an undershoot, are local safeguards. The original's response to a missing ground hit
has not been observed on these courses.

## Career rival handoff

A PC 1.3 career recording with the large-address-aware patch
(`bde12bdd158b7f861078ad4527f5a656f34c6068e4a2120f28044f92f0fa158c`)
logged the intro requests and each car's pose at the master timer start.
All five rival races at rank one used the standard two- or four-channel
intro scenes. The second and third drag attempts repeated the first grid.
The first player and rival ended side by side, including in the rear row
of the four-channel scene. This agrees with the position save and restore
steps of [the intro script](../specs/career-scripts-events.md) and the
placement rule in [the route spec](../specs/ai-racers-route.md).
The character introductions on other ranks are a separate family.
No movement samples or other installed assets are embedded here.

### Automatic recovery of a race car

The PC component inventory includes ResetCar on the opponents as well as the human. The retail task at
`006B07C0` updates the tilt timer, checks the zone and records a valid point or tests for an automatic reset.
`006948B0` tests the missing wheel and the two projections against 0.5. `006A4580` requires a trail and
tests elapsed time strictly above four seconds. The terrain-only branch is separate. `006A44F0` checks
the latest point against four square metres and `006B08C0` takes the oldest entry. The automatic call
bypasses the manual refusal while protected. See [the reset rules](../specs/vehicle-reset.md).

In an installed custom race replay a physically simulated opponent hit a roadside object, stayed on its
side with a world-up projection below 0.3 and continued to command reverse and first. The ordinary stuck
controller can change gears without righting a car. The terrain snap, path refresh and control reset are
host adaptations. The original encounter and the replay can have different impacts.

### The BMW at the final pursuit

The PC v1.3 special setup at `00605830` checks the epic pursuit attribute and career flag 20. It passes
the BMW preset identity to the rival-car award operation and selects the returned career handle. The award
operation at `005A41E0` sets that flag for this preset, reads the preset ride and makes a career record
with the preset's equipment. This explains why a completed-career replay can keep a different car. That
recording is evidence for replay only. The first handoff is established by the PC code and installed tables.
The host defers setting the flag until the car can be loaded and added. It stores a reference to the installed
preset for part expansion like the other career rewards.

## Start marker height and scene camera

**[installed data and host check]** The route surface diagnostic loaded all spatial collision packs for
212 race starts. Twelve markers have no drivable surface between 2 m above and 10 m below, even with
all sections present. In `1.7.3` the marker is 15.65 m above its road. The first two car slots are
15.43 and 15.42 m above theirs. The grid already reaches that road. Other starts include buried markers
and one higher than the entire car placement ray. Use the same height correction as the grid before
testing the scene anchor. Eight markers have stacked hits in the survey. Keep the first hit under the
probe origin, without casting from above an overpass. This is a placement repair in the host, not a
claim about the PC ray length. The diagnostic checks the camera and grid against the same surface.

## Rival recovery and catch-up

PC Black Edition 006B0932–006B0960 tries the oldest recorded reset point once with 006A46F0.
That function compares the navigation height against ±6 m before testing the ground at 006A48D5.
The original road lookup at 00785C1C–00785C47 filters connectors and roads outside the race.
The separate barrier check at 006A4872 is still outstanding.

004147D9 reads body speed for the off-path advance at 0041491A. At 00429627 the caller passes
emulation mode to 005FF990. That mode uses the Hard result without the physical boss override.
