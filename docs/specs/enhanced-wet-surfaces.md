# Enhanced wet surfaces

Independent authored-material extension; not original-game parity.

## Inputs and eligibility

- Explicit saved Enhanced wet surfaces switch. Original PC style disables it; Enhanced style enables it.
- Roads, sidewalks and squares are the authored reflective normal-material family, which this and the next section
  describe. Existing specular red, diffuse alpha and
  vertex alpha remain reflection eligibility factors. Pools expand nonzero eligibility toward full water
  reflectance because the original mask already attenuates a nonphysical additive reflection. Zero mask
  regions remain excluded. These channels are not depth or roughness maps.
- Upward-facing geometric normals gate film and pooled water. Slopes and walls, and every other material, follow
  "Scenery" below.
- Dampness retains the original elapsed-time recurrence. A separate pool history builds after saturation,
  responds to rain amount, and drains after rainfall. Pausing freezes both histories and ripple motion.
- The Environment wetness override sets both histories for comparison without destroying stored history.

## Spatial response

Two smooth world-space noise scales approximate irregular patch coverage. They do not identify actual low
spots, drainage, curbs or puddle depth. The same integer lattice hash and smooth interpolation define CPU
wheel-contact coverage and GPU coverage. GPU edges widen with the pixel footprint to suppress distant aliasing.
The renderer receives the flat pool threshold from the wheel-contact implementation. Each driven or traffic tire samples three equal strips across its steered tread and emits at the wet centroid. The fragment shader can also offset the edge with visible receiver curvature. Contact queries use the collision normal and lack per-texel material masks. On paved contact the near-wheel sheet breaks into detached mist as its deposited sections age.
Coverage is independent of camera motion and time. Patch size and coverage are advanced controls.

Damp asphalt darkens in an approximate linear-light domain. Pooled water smooths the tangent normal toward
its geometric plane. A water-like Fresnel response increases reflection at grazing angles. Film samples a small
spatial filter of the existing capture; pools retain finer detail. Small world-space oscillations affect the
water normal during rain and fade below the pixel footprint. This is a cheap ripple approximation, not drop
impact simulation. It does not introduce UV offsets that pretend to correct reflection parallax.

The authored renderer and projected capture remain display-encoded. The extension decodes/encodes its local
lighting calculation with a 2.2 power approximation; it is not an HDR radiance capture or a full PBR conversion.
Enhanced mode bypasses the capture-wide blur: film filtering happens at the receiver and pooled water
retains the original capture detail. The original mode keeps its fixed blur unchanged.

## Sheltered roads

The joined city's (Palmont's) tunnel and garage zones and its road network say which stretches of road have a roof.
When the city joins, `carbon/shelter.rs` walks its roads through those zones and stores each roofed stretch as straight
pieces: the two ends with their heights, how far in from the open each end is along the road (through junctions, up to
60 m), and the width of the zone there. Of roads above each other only the lowest is under the roof. Nothing is listed by
hand, and this game's own roads are left as they were.

The renderer takes the 32 pieces nearest to the camera (`RenderBackend::set_sheltered_roads`). The road shader scales film
and pools by how far in a point is: full wetness at the mouth, a ragged end some car lengths in, dry from about 30 m. A
point more than 3.5 m above or below the piece is not on that road; a garage's floors count to 8 m. Without pieces nearby the cost is one distance test.

## Scenery

`rain_film.wgsl` wets what is not a road: the lit world and tree materials, the plain normal-mapped family, the steep parts
of the reflective one and the walls around authored windows. It runs only in the main view, on opaque and cutout draws,
while the switch is on and the dampness is above zero. Dampness, standing water and drying are the road's own values, so
everything dries together. In dry weather and in the original look each shader tests one uniform and changes no pixel.

What a texture shows decides how it takes water. `materials/rain_finish.rs` reads that from words in its name, and it
travels in the fraction of `TextureVariation::layer_code`:

- **Porous** (the rule: concrete, brick, rock, soil, bark): evenly darker, a little more saturated, a faint sheen. Near-white
  parts of level ground, mostly painted lines, have no pores and keep their brightness.
- **Hard** (metal, paint, plastic, tiles, signs): hardly darker, with a tighter reflection of lamps, sun and sky.
- **Plant** (grass and all leaf materials): slightly darker, a very faint sheen, no lamp highlights. Crowns darken by one factor
  and lighten a little where one looks along them, without looking for a roof: they overlap over much of the screen.
- **Never**: water, neon, lamps and backdrops.

The look is deliberately plain: even, without tracks, patches or puddles, so that a wet wall reads as damp and not as painted.
Upward faces take the full dampness, walls about three quarters of it and undersides none. After the rain level ground dries in
patches.

The sheen follows the brightness of the picture, so dark gaps stay dark, and fades with distance on rough ground. Colourful
ground is leaves, grass or soil and takes less than half of it, or it would turn pale and look dry beside a wet road. Along the
surface the reflectance stops at about a third of the finish's gloss: a rough film is no mirror. Dark, colourless
level ground is asphalt and shines up to twice as much: a road's mesh ends at its edge line, and the shoulder beyond it is part
of the grass strip's picture, so the gloss eases off there towards the soil. The film
reflects a smooth sky of the horizon colour, which is darker near the horizon where buildings and trees stand; it is no
picture of the surroundings, so neon signs do not show in it. Normal variance inside a pixel widens the highlights, and nothing
moves with time, so they do not sparkle. Normal-mapped scenery stretches lamps towards the eye on level ground as the road
does; the plain world material shows a simple, broad highlight, because the longer code slowed that shader even in dry weather.

### Paving

Sidewalks, plazas and lots of the reflective family take the road's own path (`wet_surface`): its film, its lamp streaks and its
traced puddles. Their slabs darken evenly, more than asphalt, under a dull film that follows the brightness of the picture. That
film's reflectance is capped low: it is not traced, so near grazing angles it would mirror the open sky and turn the slabs white
between puddles that show the darker street. `paving_pool` in `wet_ground.wgsl` adds a few small, shallow puddles, in worn low
spots and rather in the dark lines of the picture, which are cracks and joints. They have no bank but thin out into the slab, and
reflect at most about half. After the rain the film dries from the high spots first. Colourful texels are leaves or grass on the
ground and take neither. It needs `road_drainage` like the road's drainage; without that option paving keeps the plain patches.

The tunnel, garage and overpass zones of the region data are the roofs (`RenderBackend::set_rain_roofs`, the 16
nearest within 250 m): scenery below the ceiling is dry from five metres inside the outline, and above it wet. Awnings, canopies and porches are not
in that data, so the ground under them gets wet.

## Contact effects and limits

Player, traffic and police tyre effects keep authored surface groups and speed/slip limits. Enhanced mode
scales emissions using persistent dampness and local patch coverage, so spray can continue after rainfall.
Existing actor shelter checks suppress spray under cover. Drying does not depend on reflection quality.

There is no measured rain-exposure map, only the authored roofs. Visual water history is global: procedural puddles can therefore
appear on eligible sheltered roads of this game's own city; those of a joined city dry (below). Per-actor shelter is conservative and does not prove the surface is dry.
Rendered material eligibility and collision surface groups come from different original data; their boundaries
can differ. No claim of physically simulated drainage or exact contact-to-pixel agreement is made.

## Enhanced road reflections

Perspective main views snapshot opaque colour and reverse-infinite depth after opaque cars and before
transparent scenery, particles and UI. Eligible reflective road materials are redrawn against the unchanged
depth buffer. Deterministic world-space steps and seven crossing refinements trace the receiver's
water normal up to a configurable range (320 m by default, 80-800 m). Step counts scale with range
(96-480 samples), preserving the previous sampling density instead of stretching sparse samples.
The final 65% of the range blends smoothly into the environment by default; the advanced blend control
allows 10-90%. Screen-edge blending spans 9% of the image. These controls persist with appearance settings.
Longer ranges increase GPU cost and cannot recover hidden or off-screen geometry.
The ray origin bias grows with the receiver pixel footprint to avoid hitting its own depth texel on distant roads. Depth discontinuities, screen edges and the distance limit fade or reject hits.
Pixels the mask leaves with zero reflectance skip the march and use the environment cubemap alone, which they
weight by zero. A small threshold is not used: over a dark road, a reflectance under 1% still shows once encoded. Misses sample the current environment cubemap by reflected world direction. Film uses a small spatial filter;
pools retain detail. There is no frame history, ray jitter, ray tracing or game-asset dependency.

The base draw uses disabled ray controls and the static sky environment, preventing snapshot and cubemap feedback. Foreground depth prevents
the receiver redraw from overwriting cars. Original materials, orthographic views and explicit material
reflection textures retain their existing path. The game skips the old projected capture in enhanced mode.
The original road detail/resolution controls therefore apply only when the enhanced path is off. Turning road
reflections off still suppresses reflection contributions; dampness and surface darkening remain independent.

Screen rays cannot reflect hidden or off-screen objects. The local environment is an approximation across
sloping roads and distant receivers, and can update at its configured capture cadence. Transparent objects
are absent from the ray snapshot. Streaming limits still apply. No exact multi-bounce or off-screen parallax
claim is made.

## References and provenance

Conceptual references only; no source code copied:

- Sebastien Lagarde, [Water drop 3a](https://seblagarde.wordpress.com/2013/03/19/water-drop-3a-physically-based-wet-surfaces/):
  porous wet-surface darkening and layered water response.
- [Water drop 3b](https://seblagarde.wordpress.com/2013/04/14/water-drop-3b-physically-based-wet-surfaces/):
  separate dampness and accumulation, material-parameter approximations.
- [Water drop 4a](https://seblagarde.wordpress.com/2013/09/08/water-drop-4a-reflecting-wet-world/):
  angle-dependent reflection and rough-surface filtering.

These articles are references only, with no assumed permission to copy their code. The lattice hash,
coverage, history integration and WGSL implementation here are independently authored approximations.
