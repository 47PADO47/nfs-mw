# Original PC rain

Rain uses the installed PC textures, surface particle profiles and sound banks.
It applies to both car material styles and both sky paths. Enhanced road shading
is separate; this pass does not add new puddle or reflection materials.

- Primary precipitation uses 350 camera-relative textured points, with Z-up
  motion and camera-speed streaking. The previous blue untextured streaks are removed.
- Authored tunnel and overpass regions suppress camera droplets and nearby tire
  spray. A separate 200-point curtain draws rainfall beyond a shelter boundary.
- Twenty independent camera droplets use the installed `RAINDROPPC` displacement
  map. They bend scene color before the HUD, and never appear in reflection captures.
- Wet tire drive, slip and slide effects come from each surface's records. Player,
  nearby traffic and police cars use the same profiles. Airborne wheels stop emission.
  The old procedural dry smoke is suppressed while the player uses wet surface effects.
- The authored rain sound bank uses the rain mixer object and hood/bumper variants.
  The original close/distant thunder recordings use the stock moment stream selectors.

## Controls

World > Weather > Rain (F5) offers location weather or forced precipitation. Location
weather reads the original `Rain` parameter map. The amount controls primary point
population; zero disables precipitation. Cloud comparisons and road-wetness overrides
remain independent. Road dampness follows rain history and pauses with simulation.

Tire spray needs active rain, exposed ground contact and movement. On the stock
asphalt profile, driving spray starts above 1 m/s (3.6 km/h) and reaches its full
emission rate at 5 m/s (18 km/h). A wetness-only comparison does not activate
spray. `vehicle-effects status` includes live and emitted tire-water counts.
The camera droplets and low-opacity stock spray are separate effects.

Opaque projected-reflection faces use the road pass's reversed orientation.
This prevents ordinary road geometry from covering reflected sky and trees,
including the highway transition at (-130, 4089) to (-78, 4108).

## Scope and remaining comparisons

This is a reconstruction from [the PC specification](specs/rain-pc.md), not a claim
of complete original-game parity. Original RNG, every camera-mover transition,
curtain hysteresis, race/NIS weather overrides and exact audible mix still need
comparison against the running unmodified PC game. Free-camera curtain height
uses the camera anchor. Thunder uses resident-section readiness as its streaming
guard, and the audio speech queue as its channel-busy guard.

Original PC uses the authored wet-road reflection capture. The native Enhanced
renderer adds [wet materials](specs/enhanced-wet-surfaces.md) and optional
[puddle contours and rain rings](puddle-ripples.md).

### Falling rain

F8 > Rain and puddles > **Rain style** picks the falling rain, as does `set rain_style original|enhanced`. Rain amount
sets how much of it falls. A settings file that still says `current` or `new` gets the enhanced rain.

- **Original**: the original's 350 drops in the seven metres around the camera, also without the enhanced wet surfaces.
- **Enhanced**, the default (`weather/downpour.rs`, `rainfall.wgsl`), with the numbers of [real rain](#how-real-rain-falls):
  - Every drop has a fixed place in the world. The camera only picks which part of the rain it sees, so neither turning nor
    driving moves a drop. A unit test covers this.
  - Single drops are 2 to 3.5 mm wide and fall at 6.6 to 8.4 m/s by size. The air of a storm comes down too and adds up to
    2.5 m/s. Finer drops are most of the rain, but too faint to see one by one: they make up the veils.
  - The wind over the city (`weather/breeze.rs`) carries them along. It keeps its compass direction whatever the camera or the
    car does, turns slowly and has mild gusts. Light rain slants about 11 degrees, a storm about 28. Slow drops slant more than
    fast ones, and eddies push each group a little its own way.
  - A streak is the path of its drop through the world in 1/20 of a second, about as long as an eye holds it: 0.36 m in light
    rain and 0.5 m in a storm. Size, speed and length therefore agree.
  - A fast car meets the rain from ahead. That slants the streaks up to 10 degrees more towards it, eased in, and no further:
    the full amount makes a star around the point the car drives to. Only the car's velocity counts, never the camera's.
    Streaks are as long at full speed as at rest. Speed shows in how the drops pass.
    Perspective spreads parallel lines when the camera looks along them; the picture keeps a third of that.
  - How fast rain looks depends on how near its drops are: one 3 m away crosses the picture five times as fast as one at 15 m.
    Most of what shows is therefore close by, and light rain has few single drops far away, where they would seem to hang.
  - Single drops fall up to about 50 m away. The few nearest are wide, faint and out of focus, and stay farther away at speed.
    Drops finer than a pixel are as much fainter, and one that would be a speck because it comes straight at the camera is not
    drawn. At speed the farther ones are somewhat clearer, as they would drown in the ground that rushes past.
  - Beyond that hang soft veils without single drops, also fixed in the world and somewhat thicker over the road.
    By day they are broader, spread evenly, close to the colour of the haze and thin out towards the
    ground. Single patches would otherwise stand out as bright curtains before dark walls.
  - Drops shine in and against the light of street lamps and headlights, and hardly show elsewhere at night or against the
    sky by day.
  - Small rings and crowns show where drops hit the road.
  - The rain is drawn at the output resolution after the temporal upscaler, which would otherwise smear it. Motion blur must
    come before it, because its streaks are blurred by motion already.
  - None falls under an authored tunnel, overpass or garage.

#### How real rain falls

| | Light (amount 0.3) | Heavy (0.7) | Storm (1) |
| --- | --- | --- | --- |
| Rain rate, mm/h (50 x amount squared, our choice) | 4.5 | 25 | 50 |
| Marshall-Palmer slope, 1/mm | 3.0 | 2.1 | 1.8 |
| Single drops, mm | 2.0 to 2.9 | 2.0 to 3.3 | 2.0 to 3.5 |
| Their fall speed in still air, m/s | 6.6 to 7.9 | 6.6 to 8.3 | 6.6 to 8.4 |
| Air that comes down with them, m/s (our choice) | 0.2 | 1.2 | 2.5 |

- Fall speed by diameter D in mm: `9.65 - 10.3 exp(-0.6 D)` m/s (Atlas, Srivastava and Sekhon 1973), a fit to the measurements
  of Gunn and Kinzer (1949). No drop falls much faster than 9 m/s in still air. Before, ours fell at 7.5 to 13 m/s.
- Number of drops by diameter: proportional to `exp(-4.1 R^-0.21 D)` for a rain rate of R mm/h (Marshall and Palmer 1948).
  Harder rain has larger, and so faster, drops. We draw the part from 2 mm on.
- A drop drifts with the wind around it, so its slant is `atan(wind / fall speed)`. We take 0.8 of the wind over the city.
- Garg and Nayar, "Vision and Rain" (2007): a camera sees a drop as a streak, as long as its path while the shutter is open, and
  rain beyond the distance where drops are finer than a pixel looks like fog.

### Water on the lens

With the enhanced wet surfaces the lens stays dry unless F8 > Rain and puddles > **Drops on the lens** (`set lens_drops on`)
is on. It then has an own model (`weather/lens_water.rs`); without them the original's twenty
`RAINDROPPC` drops stay, and so does a mod's picture of them, which the enhanced drops do not use.

- A drop shows the scene upside down and small, clear in its middle and darker at the rim, with a glint as bright as what is
  around it. Against a bright sky it is therefore seen by its dark side instead of as a white spot.
- Small drops sit still and dry in a few seconds. Those that touch grow together, and large ones run down in fits and starts and
  leave beads behind. Speed blows them outwards; turns and the wind push them aside.
- Few land in the middle of the picture, where the road and the car are. Those are smaller and dry sooner.
- The amount of rain gives their number and size. A car close ahead adds some with its spray.
- Under a roof or after the rain, the lens is dry within about four seconds. A cut to another place shows a lens that
  has been in the rain for a while; a look back keeps its drops.

Lens droplet size (below) sets their size too; zero hides them.

### Rain on cars

With the enhanced wet surfaces, rain also lands on cars. This is an addition: the original has none of it. Turn it off
with F8 > Rain and puddles > **Rain on cars**, or `set car_rain off`; cars are then as wet as the road, with beads that do not run in the wind.

- Water stands on paint and glass as beads from about 1 to 10 mm (`car_rain.wgsl`), also on a car model that is scaled. A dry car is covered within seconds
  of heavy rain; light rain leaves gaps. Afterwards it dries in under a minute, sooner in the wind of driving.
- Drops run down doors and windows, and from about 30 km/h back over the panels. Their pace rises with the car's speed
  up to about 100 km/h and then levels off, so that single drops can be followed at any speed.
  Each wipes the beads off its path. Towards 200 km/h the large drops are gone and the water lies in long threads.
- A drop bends the light on the paint below it, shows the surroundings upside down on glass, and mirrors street lamps.
- Drops that get smaller than a pixel turn into a soft blur of the reflection instead of flickering. A dry car skips all
  of this.
- On the player's car, drops break up on the panels that face the rain. A height map of the assembled car gives the
  places, so body kits, scoops and spoilers count. These splashes are 2 to 4 cm wide and faint.
  At speed the bonnet and the windscreen take more, the rear window less.
- The water takes the light around it: the sky by day, street lamps and the car's own rear lamps at night.
- Splashes stop where the falling rain stops, below the authored tunnel and overpass zones. The car crosses
  such an edge front first.

The setting is kept in the `[enhanced_weather]` table of `config.toml`.

### F8 adjustments

Environment > Lens droplet size defaults to 0.5x, matching the smaller
Widescreen Fix preference. Set zero to hide lens water, or 1x for the previous
size. This changes only camera droplets. Rain, tyre spray and audio remain active.

Materials > Road reflection resolution improves image detail and geometry coverage.
Enhanced resolutions retain smaller reflected objects and cull the reflected mesh
rather than its main-view source box. Original resolution keeps the original
visibility thresholds. Existing capture filtering is unchanged.

## Variants

Three options in the gameplay settings let a mod change the rain (all hidden until a mod adds a value, [effect-variants-marks-rain.md](modding/effect-variants-marks-rain.md)):
**Rain splash variant** (splashes on the road around the player while it rains, which the game's own rain does not make), **Wet road variant**
(how strongly and how fast the road wets and dries) and **Rain drops variant** (the picture of the drops on the lens, a replacement of
`RAINDROPPC`). `nfsmw-2012-content` adds **NFS Most Wanted 2012** to each, made from the 2012 game's water pictures: the 2012 game has no
rain ([chameleon-rain-water.md](formats/chameleon-rain-water.md)).
