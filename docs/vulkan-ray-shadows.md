# RT sun shadows

Start with `BLACKBOX_RT_SHADOWS=1` (or the existing `BLACKBOX_RT_REFLECTIONS=1`)
and select Vulkan or DX12 (tried on a Radeon RX 9070 XT only). F8 Lighting exposes **Hardware RT sun shadows**. It is off by
default and requires Sun shadows and Custom cascades. Unsupported backends keep
cascaded shadows. The reconstructed Original PC projection stays independent.

The main view traces deterministic sun visibility per visible depth/normal receiver
within 100 m of the camera. Hard mode uses one central ray; soft mode averages
2, 4, 8 or 16 spatially decorrelated, stratified samples across the angular sun disc. The outer 20% blends back to cascaded shadows.
RT replaces near visibility, rather than multiplying an already shadowed map.
Only direct-light visibility changes; ambient lighting remains independent.
Spatial reconstruction follows the actual receiver plane and projected world-space
penumbra. Four rays are the normal quality target. With DLSS
Ray Reconstruction on, none of this filtering runs: see [native-dlss.md](native-dlss.md#ray-reconstruction).

The existing shared reflection BLAS/TLAS provides geometry, with separate instance
masks: reflection rays see reflection instances, sun rays see shadow casters.
Shadow candidates come from the existing dedicated caster feed, including off-camera
traffic, the player and props. A conservative sunward swept receiver sphere includes
blockers up to the configured reach. Instance cast flags and original shadow-overlay
exclusion remain in the caster feed. The fallback without a dedicated list uses the
main instances. Geometry beyond current streaming residency remains unavailable.

Cutouts follow shadow-map material rules: ordinary texture times vertex alpha,
tree/window texture alpha, doubled prelit alpha, and opaque reflective normal materials.
These family rules apply when authored world materials are enabled. Shadow casters
are two-sided, matching the raster depth pass. Reflection-sidedness stays independent.
Each mesh's BLAS holds its alpha-tested triangles and its opaque-blend triangles as two
geometries; the second is flagged opaque, so sun rays commit those hits without running
the alpha loop. Reflection rays force every hit non-opaque and keep their sidedness and
material tests. The unfiltered mask (hard shadows, or soft ones without the filter) stores
no occluder distance, so its rays stop at the first accepted occluder; the filtered path
keeps closest hits because its penumbra width uses that distance.
Incomplete hit storage or instance capacity falls back to cascades instead of
assuming unobstructed sunlight. Freed meshes invalidate shared RT storage.

Advanced controls:

- Soft RT sunlight: optional finite-sun integration. Sun radius is shared with PCSS.
- Full detail at shadow edges (`ray_shadow_adaptive`): on by default, soft filtered mode only. See below.
- RT mask resolution: 50% or 100%, default 50%. Hard shadows stay full resolution. Unused while full detail at
  shadow edges is on.
- Sun rays per pixel: 2, 4, 8 or 16, default 4. Hard mode always uses one ray.
- Two-frame stabilization: optional, motion-reprojected blend of the current and
  previous **unblended** spatial estimates. The result never feeds back into history.
- RT spatial smoothing: 0–2, default 0.75. Zero disables the additional filter pass.
- Receiver range: 10–240 m, default 100 m; larger areas trace more pixels.
- Blocker reach: 40–800 m, default 300 m; larger reach includes more geometry.
- Surface bias: 1–50 mm, default 6 mm; excessive values detach contact edges.

Controls persist with F8 Save for startup. The existing Sun visibility diagnostic
shows the selected RT/cascade result. Disable RT to compare against cascades.

## Limits

The mask is made for the depth prepass's surface at each pixel: opaque and alpha-tested draws. A blended surface
(glass, the front end's see-through floor over its mirrored garage, a translucent canopy) would read the value of
whatever lies behind it, so blended pipelines (`SCREEN_SHADOW_MASK` false) keep the cascaded shadow maps. In the
main menu that value came from the mirrored garage below the floor: the floor showed shadows in the wrong places
and the car none under it. The same applies to contact shadows and cascade history, which share the screen mask.

Hard mode preserves the first milestone exactly. Soft mode produces contact-hardening
from actual sun-disc visibility, with a small depth/normal-aware spatial filter.
The float intermediate retains blocker distance. Smoothing projects a world-space
penumbra kernel onto the receiver plane, protecting contact edges and surface
discontinuities. Unlike camera-depth rejection, coplanar sloping roads remain valid.
The cascade replacement weight is preserved.

Optional stabilization uses two adjacent unblended
spatial estimates, with a maximum 50% previous-frame contribution. Object/camera
motion reprojects the previous surface. Camera cuts, setting changes, large sun
changes, invalid motion, mismatched normals/planes and large visibility changes
reject history. Current-neighborhood clamping limits smaller changes. Fully cleared
regions clear immediately. No resolved estimate is recursively accumulated, so an
old shadow cannot persist through many frames. Motion vectors are generated when
needed even if AO is disabled. This is not NRD SIGMA. Some grain, thin-edge aliasing
and one-frame differences remain possible.

Soft rays cost more than one hard ray; no performance improvement is promised.
The sun radius drives soft RT integration and the distant PCSS fallback together.
Shader-only wind deformation is not yet included in the static RT BLAS geometry.

The current depth prepass excludes blended surfaces, so transparent receivers are
not a separate RT layer. Reflections, mirrors and auxiliary views still use their
existing shadow-map lighting. Screen-space contact detail is bypassed while RT sun
shadows are active; AO remains independent. Cascades are still rendered for fallback
and auxiliary views, so this prototype does not promise a performance improvement.

Reference architecture: AMD FidelityFX Hybrid Shadows, combining rasterized and
ray-traced shadows: https://gpuopen.com/fidelityfx-hybrid-shadows/
API: wgpu v30 ray-query examples, already credited in NOTICE. Implementation here
uses the renderer's own shared scene and direct-light mask integration.

Finite-light sampling reference: Khronos Vulkan ray-query shadow tutorial:
https://docs.vulkan.org/tutorial/latest/Building_a_Simple_Engine/Lighting_Materials/07_shadows.html
Read as documentation only; no tutorial implementation code was copied.

## Rays at the shadow edges only

Most of a frame is fully lit or fully shaded, and rays there all give the same answer. A scout pass traces two rays
per pixel at half resolution. The full-resolution pass then looks at the 3x3 scout cells around each pixel that lie on
its own surface. Where at least three of them agree on full light or full shade the pixel takes that answer without
a ray; elsewhere it traces the full ray count. A surface with too few cells of its own (a wire, a leaf) traces up to
four rays. These rays stop at the first occluder, so the distance that sizes the filter is that of any occluder, not
the nearest.

`edge_rays_match_full_resolution_rays` holds the result to less than one of eight rays of a full-resolution trace.

## The ray pattern stays the same

The rays of a pixel are one lattice, evenly spread in angle and area over the sun disc, and it does not change from
frame to frame. An option that let four frames share a larger lattice for the temporal upscaler to average is gone:
DLSS kept the differences and the shadow edges flickered. Two-frame stabilization at two rays shares a lattice over
two frames, which it blends itself.

## Receiver normals at outlines

Rays start off the surface along its geometric normal. That normal came from screen derivatives of the position,
which at an outline mix the wall with whatever is behind it; rays then started inside the wall and cut dark, jagged
bites out of lit edges. It now comes from depth, per axis from the neighbour whose depth is closest, and falls back to
the shading normal where neither neighbour is on the surface. `a_wall_is_lit_up_to_its_own_edge` covers it.

## Lower-cost mask and cascaded reconstruction

Soft RT can trace at 50% linear resolution (one quarter of the pixels). Depth,
normals and receiver planes guide the full-resolution gather. Unmatched small
surfaces retain cascades rather than borrowing an unrelated foreground shadow.
100% remains the reference option. Disabling smoothing keeps full-resolution rays.
Reduced resolution can lose fine edges; it is a quality/cost choice, not a free gain.
Ray directions use a fine world-space seed and the
spatial kernel follows world position, avoiding a screen-locked rotation.

Cascades blend visibility values through their overlap instead of dithering map
selection. Bilinear, opacity-weighted blocker moments reduce discrete PCSS search
changes. Eight four-texel probes keep that bounded at 32 depth fetches. Receiver
pixel footprints set a minimum antialiasing radius. This does not remove the
underlying depth-map raster limit or make all shadow edges physically exact.

Wide detail can combine with tight near focus: at 8K its closest cascade retains
the old tight 4K density over twice the range. The outer cascade range multiplier
is adjustable from 1 to 5; old distant-coverage settings keep their 3x value.

Optional cascade stabilization resolves only sun/contact visibility, not scene
colour. It uses the same two-unblended-frame history and rejection as soft RT,
works on Vulkan and DX12, and is inactive while RT shadows are selected. Reflections
keep their existing atlas lighting. It adds a normal/depth/motion prepass when
needed and a visibility resolve; its cost must be considered alongside its benefit.
