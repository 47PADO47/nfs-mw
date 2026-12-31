# Bounce light

F8 > Lighting > **RT global illumination** (`bounce_light`, off by default). Needs the native renderer on Vulkan or DX12, started with *Ray Tracing* on or with
`BLACKBOX_RT_REFLECTIONS=1` or `BLACKBOX_RT_SHADOWS=1`. It uses the scene's own geometry, textures and lamps and no
extra assets.

The scene's ambient light is one authored colour: the same under a bridge, in an alley and on open ground. This pass
measures what reaches each surface instead.

1. **Rays** (`bounce_trace.wgsl`): one ray per half-resolution pixel and frame, spread by the cosine over the hemisphere
   of the prepass surface, up to 90 m. A hit is lit as the screen shows it: ambient and vertex colour, sun with a shadow
   ray, lamps with their shadow maps, lit signs and windows. Leaves pass on part of the sun on their far side. The part that
   sun and lamps add counts several times (`bounce_light_sun`), because the art shows sunlit surfaces much closer to
   their shade than real sun does. Artwork with painted light brings its own brightness. While paths are traced (`diffuse_bounces > 1`) with the enhanced sky,
   an upward miss samples the rendered sky (`bounce_sky.wgsl`: analytic atmosphere, the shared GPU `cloud_map` and ground
   fog, without the solar disk), scaled once per frame by `compute_sky_scale` (`bounce_sky_mean.wgsl`) so the
   cosine-weighted upper-hemisphere mean matches the authored ambient exposure while keeping directional colour from
   sunsets, blue shadow sides and clouds. With the original sky, and with a single bounce, a miss brings the flat ambient colour from
   above; in both modes downward misses bring middling, mostly shaded ground.
2. **History**: up to 32 frames, reprojected with the object motion and rejected on other surfaces.
3. **Blurs**: four passes at 1, 2, 4 and 8 cells that stay on the surface. The next frame's history builds on the first.
4. **Resolve**: a surface-aware step up to full resolution. It writes a factor on the authored ambient light: the
   measured light over three quarters of the light of open surroundings. Open ground gains a little, ordinary streets
   stay close to the authored level and closed-in places lose light. On dark nights only lamp light moves the factor.

The materials read the factor with `take_bounce_light` (`shadow_receiver.wgsl`) in the main view only. Mirrors and
reflection captures keep the even ambient light. When directional sky misses are active, `resolve` tags the output alpha
with `2.0` so `world_environment` skips the unoccluded spherical-harmonic skylight and buildings do not leak sunset tint
through walls. Next to bounce light only 40% of ambient occlusion remains
(`AO_BESIDE_BOUNCE`): the rays already found the large occluders, and the full amount would darken corners twice.
Captures of the main view trace 24 rays (with path tracing 24 divided by the bounces: 12 or 8 paths) and leave the
history alone. While part of the ray scene still loads, the factor is one.

| Setting | Default | Meaning |
|---|---|---|
| `bounce_light_strength` | 1.0 | Share of the measured light in the result |
| `bounce_light_sun` | 3.0 | Gain on reflected sun and lamp light |
| `bounce_light_floor` | 0.5 | Darkest factor: original artwork already has shade painted in |

## Path tracing

**Path tracing** is the fifth choice of *Ray Tracing* in the menu, the panel and the launcher: everything the fourth one has, with
`diffuse_bounces = 3`. The quality presets leave it alone.

The surface on screen starts a path (`diffuse_path.wgsl`). Each surface it comes to adds its lamps, its sun with a shadow
ray and what it glows with by itself, and sends the path on, up to three surfaces far. The amounts are linear light, and a
surface passes on what its diffuse colour reflects. A path that leaves the scene takes the light of open surroundings; art
with painted light ends it. No ambient light is added at a surface, which is the difference to the single bounce: under a
canopy light has to find its way in. History, blurs and the last step are the same as above.

**Light cache** (`light_cache.wgsl`, `light_cache_key.wgsl`, `gpu/bounce/cache.rs`): places remember the light that
reached them, in a hash grid of 262,144 cells (13 MiB, 52 bytes per cell). A cell is half a metre wide near the camera,
twice that with each doubling of the distance, and belongs to one of six directions a surface can face, so the two sides
of a wall are two places. Each cell stores both the total arriving light (for secondary path termination) and the
indirect component alone (without direct sun and lamps, for reflection hits). A path that comes to a cell with a dozen
samples ends there and takes its total light. As that light holds every bounce after it, it goes on without end, and most
paths cost one ray. One path in four passes the cell at its first surface by and brings it new light. The rules:

- nearer than one and a half cells a path goes on by itself, or light would reach round corners;
- cars move, so nothing is kept for them;
- a path that was cut off brings nothing for its last surface, whose light is not all known;
- pictures drawn between the frames read the cache and add nothing;
- a jump of the sun, ambient light or sky state (as from a chosen hour or weather change) empties it. A cell without
  samples is free after 180 frames;
- leaving a world empties it (`forget_world_light`).

| Setting | Default | Meaning |
|---|---|---|
| `diffuse_bounces` | 1 | Surfaces light is followed over: 1 the single bounce above, 3 path tracing |
| `diffuse_paths` | 1 | Paths per half-resolution pixel and frame: 1, 2, 4 or 8 |
| `diffuse_artistic` | off | Bounced light keeps more of the shade that is painted into the art |
| `diffuse_cache` | on | The light cache |
| `diffuse_regeneration` | off | AMD Ray Regeneration in place of the history and the blurs |

**AMD Ray Regeneration** (`gpu/bounce/regeneration.rs`, `gpu/ffx/denoiser.rs`) is an experiment for a Radeon under Direct3D 12.
It needs `amd_fidelityfx_denoiser_dx12.dll` 1.2.1 from the FidelityFX SDK beside the loader of [upscaling.md](upscaling.md).
Without it, on other cards and after an error the history and the blurs stay. In two tests with a moving camera its light was
further from the settled picture than theirs, so it is off.

Reflections and the sun's shadows are the ray-traced ones of the choices before it ([vulkan-ray-reflections.md](vulkan-ray-reflections.md),
[vulkan-ray-shadows.md](vulkan-ray-shadows.md)). While path tracing (`diffuse_bounces > 1`) is active:

- reflection hits on roads and cars (`ray_paths.wgsl`) share the light-cache addressing (`light_cache_key.wgsl`)
  and evaluate hardware ray-traced sun visibility, ray-traced shadows for up to 16 of the local lamps and headlights
  that reach a point, those that would light it most first (`rt_local_lights.wgsl`, using a 256-bit `local_shadow_mask`), and the cached indirect light beside the authored
  ambient;
- diffuse paths (`bounce_trace.wgsl`) also trace hardware shadow rays for up to 16 shadow-casting local lamps/headlights per surface,
  the brightest there first,
  and pick up display-scaled self-emission from neon/lit signs (`WorldEmissive`), night-lit architectural windows
  (`WorldWindow`, matching `window.wgsl`'s room selection analytically), and emissive vehicle lenses (`Glossy`
  headlamps and brake/tail lamps);
- smooth glossy/chrome car surfaces, architectural windows and rain-wet asphalt chain up to `diffuse_bounces` (2 or 3)
  specular bounces iteratively before falling back to the environment probe.

**Glass and blended surfaces.** Windows that are part of the depth prepass take the bounce factor like the walls round them.
Blended car glass lies in front of what the depth buffer holds, so it looks up the light cache itself, or traces one probe
ray where the cache knows nothing. With path tracing car glass is also part of the ray scene: reflections show it with a
share that grows at grazing angles, together with what lies behind it, and sun and bounce rays pass through it. Without path
tracing `ray_reflection.wgsl` shades every hit, as before.

Limits: surfaces beyond the ray scene count as open, and glass is the only blended surface these rays can hit. Glowing sign
artwork is in the ray scene for the other choices ([vulkan-ray-reflections.md](vulkan-ray-reflections.md)); paths go
through it.
