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

F8 > Rain and puddles > **Rain Style** picks the falling rain, as does `set rain_style original|current|new`. Rain amount
sets how much of it falls.

- **Original**: the original's 350 drops in the seven metres around the camera, also without the enhanced wet surfaces.
- **Current**: the first enhanced model (`weather/shower.rs`), kept for comparison and described further below.
- **New**, the default (`weather/downpour.rs`, `rainfall.wgsl`):
  - Every drop has a fixed place in the world. The camera only picks which part of the rain it sees, so neither turning nor
    driving moves a drop. A unit test covers this.
  - Drops fall at 7.5 to 11 m/s by size, somewhat faster in a storm, and drift with the wind.
  - A streak shows how its drop falls through the world: down, with one slant that all drops share. A storm's wind makes about
    9 degrees of it. A fast car adds at most 10 more, eased in, so that streaks never fan out from the point it drives to.
    The camera has no say in it, and streaks are as long at full speed as at rest. Speed shows in how the drops pass.
    Perspective spreads plumb lines when the camera looks down; the picture keeps a third of that.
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

The Current style works as follows. Its drops fall in three layers, up to 50 m away.

- A streak is what a drop passes in the 1/21 to 1/15 of a second that an eye holds it, about half a metre as in the original.
  Drops fall at 7 to 10.6 m/s by size, lean with the wind and, as seen from a moving car, with its speed.
- Rain reads as snow when its streaks are short, wide, white or few. A streak is therefore long and as thin as the picture
  can show, and what a drop does not fill of that width makes it fainter. Its light is that of the air, not white, its line is
  even, and one that would be a dot, as it points at the camera or is too far away, is not drawn. Few fall close to the camera.
  In a turn motion blur widens every streak, so only the longer ones are drawn.
- At its real pace a car at 100 km/h would only meet rain from straight ahead. The rain is met at no more than 10 m/s; above
  that, it is carried along with the camera. Streaks and their motion agree, tilt gradually and still come from above.
- A look back or a cut to another camera does not change the streaks: the camera's speed only changes at a car's pace.
- One wind (`weather/breeze.rs`) turns slowly and has gusts. It grows from a breeze in light rain to about 7 m/s in a storm
  and also leans the splashes of a mod's rain splash variant.
- Light rain is many fine drops, mostly far away. A storm has nearly twice as many, larger and longer ones.
- Behind the drops hang soft sheets of rain, 20 to 85 m away: hardly there in light rain, plain in a storm.
- By day, rain hardly shows against the sky. At night the street lamps and the player's headlights light it.
- None fall under an authored tunnel, overpass or garage, but those beyond its mouth stay visible.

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
