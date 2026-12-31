# Ray-traced reflection prototype

Opt in before renderer creation with `BLACKBOX_RT_REFLECTIONS=1` and select Vulkan or DX12.
DX12 has been tried on a Radeon RX 9070 XT only.
Requires wgpu 30 experimental ray-query support on the selected adapter. Unsupported
devices retain the existing reflections. Original PC rendering stays
independent. This is an Enhanced material prototype, not a denoiser or full path tracer.

Ordinary scenery and capture pipelines have no RT bindings. The wet-road redraw
uses a separate pipeline. RT resources share the stable frame bind group (group 0),
ahead of texture and material groups. wgpu re-emits higher groups when a lower one
changes, so placing the TLAS last would repeat dependency validation per material.
The car and road RT pipelines both use four groups; ordinary pipelines stay independent.
Geometry hit tables retain live mesh addresses, reuse freed spans and upload only
changed meshes. GPU buffers grow only as needed; rare fragmentation triggers compaction.
No RT scene commands are recorded when both road and car RT receivers are inactive.

Puddles trace a deterministic single-bounce triangle ray rather than searching
screen depth. Alpha-tested textures reject transparent candidate intersections.
Single-sided surfaces reject back faces using object-space triangle winding and
the explicit instance winding flag, matching raster culling through mirrored placements.
Two-sided foliage retains both sides. Instance reuse includes the winding flag.
An exact visible hit may reuse current scene colour to retain decals and detailed
material shading. Offscreen hits interpolate texture UVs, vertex colour and normals,
with approximate authored ambient/sun light and existing shadow-map visibility. When
path tracing (`bounce_light` with `diffuse_bounces > 1`) is active, reflection hits
instead trace hardware sun shadow rays and hardware shadows for up to 16 of the local lamps and
headlights that reach a point (falling back to shadow maps beyond that and while the TLAS is incomplete), add night window
and emissive car-lens glow, modulate their ambient term with the settled indirect light
stored in the world-space light cache, and chain up to `diffuse_bounces` (2 or 3)
specular bounces across smooth car paint/chrome/glass, architectural windows and wet
asphalt (`bounce-light.md`).
On Direct3D 12 with an AMD GPU these pixel shaders are compiled without DXC's optimizer, which otherwise gives shaders
that hang it (`vendor/README.md`). Other GPUs keep the optimizer.
On Vulkan with an AMD GPU the same shaders are made without naga's loop bounding, with which the driver's pipelines lost
the device (`gpu/ray_shader.rs`).
Misses and distant hits blend to the existing environment, using the road range/fade.
The existing puddle coverage, Fresnel and rain-ripple response still composites it.

The world supplies resident scenery around the camera, independently of its view
frustum, with current prop poses and enabled scenery groups. The scenery comes from
the main view's own sweep (`visibility.rs`, `collect_around`), so a reflection holds
what the player would see by turning round: the same parts, race walls and levels of
detail, and nothing the main view leaves out. Main-view vehicle
meshes add their actual part transforms. Static BLAS are built once on first use;
the instance TLAS grows to fit and is rebuilt when geometry or transforms change.
Identical scenes reuse the exact existing structure. Mesh destruction invalidates
the shading table and releases its cached BLAS. wgpu retains in-flight resources.
A BLAS holds a mesh's alpha-tested triangles, then its opaque ones as a second,
opaque-flagged geometry (for sun rays, see vulkan-ray-shadows.md). Reflection rays
force every hit non-opaque, so their sidedness, material and alpha tests are unchanged.

F8 Materials exposes a live Hardware RT road reflections switch. Turning it off
uses the existing road SSR path without binding the TLAS in the road pass.
Scene preparation also stops when car RT is inactive.
Advanced wet surfaces contains the common ray range/distance fade and two RT controls:
geometry contribution (RT hit versus probe) and screen colour reuse at exact visible hits.
Both default to 1, preserving the original prototype appearance. F8 Save for startup
persists these choices. The startup opt-in remains necessary to create a capable device;
the overlay disables RT controls in unsupported sessions. Car RT remains independently selectable.

Prototype limits:

- Enhanced car materials can independently trace one sharp geometry ray. Glass keeps
  its existing alpha blending; rough lobes retain filtered cubemaps. Reflected glass
  transmission and broad multi-ray roughness integration are not implemented.
- Reflected textures use a 128x128 fallback and a budgeted detail cache shared by all
  material classes. F8 Materials / RT texture detail selects Low (128 textures of up
  to 256 pixels a side), Balanced (192 of 512), High (192 of 1024), or Very High (384
  of 1024). Balanced is the default. The detail cache is an array of the renderer's own
  textures, so it takes no video memory; the fallback layers take 171 MiB. Only a
  texture without mip levels gets a copy, because rays choose their level by distance.
- Nearby, large surfaces and higher-resolution source textures receive priority.
  Stable ordering, a resident bonus and 32 m ranking intervals reduce cache churn.
  Streaming changes refresh selection immediately. Inactive layers are recycled;
  missing detail falls back to the compact cache. Source resolution remains a limit.
- Normal-material hits retain their shared UV translation and sample the authored
  normal map. The hit tangent basis is reconstructed from triangle geometry and UVs.
  Texture selection is automatic, with no road, vehicle or part-name whitelist.
- Glossy hits use a live material table for diffuse ramps and surface class. Metals
  sample the existing probe instead of emitting raw paint colour. Hit lighting still
  approximates the main shader: exact clearcoat, specular maps, glass transmission,
  particles and recursive ray-traced reflections are absent.
- Traffic outside the main draw, distant unloaded tiles, animated texture redirects
  are not fully represented yet.
- No temporal accumulation or DLSS Ray Reconstruction. Sharp reflection edges and
  animated water can alias; broad rough reflections need further filtering.
- Geometry staging, texture copies, BLAS construction, per-frame TLAS builds and memory
  use need profiling on loaded routes. No performance improvement is promised.

API references: wgpu v30 `ray_scene` and `ray_shadows` examples, under MIT/Apache-2.0:
https://github.com/gfx-rs/wgpu/tree/v30.0.0/examples/features/src/ray_scene
https://github.com/gfx-rs/wgpu/tree/v30.0.0/examples/features/src/ray_shadows
The shader/material adapter here is independently implemented for the native renderer.

## Enhanced car reflections

F8 Materials exposes Hardware RT car reflections plus range and contribution controls.
The car pass shares the scene/atlas with roads and binds RT resources once per material
pass rather than per material. Cars work on dry roads with road RT and SSR disabled.
Sharp RT radiance enters the existing paint, conductor, glass and clearcoat response;
rough lobes retain filtered probes. The reconstructed Original PC families retain their
previous cubemap/SSR equations. Unsupported sessions retain the existing car path.

Car hits use consistent approximate texture/vertex/sun shading on and off screen,
without screen-colour reuse. This avoids the abrupt visibility-dependent shading switch
identified in the road prototype. Misses and range tails blend into the local cubemap.
Transparent receivers retain blend ordering. Rays see opaque/alpha-tested geometry;
transparent objects, fully shaded recursive car hits and accurate rough reflections
remain limitations. This is one-bounce reflection, without RR or temporal accumulation.

## Hit materials and texture detail

Glossy material identity is packed into fourteen triangle flag bits, independently of
alpha-test and sidedness flags. A bounded 112-byte-per-slot table is updated on material
creation/destruction and supports reused slots without rebuilding geometry. Destroyed
materials reject candidate hits. Secondary metal reflection uses the existing environment
probe; it adds no recursive rays. Renderer texture lifetime invalidates both caches.

Texture detail is selected independently of material family. Atlas replacement and
layer eviction invalidate affected hit-table records; existing rays never point at
recycled layers. Cache changes rebind both car and road passes, preserving the stable
group-0 acceleration-structure binding. Detail LOD derives from the size of the texture
that is read and the finest side the quality allows. The array needs an adapter that can
index textures differently for every ray, which all ray query hardware has; without it
the ray features stay off.
Tests cover source material colour, live slots, UV translation on shared vertices,
normal sources, deterministic budget selection, cache replacement and texture detail.

## Reflections with Ray Reconstruction

Denoising needs to know where a mirrored picture lies, or it drags the picture along with the surface. The car and road
passes store the distance to the image and the roughness of the mirror (`ray_guide.wgsl`), and `dlss/reconstruction.rs`
hands them on. Bent panels act as convex mirrors, so their image lies closer than the hit. The write needs
`SHADER_EARLY_DEPTH_TEST`, which only Vulkan has here; elsewhere Ray Reconstruction works without the guide.

Rays also meet blended car windows and glowing sign artwork. Windows count as a hit only for car materials, artwork adds
its light and lets the ray through, and neither blocks sun or bounce light (`shadow::UNSOLID`). Lit lamps of a reflected
car glow as on the car itself.

## Two ways to shade a hit

`trace_environment` (`ray_reflection.wgsl`) shades one hit with the shadow maps and the lamps of the raster. With the path
tracing choice of [bounce-light.md](bounce-light.md) it hands over to `trace_paths` (`ray_paths.wgsl`), which lights hits
with shadow rays and the light cache and follows mirrors and panes further. Both share the geometry, textures and tests of
a candidate. `rt_control.scene.w` tells them apart (`Scene::write_switches`):

| Bits | Meaning |
|---|---|
| 0, 1, 2 | path tracing on, light cache readable, lit rooms behind windows |
| 4, 5, 6, 7 | `RayParts`: cars, wet roads, signs, distance |
| 8 to 11 | specular bounces of a path |
| 12 and up | frame count, for rays that scatter |

Triangle families 0 to 3 are world shading, 4 is world glazing and glossy materials start at 5.

With Ray Reconstruction the whole wet road traces, not just the pools: each pixel follows one direction of the lobe that
belongs to its roughness, and the frames together make the streak. Without it the film keeps the smooth sky response.

`rays <all|off|[distance] [cars] [signs] [road]>` in the console switches these parts to compare them.
