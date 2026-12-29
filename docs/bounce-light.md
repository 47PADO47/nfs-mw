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
   their shade than real sun does. Artwork with painted light brings its own brightness. A miss brings the ambient
   colour from above and middling, mostly shaded ground from below.
2. **History**: up to 32 frames, reprojected with the object motion and rejected on other surfaces.
3. **Blurs**: four passes at 1, 2, 4 and 8 cells that stay on the surface. The next frame's history builds on the first.
4. **Resolve**: a surface-aware step up to full resolution. It writes a factor on the authored ambient light: the
   measured light over three quarters of the light of open surroundings. Open ground gains a little, ordinary streets
   stay close to the authored level and closed-in places lose light. On dark nights only lamp light moves the factor.

The materials read the factor with `take_bounce_light` (`shadow_receiver.wgsl`) in the main view only. Mirrors and
reflection captures keep the even ambient light. Next to bounce light only 40% of ambient occlusion remains
(`AO_BESIDE_BOUNCE`): the rays already found the large occluders, and the full amount would darken corners twice.
Captures of the main view trace 24 rays and leave the history alone. While part of the ray scene still loads, the factor
is one.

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

**Light cache** (`light_cache.wgsl`, `gpu/bounce/cache.rs`): places remember the light that reached them, in a hash grid of
262,144 cells (8 MB). A cell is half a metre wide near the camera, twice that with each doubling of the distance, and belongs to
one of six directions a surface can face, so the two sides of a wall are two places. A path that comes to a cell with a
dozen samples ends there and takes its light. As that light holds every bounce after it, it goes on without end, and most
paths cost one ray. One path in four passes the cell at its first surface by and brings it new light. The rules:

- nearer than one and a half cells a path goes on by itself, or light would reach round corners;
- cars move, so nothing is kept for them;
- a path that was cut off brings nothing for its last surface, whose light is not all known;
- pictures drawn between the frames read the cache and add nothing;
- a jump of the sun's or the ambient light, as from a chosen hour, empties it. A cell without samples is free after 180 frames.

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
[vulkan-ray-shadows.md](vulkan-ray-shadows.md)); a reflected surface is still lit by the authored ambient light.

Limits: surfaces beyond the ray scene count as open, and glass and other blended surfaces take the light of
what lies behind them.
