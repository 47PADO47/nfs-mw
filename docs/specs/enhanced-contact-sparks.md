# Enhanced wall contact effects

Enhanced is the default collision style for the native renderer. Select it in Video or F8, or set
`spark_style = "enhanced"`. The collision particles toggle still controls all styles. The PC and restored
choices keep their existing behaviour. No optional packs, textures or mod libraries are required.

For each body, choose the strongest enhanced contact in each simulation step. A closing impact produces
one short burst. Sliding sustains emission in proportion to travel and normal impulse per unit mass.
Rapid repeated contacts share a cooldown. Releasing the wall stops births immediately. A hard chassis
impact while sliding on asphalt, concrete, stone or metal throws a low fan. Ordinary tire contact alone does not produce hot fragments.

Most metal fragments are fine, short-lived grains. A few denser, hotter fragments persist between
bursts. Masonry adds powder, and wood sheds dull flecks. Most grains skim the face, with some
leaving at wider angles. Drag, gravity and a damped bounce against scene geometry separate the trails.
The grains fade from ivory through peach to dull red. Camera-relative motion stretches them over a
short exposure. Only the largest have individual halos. A bounded pool, a distance cutoff and reduced
density on distant cars limit the cost for traffic.

These are artistic choices for this project. The trigger uses the existing solver results without
changing handling or audio. It keeps the installed non-spark effects for object and ground callbacks.

## Shared impact response

Use one visual event per moving pair. Resolve the contact material from the actual shape and its
surface family, falling back to the prop material. Vehicle hits and loose debris use the same
short exposure as wall grains. Let fragments inherit some common motion. Light plastics shed
dull chips and glass glints as it tumbles. Soft surfaces make dust. Suppress incandescent grains
on nonabrasive materials. Preserve independent damage, breakage and audio sequences.

Vary the scrape rate by distance under load. Follow the measured point between nearby ticks
without bridging gaps. A hot rebound may shed short, dim fragments once. A hard metal strike
briefly shows a white core. Warm reflected light fades rapidly near the contact and uses only
free local light slots. Limit the total particle count even during multiple simultaneous hits.

## Material selection and controls

For moving objects and loose debris, consult the same source-owned hit, detachment and
scrape links as Original PC before emitting. Keep hot fragments separate from dust,
glass and wood. A non-metal fragment sliding on a hard road must not inherit metal
sparks from the road alone. Preserve the freer sliding response for vehicle walls.
Check scripted object emitters independently of solver callbacks. Keep their timings,
tracking and non-spark effects when changing the appearance of sparks.

Enhanced exposes independent percentages for impact and scrape quantity, streak length,
brightness and reflected light in the vehicle effects panel. Defaults are 100 percent.
At that midpoint the two emission rates, brightness and contact light match the original
Enhanced sliders at 200 percent. Length matches 105 percent. Load unversioned settings
on their old scale and save subsequent changes on the new scale with version 2.
Bounds and a reset keep these choices independent of graphics quality presets.

Only the spark textures and their accompanying hit glow are removed from an eligible
collision group. Retain the remaining emitters. For scripted scenery groups the replacement
uses the original emitter's velocity, lifetime and stop events. Preserve the glass-specific
cool tint, replace animated sparks too and keep dust and debris. An impact rate change
affects newly started bursts. Zero length gives point glints. Zero brightness leaves the
separately adjustable illumination alone. Values range from zero to 200 percent.

### Opening collisions

The opening runs contact physics while the normal world update is suspended.
Carry the selected impact and scrape tuning into each scene tick. Sweep enhanced
particles against the resident collision world after advancing them so a grain can
rebound or split instead of going through the road. The comparison shows a wide
fan persisting as the cars separate. Let the heaviest hot grains glow for up
to another 0.45 seconds in the opening, proportional to the same mass estimate
that determines their radius [host choice]. Use the same material filters,
camera distance, pair merging and particle limits as in gameplay. Broken vehicle
parts and glass effects use the separate vehicle sequencer.
