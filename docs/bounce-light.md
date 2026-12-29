# Bounce light

F8 > Lighting > **RT global illumination** (`bounce_light`, off by default). Needs the native renderer on Vulkan or DX12, started with ray tracing enabled in the game or with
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

## Diffuse path tracing

Choose **Diffuse path bounces** under RT global illumination. The one-segment option runs the original gather above.
Ultra selects three segments for enabled GI. The other budgets select one. Lowering the ray tracing mode or switching
off GI still disables the pass. Changing the number of paths, segment count or artistic mode invalidates the history.

At two or three segments the rasterized first surface starts a path. Each subsequent triangle can return sun, lamp and
emitted light and scatter a new direction on the incident side. Contributions travel back through the product of
diffuse reflectances in linear light. The cosine sampling distribution cancels the Lambertian cosine and pi terms.
A miss returns the environment estimate, unlit artwork terminates a path and no ambient term is added at a depth cutoff.
The filtered result still modulates the existing ambient term, leaving direct shading and specular reflections to their
own passes. This is hybrid diffuse GI. The existing temporal and spatial filters run on both DX12 and Vulkan.

| Setting in appearance.lighting | Meaning |
| --- | --- |
| diffuse_bounces | 1 for the original gather, 2 or 3 for diffuse path tracing |
| diffuse_paths | 1, 2, 4 or 8 independent paths per half-resolution cell per live frame. Start at 1. Still captures keep their own sampling budget. |
| diffuse_artistic | Keep more baked vertex colour and use the direct light gain on secondary surfaces. Off uses unit gain. |

The reference for a path is the surface seen by the camera. A three-segment path can hit a canopy, then the road,
then reach the sky. The GPU test in gpu/bounce/tests.rs isolates this case without direct sunlight.

Limits: surfaces beyond the ray scene count as open, and glass and other blended surfaces take the light of
what lies behind them.
