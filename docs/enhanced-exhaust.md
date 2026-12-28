# Enhanced exhaust appearance

The native renderer can replace the installed flame sprites with a small animated
volume at each original exhaust marker. `enhanced_exhaust = false` retains the
original path. `exhaust_flames = false` disables either appearance.

It is **on by default**, also for a profile that never chose it. **Options > Video > Advanced > Enhanced Exhaust** turns
it off (the row is there on the native renderer only, and needs Exhaust Flames on). The **Original PC** visual style
turns it off too, and **Enhanced** turns it back on. F8 exposes both
switches; snapshots and the normal settings file retain them independently of the
global graphics style and quality. The console accepts `set enhanced_exhaust on`
and `set enhanced_exhaust off`. The environment override is `NFSMW_ENHANCED_EXHAUST`.
Other renderer backends retain the installed sprites.

## Reference and adaptation

The visual starting point is [mattatz/THREE.Fire](https://github.com/mattatz/THREE.Fire),
MIT, revision `3f558dde15d814af504d5e36a8a7a93097fa9187`. Its animated example and
`FireShader.js` supply the actual flame construction: a radial/height lookup,
three octaves of advected simplex turbulence, and integration through a bounded
volume. `assets/effects/three-fire.png` is its unmodified `Fire.png` (64x128 RGB).
This is independently licensed media, not an asset extracted from a game.
The lookup's exact bytes are reviewed in the media fingerprint allowlist.

`libs/blackbox-gpu-passes/src/shaders/flames.wgsl` ports that shader to WGSL.
`flame_noise.wgsl` ports its Ashima Arts/webgl-noise simplex implementation (MIT).
The crate retains both license texts. New integration changes are:

- Original marker +Z maps to the reference flame's +Y; dimensions suit car exhausts.
- A white spindle is surrounded by a thin cyan reaction front and
  honey-coloured filaments. Separate shift and lift-off flashes keep their own palette.
  Ignition and release displace a short, expanding pocket of gas. The pocket
  rolls downstream, lifts and breaks up, then fades even when NOS stays on.
  A short tap cannot stack a second pocket over the first. The sampled radial lookup supplies emission density.
  The more diffuse outer gas contributes light around the dense jet.
- A common downstream coordinate transports the large eddies, shear and fine
  detail. The nozzle stays fixed. Slow variations in pressure affect the whole
  jet. Small fluctuations travel with the gas. Each ignition changes the seed.
- The cosmetic load estimate combines throttle, rpm relative to idle and redline,
  positive boost and gear changes. NOS pressure follows load, rising quickly
  and decaying after release. A short memory of the previous load sets the size
  of an existing shift or lift-off flash even after the throttle closes.
  Boost alone never starts a flame. Garage previews use nominal full load.
- Integrate the emitted light and attenuation together across each ray segment
  to avoid overexposing the core on end-on views.
- Actual NOS-burning and existing backfire events control activation. Exponential
  response uses simulation seconds, independent of render frame rate.
- The unit box is intersected analytically; 24–64 integration samples cover only the
  visible interval. Completed reverse-Z scene depth clips every ray, including
  opaque surfaces inside the box. The camera can be inside the volume. Samples
  outside the height or conservative turbulent-radius bounds skip noise evaluation.
- Bright scenery transmits through the gas according to its optical depth,
  with coverage capped by the visible emission. This preserves the flame colour
  over sunlit asphalt without dimming the world when brightness is zero.
  Fog attenuates both terms. The pass preserves destination alpha.
  Separate per-view inverse matrices prevent mirror/capture camera contamination.
- The flame body follows its exhaust marker. It does not leave sparse world-space
  particle samples behind a fast car. The original sprite simulation remains
  available when switching appearances.

[Pyrotechnique](https://github.com/elodin-sys/pyrotechnique), Apache-2.0,
revision `347d21543c58554f452fb8b4c9d4efa302fececf`, was evaluated for its layered
rocket plume and deterministic comparison workflow. No code or assets were copied.
The rocket plume was not selected as the car flame's visual target.

## Street race flame

The flame type Street race replaces the steady jet with burning gas that shoots out of the pipe, flares and tears apart.
Its shader, `fireball.wgsl`, is this project's own work and uses neither the THREE.Fire
lookup nor the simplex port. The visual target is the nitrous of early 2000s street racing films.

- Gas leaves the pipe at about 18 m/s and is braked by the air. Its age at any point of the path follows from that drag,
  so one frame shows about a tenth of a second of combustion and nothing in it repeats a few frames later.
- Fuel, direction and the point where the stream breaks up are drawn at random as the gas leaves and travel with it.
  Bursts, gaps, kinks and loose tongues run down the flame instead of a pulse of its size.
- Detail comes from a 64-voxel tiling noise volume in coordinates that move with the gas: streaks near the pipe, folds
  where it slows. It burns in thin sheets where it meets air. Old gas is thin, so the hot stream shows from behind.
- The path is a quadratic curve in world metres. Air across the pipe stops the gas sooner and sweeps it back, air along
  the pipe draws it out. Rear and side pipes therefore need no separate shapes.
- Ignition is a short, larger blast. After release the last gas leaves the pipe and burns out. Both run on the
  picture's clock, so Speedbreaker slows them.
- `Fireball::supply` is the shader's fuel function on the CPU. The light on the road and the bodywork, the sparks and
  the smoke follow it, so they flicker with the flame.
- Sparks and puffs of gas come with ignition and the hardest bursts, a last puff with the release.
- Pipes closer together than 24 cm share their gas: a quad exhaust burns as two broad flames.
- Wall and road contact, refraction and brightness adaptation work as for the jet.

All fireballs of a view first add up in a floating-point picture of their own. It is then toned, bent and laid over the
scene once. Blending them one by one would let the thin edge of one stream dim the bright core of its neighbour, which
leaves an outline between them. The ray march always covers the whole length of the flame, so the hot part at the pipe
also shows from straight behind.

Three colours run along the flame: the stream at the pipe, the fire it bursts into and the last wisps that tear off.
Street race (blue, pale yellow, orange) is the default set.

Dynamic makes the flame vary by itself: it grows while the nitrous is held and with the load of the engine, stretches,
narrows and bends more with speed, swells slowly, starves and sputters when the bottle runs out, and starts with a blast
of a different strength every time. The other sliders stay the middle of it; at 0% the flame burns exactly as they say.

Race opponents burn in the player's style too, each in the next set of colours, slightly different in size and with half
the smoke. Beyond 60 m theirs leave out smoke, sparks and contact, beyond 200 m they are not drawn. The two spare light
slots go to the player's flame, or to the nearest opponent's while the player's is out. Police cars keep the original flame.

It has its own settings, `StreetFlame`, and the jet keeps its own, so switching the type changes neither. Everything is
relative to 100%. The gas always leaves along the pipe; rise, wind and turns grow with the distance from it. The
`[street_flame]` table also holds the chosen type, because versions without this flame refuse a whole
`[exhaust_style]` with values they do not know but keep tables they do not know. A `[fireball_exhaust]` table of an
earlier build is read once and left alone.

## Heat, reflections and combustion

- Capture a small region of the rendered scene before drawing the jets. Shift
  the scenery behind the hot gas along moving eddies. Reject foreground
  samples and let distortion outlive the luminous part of the gas. Use the
  same region for local brightness adaptation. Unsupported targets retain
  depth-clipped flames without refraction.
- A brief pressure surge at ignition gives way to independent, continuous
  outlet pulses. Gas disperses faster in crosswinds. Existing high-load shifts
  and pops can shed a few cooling, gravity-affected particles.
- The near-field lights aim back toward the outlet collars as well as down
  the road. They use the renderer's material response for paint, reflective
  metal and wet roads.

## Scope and checks

F6 > Exhaust first asks for the flame type and then shows the settings of that type. The rest of this section is about
the jet. It has Default, Compact and Aggressive as starting points,
root/tail tints, length, width, brightness, density and motion controls. Edited
values show Custom. Default uses root RGB 90/200/255 and tail RGB 247/228/172.
Either previous exact default pair in legacy car presets follows the new default
on load. Other saved colours are kept.
The eight controls use release-relative percentages from 0 to 200.
Default length is 130%, brightness 135%, flow 118%, turbulence 97% and
motion response 115%. Width, density and curl start at 100%. Their approved authoring baselines are length 64,
width 62, brightness 150, density 137, flow 155, turbulence 45, upward curl 27
and motion response 200 in the earlier experimental scale. Resolution to those
units happens only when producing the effect. Settings store the new relative
percentages. Earlier experimental exhaust settings must be cleared rather than
interpreted as relative values. Reset exhaust restores the default percentages and
the baseline colours. Zero length, width, brightness or density hides the plume.
Changes use the garage's live appearance transaction without
respawning the car. Shape and motion use a shared `[exhaust_style]` settings
table, saved after a control edit is released. Switching cars and loading car
presets retain that shared style. Car presets store root/tail colour overrides;
older records with shape fields remain readable, but those fields do not replace
the shared style. F8 retains the global enhanced-exhaust switch.
These cosmetic settings do not change NOS power or original career purchases.
Preview flame animates the cosmetic effect while F6 freezes the world. Closing
F6 removes the preview; it never changes the physics NOS state or consumes NOS.

The tip has a damped response to heading changes, residual acceleration and bumps.
Forward acceleration also makes a small, bounded length change. Teleports reset
motion history. Heat rise, relative airflow and motion feed one displacement
vector, projected perpendicular to each pipe and bounded relative to flame length.
One quadratic centreline keeps the first 35% straight and bends the remaining
plume progressively. Damped angular velocity drives lag relative to each pipe's
jet direction. Sharp turns increase that lag; it responds promptly and settles
more gradually. Turn/bump displacement is capped at 55% of flame length, with
the combined bend capped at 65%. The nozzle remains fixed. Proxy bounds grow
without enlarging the visible flame.
Speed adds a smooth length stretch capped at 12% and reduces upward lift.
Side exits retain their original pipe direction at the root. Speed-dependent
airflow perpendicular to each jet sweeps the outer plume rearward. Heat rise
and this airflow share the same curve, rather than applying separate bend profiles.
Turn/bump response strength also controls this airflow bend.
The visual phase, activation envelope and damped motion update every render
frame using interpolated car poses and the world's scaled animation delta.
Speedbreaker therefore preserves slow motion without fixed-physics-tick stepping.
Ignition, NOS state and original particles remain on their original physics clock.
Neutral colours preserve the reference shading. Custom hues recolour the
emission density instead of filtering individual texture channels; blue,
purple and white therefore keep their flame body. Scene colour treatment still
applies to the result, just as it does to the rest of the car.

Resident collision is sampled along six centreline segments and four surrounding
paths per pipe. The first hit supplies a local clipping plane with a six-centimetre
soft fade; the confined flame broadens slightly near contact. Queries include
the installed blocking barriers and solid faces, skipping excluded scenery groups
and one-sided barrier backs. This is a local plane approximation, not a fluid solver
or multi-surface collision simulation; it depends on resident collision accuracy.
A small flickering additive glow projects onto the contacted surface through a
5x5 collision-sampled grid. Missing samples do not form triangles, reducing glow
across edges and gaps. The patch follows the flame palette and proximity. For a detached pocket, five
rays trace from the pipe to the far face of the gas volume instead. A hit clips
the gas without adding another surface patch.
For unobstructed jets, two spare light slots can illuminate the road. If
available, up to two more light the pipe rims and lower bodywork. Separated
outlets take priority over adjacent tips. The transient cloud spends no light
slots. These short-range lights follow the visible volume's position, size,
palette and pressure. They spend no shadow slots and yield to existing lights.

No engine power, fuel, sound triggers, bloom settings or rain effects change.
The refraction pass uses a cropped colour copy and reverse-Z depth. Its
offset is capped at four internal pixels. The effect fades with distance
and disappears with zero turbulence. A driven shift or lift-off pop with
sufficient recent load can shed a staggered spray of 8–12 embers on a shift
or 5–8 on a lift. The jet spreads them through air moving in the car's wake.
They cool under drag and gravity, and continue after the flash has died or
nitrous has been reapplied. At most three sprays can coexist. Setting Backfire variation
to zero disables embers. Stationary garage preview buttons never trigger them.

## Transient backfire appearance

Enhanced shift flashes and lift-off pops have separate event-driven envelopes.
The installed shift eligibility and the existing sound-pop/console triggers remain
unchanged; the original sprite path retains its original timing. Enhanced flashes
have a fast attack, expansion, turbulent breakup and decay. Shift flashes are
larger and longer than individual lift-off pops. Variation is seeded once per
event and pipe, never regenerated per frame. At most three flashes overlap per
pipe. Held NOS suppresses new bursts. Displaced gas keeps a cool tint at
ignition and becomes a translucent grey as it mixes with surrounding air.
Its colour and opacity respond separately to the brightness behind it.
The hot jet itself keeps the configured root and tail colours.

The same licensed lookup and noise render each flash, with a warm luminous core,
orange edges and a small cooler root. Airflow and turn lag affect the short outer
plume; buoyant rise is weaker than for sustained NOS. Wall clipping and surface
glow are reused. Physical and presentation clocks keep separate event timelines
so Speedbreaker can show smooth, slowed flashes. A new burst enters the render
timeline at its actual physics age. A shift or pop on the last tick of a long
frame therefore gets its first sample without being aged by the entire frame.

F6 > Backfire supplies independent root/tail colours, size,
brightness, duration and variation (100% defaults), plus one-shot shift and pop
previews. These controls persist in a shared `[backfire_style]` table, separate
from NOS colours and car presets. Preview uses wall-clock time while the garage
freezes physics and never fires a gameplay pop or consumes NOS. Runtime quality
and cost require driving feedback; a successful release build is not visual proof.

Synthetic checks cover marker direction, frame-rate-independent activation,
release/reset, the original fallback, and settings round-trip. The GPU regression
checks visibility and opaque depth clipping. The ignored installed-game check
`installed_enhanced_exhaust_drives_and_captures_original_and_reference_flames`
engages NOS through the real driving input and captures matched original/enhanced
rear and side views of an upgraded M3 GTR. `NFSMW_EFFECTS_CAPTURE_DIR` optionally
receives captures. `NFSMW_EXHAUST_LOOK` (the name of a colour set, such as `Street race`) captures the street race flame, `NFSMW_EXHAUST_HOUR` sets the hour
and `NFSMW_EXHAUST_FLANK` films the sequence from beside the car. `NFSMW_EXHAUST_SEQUENCE` adds a fixed-camera hold, shift and
release. `NFSMW_EXHAUST_DRIVE_SEQUENCE` adds a chase run. `NFSMW_EXHAUST_4K`
overrides the capture resolution to 3840x2160. `NFSMW_EXHAUST_DEFAULTS` uses
factory exhaust sliders. `NFSMW_EXHAUST_WET` forces the wet road for static views. Use `NFSMW_EXHAUST_CAR` for a
specific installed car folder and `NFSMW_EXHAUST_KIT` for a zero-based index
into its non-stock body kits sorted by label.
`NFSMW_EFFECTS_MODS_DIR` optionally opens the install through the normal mod loader
and applies the selected profile's graphics, paint, sky, detail and world settings
at 1920x1080. Set `BLACKBOX_PROFILE_DIR` to an isolated profile for comparisons;
capture-setup.json records the loaded mod IDs and resolved graphics request.
Test success does not establish artistic quality, tunnel lighting, temporal
upscaler stability or a high-speed route performance result.
