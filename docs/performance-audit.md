# Performance audit, 2026-10-17

The audit of the frame loop and the load paths, the fixes that followed, and what they measured. The work ran in two
rounds. The raw numbers and the setup are in [benchmarks/2026-10-17-perf-sweep.md](benchmarks/2026-10-17-perf-sweep.md).
How to profile is in [profiling.md](profiling.md) and [profiling-bevy.md](profiling-bevy.md).

## Context

The native renderer ([ADR 0004](decisions/0004-swappable-renderers.md)) was measured as CPU-bound.

The audit traced one native frame end to end and the load paths. It looked for work that repeated every frame, work
that repeated for each car or each file, and work that ran on the frame thread but did not need to.

The "before" numbers are from the sweep's starting point, with only the benchmark tests added. The changes are the
commits on `perf/sweep` after those tests.

## Round one: findings and fixes

| Finding | Where | Fix | Commit subject |
| --- | --- | --- | --- |
| The rear-view mirror rendered a full second frame each frame, with a blocking GPU readback (the poll wait in `capture.rs`). | `libs/blackbox-render/src/gpu/capture.rs`, `crates/nfsmw/src/app/mirror.rs` | `RenderBackend::request_view_capture`. The picture is reduced (no AO, contact shadows, sun cascades, SMAA or UI). It does not block. Targets and the readback buffer are cached. | `perf(blackbox-render): non-blocking reduced view capture for the rear-view mirror` |
| The mirror's tint and bezel clip were separate work. | `crates/nfsmw/src/app/mirror.rs` | Tint and bezel clip run in one pass, with a cached mask. | `perf(nfsmw): request the mirror as a view capture and clip it with a cached mask` |
| Per-size post images were rebuilt twice a frame, as the mirror and the main view alternate. | `libs/blackbox-render/src/gpu/sized.rs`, `gpu/post/` | A two-entry size cache for scratch, bloom and treatment images. | `perf(blackbox-render): keep post images for both view sizes drawn each frame` |
| The colour pass swept every instance 16 times. | `libs/blackbox-render/src/gpu/draw_list.rs`, `gpu/frame.rs` | Draw buckets are built once per pass. Buffers and textures are bound only on change. | `perf(blackbox-render): bucket the colour pass draws once per pass` |
| The depth, motion and shadow passes set the pipeline for every draw. | `gpu/surface/prepass.rs`, `gpu/temporal/motion.rs`, `gpu/shadows/mod.rs` | The pipeline, and the textures, are bound only when they change. | `perf(blackbox-render): bind pipelines and textures only when they change in the depth passes` |
| Alpha-tested pixels were fully shaded before the discard. | `libs/blackbox-render/src/shaders/scene.wgsl` | The alpha test runs first. | `perf(blackbox-render): discard cut-out pixels before lighting them` |
| The post passes created bind groups for every draw. | `libs/blackbox-gpu-passes/src/bind_cache.rs` and the passes that use it | A bounded bind group cache. | `perf(gpu-passes): reuse the bind groups of the full-screen passes` |
| Traffic was appended after the mesh sort. Every scenery instance did a prop lookup. | `crates/nfsmw/src/scenes/world/visibility.rs`, `frame.rs`, `shadow_feed.rs`, `reflections.rs`, `rear_view.rs` | One sort after all appends. Prop lookups are skipped for non-props (main view, rear view, reflections and the shadow feed). | `perf(nfsmw): group traffic with the scenery by mesh and skip prop lookups for scenery` |
| The same install files were read, decompressed and parsed many times. | `crates/nfsmw-data/src/files.rs`, `crates/nfsmw-data/src/shared.rs` | A session memo (`memo`, `shared_unwrapped`) and shared accessors for the shared-part files. | `perf(nfsmw-data): add a session cache for data derived from install files`; `perf(nfsmw): read the shared install files and the attributes database once per session` |
| `CarTables` was rebuilt for each car. The shared-part `GEOMETRY.BIN` was re-read for each car. | `crates/nfsmw-data/src/car/tables.rs`, `car/mod.rs`, `car/folders.rs` | Stock car tables are memoised. The shared-part solids come from a pool. Car bounds are reused. | `perf(nfsmw-data): reuse the car tables, shared parts and texture packs across car loads` |
| Texture packs were read whole, though a car needs a few textures. | `libs/blackbox-tpk/src/reader/mod.rs` | `read_texture_packs_filtered` reads only the wanted textures. | `perf(tpk): read only the wanted textures of a pack` |
| JDLZ copied back-references one byte at a time. | `libs/ea-compress/src/jdlz.rs` | Back-references are copied in chunks (`extend_from_within`). | `perf(ea-compress): copy JDLZ back-references in chunks` |
| Traffic and cop models were loaded synchronously in the middle of a drive. Cop performance was simulated for each spawn. | `crates/nfsmw/src/scenes/world/ai/model_loader.rs`, `ai/models.rs` | A worker-thread model loader. A per-type performance memo. | `perf(nfsmw): load traffic and cop models on a worker thread` |
| Per-tick allocations in props, AI, wall contacts, ray casts, cracked windows and minimap tile names. | `scenes/world/props.rs` and `props/`, `ai/`, `drive/walls.rs`, `drive/cracked.rs`, `hud/minimap.rs`, `libs/blackbox-collision/src/grid.rs` | Reused scratch buffers and caches. foldhash for the hot maps (props, mixmap, FEng). | `perf(nfsmw): track live prop lifetimes and reuse the prop collision buffers`; `perf(nfsmw): reuse the AI and wall-contact scratch buffers every step`; `perf(nfsmw): drop per-frame allocations for cracked windows and minimap tiles`; `perf(collision): reuse the ray-cast candidate buffer`; `perf(mixmap,feng): use foldhash for the hot lookup maps` |
| Streaming converted vertices on the main thread. Uploads were budgeted by tile count. | `crates/nfsmw/src/scenes/world/residency.rs`, `resident.rs`, `crates/nfsmw-data/src/world/section.rs` | Vertex conversion runs on the stream workers. Uploads have an 8 MiB per frame budget, and at least one section is uploaded per frame. | `perf(nfsmw): convert streamed vertices on the workers and budget uploads by bytes` |
| Window damage re-uploaded the whole car. | `crates/nfsmw/src/scenes/world/drive/rig.rs`, `scenes/car/materials.rs` | Only the affected solids are rebuilt. | `perf(nfsmw): rebuild only the cracked solids when a window breaks` |
| The world opened its data one load after another. | `crates/nfsmw/src/scenes/world/open.rs` | Independent loads run in parallel threads. | `perf(nfsmw): open the world's independent data in parallel` |
| The front-end package files were parsed up to 4 times. | `crates/nfsmw/src/ui/catalog.rs` | Each file is parsed once per session. | `perf(nfsmw): parse each front-end package file once per session` |
| `speed.exe` was SHA-256 hashed on every launch. | `libs/game-install/src/validate.rs`, `crates/nfsmw-data/src/game.rs` | Only `check-install` hashes the executable. | `perf(game-install): check the install without hashing the executable on every launch` |
| The menu backdrop was rebuilt when the next screen showed it again. | `crates/nfsmw/src/frontend/flow.rs` | The backdrop is kept. | `perf(nfsmw): keep the menu backdrop when the next screen shows it again` |
| No profiling profile, no game-side spans, and the system allocator. | `Cargo.toml` (`[profile.profiling]`, `[profile.dist]`), `crates/nfsmw/Cargo.toml`, `crates/nfsmw/src/app/render/mod.rs` and the frame phases | `[profile.profiling]` and `[profile.dist]`. `bevy_log` spans for the frame phases. mimalloc is the default allocator (3-5 % less CPU per frame). | `build: add profiling and dist profiles and an optional mimalloc allocator`; `feat(nfsmw): name the frame phases with profiler spans`; `perf(nfsmw): make mimalloc the default allocator` |

## Round one: measurements

Headless Vulkan, 1920x1080, release build. The figures are CPU time per frame in milliseconds, p50 and p95. They
include the world update, the mirror and the render submit. Setup and commands are in
[benchmarks/2026-10-17-perf-sweep.md](benchmarks/2026-10-17-perf-sweep.md).

| Scene and mirror | Before (p50 / p95) | After (p50 / p95) | After, with mimalloc (p50 / p95) |
| --- | --- | --- | --- |
| hill, mirror off | 0.465 / 0.691 | 0.322-0.467 / 0.471-0.681 | 0.312 / 0.515-0.543 |
| hill, mirror on | 1.500 / 1.657 | 0.706-0.711 / 0.767-0.829 | 0.684-0.687 / 0.726-0.755 |
| city, mirror off | 0.493 / 1.732 | 0.401-0.402 / 0.533-0.548 | 0.381-0.386 / 0.476-0.509 |
| city, mirror on | 1.804 / 1.992 | 0.929-0.942 / 1.045-1.097 | 0.887-0.894 / 0.937-0.999 |

The GPU p50 with the mirror off did not change: 0.16 ms on hill, 0.12 ms on city. Before this work, the GPU numbers
with the mirror on were not valid, because the mirror captures overwrote the timing slots. They now match the mirror-off
numbers.

Load timing (`load_timing`, release build, real install):

| Load step | Before | After |
| --- | --- | --- |
| GLOBALB unwrap | 5.5 ms | 2.5 ms |
| CarTables | 43.2 ms, then 10-11 ms | 7.4 ms, then 0.1 ms |
| 5 cars, total | 849.8 ms | 45.1 ms |
| 5 cars, per car | 155-191 ms | 3.9-5.1 ms after the first (the first takes 26.9 ms) |
| PhysicsData | 20.6 ms, then 13.8 ms | 0.2 ms, then 0.1 ms |
| Gameplay data | 32-49 ms | 20-21 ms |
| Global textures | 13.9 ms | 3.9 ms |

## Cache verdict

- **In-memory session cache: yes.** Entries are keyed by the resolved path, size and modification time. A mod overlay
  or an edited file therefore invalidates its entry.
- **Disk cache of decoded assets: no.** Textures are already BC-compressed with stored mips, so a disk cache would
  gain little for textures. Derived data must not be redistributed ([licensing.md](licensing.md)). Mod overlays make
  invalidation risky.
- **`wgpu::PipelineCache`: added in round two, Vulkan only.** In wgpu it works on Vulkan only. DX12 has a driver-side
  cache, and DX12 and GL are unchanged. See the round two table below.

## Round two: findings and fixes

Round two takes the items deferred at the end of round one. It also fixes one regression from round one: a cop model
that failed to load stayed in the running pursuit. The rows are the changes in the tree. The "Where" column names the
crate or area, not every file.

| Finding | Where | Fix |
| --- | --- | --- |
| The post chain ran a final resolve copy after the last pass. | Post chain (`blackbox-render`, `blackbox-gpu-passes`) | The last post pass writes the output. A resolve runs only when the result must convert, scale or follow FSR 3. FXAA alone went from 2 to 1 full-screen passes. FSR 1 went from 3 to 2. |
| FSR 3 intermediate images were fp32. | `fsr3-wgpu` | Intermediates use fp16 (R16Float and Rg16Float storage) where the adapter supports it. fp32 is the fallback. Depth stays fp32. |
| Opaque lit draws did not reuse the depth that the prepass had already written. | `blackbox-render` depth passes | When the prepass depth is reused, these draws use an Equal depth test with depth writes off. |
| The UI pass rebuilt and uploaded its vertices every frame. The mirror did a UI swap even where its view captures never draw UI. | `blackbox-render` UI pass; the mirror in `nfsmw` | The UI pass reuses its staging buffers and skips the upload when the layer is unchanged. The mirror skips its UI swap when the backend reports `Capabilities::view_capture_without_ui`. |
| Vulkan compiled every pipeline from scratch on each start. | Vulkan: `blackbox-render`, `blackbox-gpu-passes`, `fsr3-wgpu` | `wgpu::PipelineCache`, one file per adapter, under `<local data>/nfsmw/cache/pipelines`. It is saved after frame 300 and when the renderer is dropped. One scoped unsafe call reads back only bytes the renderer wrote. Fallback is on: a driver mismatch or a damaged file starts empty. DX12 and GL are unchanged. |
| CPU decode of non-BC textures ran on the frame thread. | Stream loading in `nfsmw` | Decode runs on the stream loader threads. |
| Off-frustum shadow-only casters were added to the main and rear lists. | Native renderer scene lists in `nfsmw` | They are not added when the backend takes a separate caster list (`Capabilities::separate_shadow_casters`, native renderer). |
| Parsed MixMaps were not kept. | `nfsmw-data`, `blackbox-mixmap` | The parsed MixMap is memoised per session. |
| Traffic and cop AI copied the other cars for each car. | AI in `nfsmw`; `blackbox-roads` | Other cars are passed as iterators to `lane_clear`, `earliest_oncoming` and the occlusion trail. There are no per-car copies. |
| GPU resources of a replaced scene were never freed (a leak). The menu scene was reloaded after a race. | Scene lifecycle: menu, world, asset viewer | Resources are freed when a scene is replaced. The menu scene is parked during free roam and restored without a reload. |
| A cop model that failed to load stayed in the running pursuit. This was a round one regression from async model loading. | Pursuit in `nfsmw` | A failed model is dropped from the running pursuit. |

## Round two: measurements

The round two numbers and the setup are in
[benchmarks/2026-10-17-perf-sweep.md](benchmarks/2026-10-17-perf-sweep.md#round-two). They come from one session that
ran the round one tip and round two side by side. With the mirror on, the CPU p50 ranges are lower on both scenes:
hill 0.739-0.885 ms to 0.707-0.713 ms, and city 1.003-1.126 ms to 0.963-1.089 ms. The city ranges overlap, so the
gain there is small. The machine was noisier than in round one, so compare within one session. Load timing did not
change.

## Remaining follow-ups

- Support SUVs (`copsuv`, `copsuvl`, `copcross`) are never requested by the pursuit support path. This was already the
  case before the sweep.
- Bevy's pipelines are not touched by the pipeline cache.
- Streamed sections requested before the first residency update still decode on the main thread on non-BC GPUs.

## Round three: stutter first (2026-10-22)

The first two rounds were judged by a benchmark that draws a parked car with the renderer's defaults. The game's own
trace showed something else: a p50 of 3 ms but a p90 of 50 ms, with stalls of up to 4 s on the frame thread. Round
three measures the whole app (`--bench-seconds`, now hidden, with hitch counts) and starts with the stalls. Numbers:
[benchmarks/2026-10-22-perf-round-three.md](benchmarks/2026-10-22-perf-round-three.md).

| Finding | Fix |
| --- | --- |
| The release profile had no LTO and 16 codegen units; dev builds compiled our decoders, physics and renderer at level 1 with Cranelift. | Thin LTO and one codegen unit for release; the hot crates at level 3 with LLVM in dev. |
| The save screens read the career tables on the frame thread, and the car lot ran the 5,400-step performance simulation for each car, again for Quick Play and at race starts. | The tables load on a thread; car performance, the gameplay data and the career tables are memoised per session; the lot is measured in parallel. |
| Movies were read whole and their sound decoded before the first frame, on the frame thread; each frame decoded and copied the picture there. | Video and sound workers; buffered reads; a bounded queue of recycled frame buffers. |
| Bank sounds and NIS scenes decoded or loaded on first use, on the frame thread. | An audio decode worker fed as soon as the car is known; NIS bundles, cameras and takes load on threads. |
| The menu backdrop read and uploaded its car and room inside `init`. | A worker reads them; the frame thread uploads the room, then the car. |
| The streamer started after the whole world load, no tile was asked for before the shared sets arrived, and the shared sets uploaded in one frame. | The loading thread starts the streamer and asks for the shared sets and the start tiles together; the shared upload is spread over hidden frames. |
| The upload budget counted BC textures as RGBA, dropped requests were still read, and placements were worked out on the frame thread. | Real byte counts, cancel flags, placement prepared on the stream workers, bookkeeping only on change. |
| Pipelines were built on first use inside a frame (264 ms). | `RenderBackend::prewarm` builds what the current settings need ahead of the frame. |
| Parallel opens could build one memo entry twice; surface capabilities were queried twice a second. | A `OnceLock` per memo key; capabilities on change. |

### Steady frame, CPU (P2)

| Finding | Fix |
| --- | --- |
| On High without caching, the car's cube re-rendered all six faces every frame, each through a scratch image and a store pass. | Two faces per frame in rotation (three on Medium and Low), drawn straight into the cube; the glossy bind group is made once and irradiance is projected once per full cycle. |
| The world, window and sky draws re-walked every instance per blend mode and layer, in every view. | One walk per view fills them with the colour buckets; binds only on change; texture redirects in a slot-indexed Vec. |
| Every view swept every placed object through ~250-byte records and sorted whole instances. | Per-tile frustum tests over compact cull entries; sorting (mesh, index) keys. |
| The shadow feed swept and sorted every resident caster every frame. | The static casters are kept per residency revision; only dynamic ones are appended. |
| Each car's ~16 ray casts per tick walked the grid on their own. | A shared candidate window, packs in a Vec, a group bitset, a resident-near cache; the window keeps the decoded strips and broad-phase values its rays reach, so a car's corner rays decode each strip once; hits stay bit-identical. |
| The AI cars integrated one after another. | Integration on scoped threads from eight cars up, with starts and ends in car order: bit-identical to the serial step. |
| Instance matrices were uploaded again for every view (ten or more times a frame). | A persistent instance store; views upload a u32 slot per instance. |
| The HUD and the menus rebuilt their FEng trees and recomposed every frame; the raster text cache never freed. | A revision per package (focus included); trees and composed layers are reused while it holds; a bounded text cache. |
| egui, the status line and the mirror's CPU tint ran with nothing to show. | The egui pass is skipped when nothing is up, the status line is built only for the overlay, and the mirror is tinted and clipped on the GPU. |
| The frame limiter paced twice under vsync and overshot its sleeps. | It defers to vsync and spins the last millisecond. |

### GPU passes (P3)

| Finding | Fix |
| --- | --- |
| Every shadow cascade re-rendered every frame, and the receiver ran up to ~200 taps a pixel even with no blocker. | Staggered cascades (0 every frame, 1 every second, the rest every fourth) with an early refresh on cuts and drift; the receiver returns at once with no blocker and filters with a rotated 12-tap Vogel disk (20 dense), dithering between cascades. |
| XeGTAO High ran at full resolution. | Half resolution, upsampled by the existing depth- and normal-aware composite. |
| SMAA shaded every pixel in its blend-weight pass and took three submits. | A stencil mask from the edge pass; one encoder and one submit for scene, post, SMAA and UI. |
| FSR 3 and the treatment composite built bind groups every frame. | Cached per input view. |
| Tone mapping (removed since) was its own full-screen pass. | Folded into the bloom or treatment composite before it. |
| The motion pass redrew all opaque geometry. | Camera motion from depth in one full-screen pass; only moved objects are drawn. |

Back faces are culled by the original's rule: opaque textures are single-sided unless punch-through or flagged, blended ones two-sided, mirrored instances and reflection views flip the side ([specs/backface-culling.md](specs/backface-culling.md)). Shadow maps, the sky and effects stay two-sided.

### Load time and memory (P4)

| Finding | Fix |
| --- | --- |
| The front end read about 130 MB before the window opened, among them TrackMaps.bin (63.5 MB) for 3 textures, kept in the memo. | A ranged texture-pack reader (chunk headers by seek, only the wanted textures' bytes) for TrackMaps, RIVALS and DYNTEX, also used by the challenge series' maps; once-read packs are freed; the texture groups and the FEng catalog load on parallel threads. |
| Section vertices were held twice, and every vertex carried a second UV and a tangent. | The solid's Vertex is Pod with the GPU layout and uploads by a cast; the extra channels are optional; one reservation. |
| Inflated textures were copied once more, GameDir clones copied the 2,084-entry index, and play loaded its settings and discovered the mods twice. | The inflated block becomes the image; the index is shared by an Arc; settings and mods load once. |

The first start after a shader or driver change compiles pipelines before the menu is shown (prewarm), where it used to
spread the same compilation over the first frames as hitches. Which ones, and what the player sees meanwhile, is in round
twelve.

The UI assets, the screens' catalog and the HUD's packages load on threads after the window is up: the front end and
the HUD start when their loads are done, and screenshots and benchmarks wait for them.

## Round four: rendering time (2026-10-24)

Round four went through the frame again after the features that landed since round three: puddles and road
reflections, planar floor captures, lens droplets, distant clouds, tire effects, the police overhaul and LAN.
Numbers: [benchmarks/2026-10-24-perf-round-four.md](benchmarks/2026-10-24-perf-round-four.md). Trace scopes now count
the suspects: "Renderer CPU: post scratch image created", "cloud map rebuilt", "lens distortion pass created",
"planar capture", "projected capture", and "World: gameplay lens" / "simulation lens".

### Renderer CPU

| Finding | Fix |
| --- | --- |
| The mirror runs the main post chain without the temporal pass, so its shorter chain freed the scratch image the main view needed, which was rebuilt every frame. Lens droplets rebuilt their pass (shader, layouts, pipelines) each time they appeared. | Scratch slots are freed after 120 unused encodes or when the chain's passes change. The lens pass stays built and is skipped while it has no droplets. |
| Every view (main, mirror, each cube face, captures) asked for its pipelines through ~200 SipHash lookups and rewrote the lighting, sky and screen-control uniforms. | A per-request "complete" memo and foldhash maps; the uniforms are written only when their values change; the core count is cached. |
| Screen glossy and the road reflection pass made bind groups every frame and re-walked every instance. | Bind groups are cached by their views; screen glossy draws from the colour buckets; the road pass gets its own draw lists from the draw list build. |
| Smaller churn: motion history (SipHash, full upload), planar receivers, prefilter and irradiance, contact shadows, soft particles, UI masks and binds, the face queue copied all six faces, and the pipeline cache file was written on the frame thread. | Cached groups and buffers, foldhash, only changed history runs uploaded, only drawn faces queued, the cache file written on a thread. |
| The projected road capture paid its own encoder finish and submit. The window image was acquired before any recording. | The capture goes out in the frame's submission. The frame records shadows, reflections, the scene and post first and acquires the window image only for the passes that write it. The mirror and planar captures keep their own submits: they share uniforms with the main view. |
| The reflection cube faces were recorded one after another on the frame thread. | Each face is prepared on the frame thread (slots, uploads, uniforms in the old order) and recorded on a worker thread into its own encoder; all go out in one submission, in face order. |

### Game CPU

| Finding | Fix |
| --- | --- |
| The reflection faces swept every placed object through ~250-byte records. Wet road reflections swept every reflected instance with prop lookups and sorted whole instances twice. | Per-tile culling from compact entries against the drawn faces; per-set culling with precomputed reflected bounds and index sorting. |
| The plain traffic car list was rebuilt for each consumer, and every LOD part looked up its glass variant. | One list per frame for the shadow feed and reflections; other LODs are skipped first. |
| The custom camera clearance ran its ray casts on each of ~13 lens calls a frame. The environment lights swept every resident object with SipHash lookups each frame. | The clearance is memoised on its inputs; the light candidates are kept per residency revision. |
| The Original HUD theme cloned and recomposed the whole HUD tree every frame. The career race locks allocated event ids for every race each frame. | The Original theme presents the tree directly; the locks are kept until the career's bin states or side wins change. |
| AI integration ran on one thread because per-tick thread spawns caused spikes. Cop thinks, tire spray and rain allocated each tick; residency hashed with SipHash. | Integration on Bevy's compute pool (bit-identical, four threads); scratch buffers and foldhash. |
| About 60 frame systems, nearly all bound to the non-Send host, ran on the multi-threaded executor; the trace phase systems ran with no capture. | Single-threaded executors for the frame schedules; the phase systems run only while a capture records. |

Not done: the police formation layout runs twice per tick on different inputs (sharing it would change the
simulation), and an awake-prop list needs hooks inside the vehicle library.

### GPU, menus and pacing

| Finding | Fix |
| --- | --- |
| The cloud map's key held the wind scroll, so the 1536x384 map was ray-marched every frame. | Wind and slow sun drift refresh one of four row bands per frame (each texel is still a full single-frame march); clock jumps, coverage, warmth, sun and camera moves rebuild it all. The light march takes 4 steps instead of 6. |
| The road reflection march ran on pixels the mask leaves unreflective, and the capture taps ran even where the environment path replaced them. | The march runs only where the reflectance is above zero, and the taps only on the paths that use them. |
| The planar clip-plane `discard` was compiled into every opaque shader, which turns off early depth for the main view. | A pipeline-overridable constant: only planar-capture pipelines carry it. |
| Menus and the pause screen drew the full scene, the planar floor capture and the shadow list every frame while nothing moved, and ran unbounded without vsync. | Still frames reuse the kept scene image and draw only the UI (not under temporal AA or upscalers); the floor capture and shadows are skipped while their inputs hold; menus are capped to the display's refresh rate. |
| The swapchain queue depth was fixed at 2. | A `frame_latency` setting (1 or 2, default 2). With vsync off, the native renderer keeps the platform's own mode (Immediate where offered, which can tear); `present_mode = "mailbox"` (env `NFSMW_PRESENT_MODE`) opts into Mailbox, which never tears and shows the newest frame at each refresh. |

## Round five: RT shadows, depth reuse, load (2026-11-15)

Measured on an RTX 3070 (Vulkan) with synthetic scenes only; no game install was present. GPU times are batch
timings: 120 frames then one readback, best of five, per frame including the readback share.

| Finding | Fix | Measured |
| --- | --- | --- |
| Every RT BLAS geometry was non-opaque, so sun rays ran the alpha loop for every triangle. | Each mesh's BLAS has two geometries: alpha-tested triangles first, then opaque-blend triangles flagged `OPAQUE`. Reflection rays pass force-no-opaque and keep every test; their triangle lookup adds the cutout count (packed above the winding bit) for hits in the second geometry. | Street scene, 1280x720, 281 instances (200 facades of ~1750 triangles, 80 trees of opaque trunk plus 24 cutout cards): hard RT 0.955 to 0.905 ms (RT pass timestamp 0.336 to 0.295 ms), soft 4 rays at 50% 1.47 to 1.445 ms. Masks and frames byte-identical. |
| Hard RT sun rays looked for the closest hit, though the Rg8 mask keeps no occluder distance. | The unfiltered mask traces with terminate-on-first-hit. The filtered path keeps closest hits: its penumbra width uses the distance. | Same scene, hard RT: 0.905 to 0.85 ms (RT pass 0.295 to 0.224 ms); soft (filtered) unchanged. Byte-identical. |
| Prepass depth was not reused for the colour pass whenever a texture LOD bias was set (any upscaler below 100%). | The prepass samples cutouts with the colour pass's bias (glossy cutouts stay unbiased, as their colour shader is), so reuse no longer depends on the bias. A mip-flipping cutout texture now makes a mismatch fail `depth_reuse_preserves_cutout_transparency_under_biased_mips`. | Eight overdrawn lit walls with AO, 1920x1080 at 67% (bias -0.58): 1.145 to 1.06 ms. Shared and separate depth give identical frames. |
| The helicopter sheet walked the stream file's chunk headers on every world open. | Memoised per session on the stream file's path, size and mtime (`heli_sheet::cached`); later opens copy it. | Not measured (needs the install). |

Checked and left as they were:

- The RT TLAS: an unchanged instance set already skips the TLAS build. wgpu 30 implements no TLAS update (it logs
  "only rebuild is implemented"). Replacing the ordered map of the instance merge with a sort saved 4 of 45 us at 562
  feed entries, so it was reverted.
- The Custom HUD's world marks (at most 11 sight rays and 6 ground probes a HUD frame) are built under every theme.
  Skipping them needs the theme and setting plumbed into the scene, a same-frame decision to avoid a one-frame gap on a
  theme switch, and could not be measured without the install.
- The egui pass is already skipped when nothing is up (`devtools/ui_gate.rs`); in the world it runs because the
  default readout line is drawn.
- `finish_bodies` cannot run per car in parallel: each car's prop collisions change the `PropWorld` that the next
  car's prop and wall resolution reads.
- Cop speech takes are decoded on the frame thread (`audio/speech/lines.rs`, `Files::take`): a positional read of the
  take plus its decode, a fraction of a millisecond per line from a warm cache by estimate. Left alone: radio timing.

## Round six: 4K weather, lamps and AO in game (2026-11-16)

Measured in the real game on an RTX 3070 (Vulkan) at 3840x2160 with the user's settings (RT reflections and RT soft
sun shadows on), median frame time of 12 s benches, two runs per case, image change against two runs of the old
binary. Details in the linked docs.

| Finding | Fix | Measured |
| --- | --- | --- |
| The wet road redraw traced a ray (or marched the screen) for every reflective pixel, though the damp film on a lit road reflects about 1% and its probe fallback looks the same. | Trace only where a reflection half a unit off the probe would move the pixel by 3/255 or more ([weather-gpu-tuning.md](weather-gpu-tuning.md)). | Night rain 27.9 to 26.5 ms, day rain 23.0 to 21.5 ms, night rain without RT road reflections 32.2 to 28.4 ms; clear day and tunnel unchanged. Image changes at or near the noise floor, invisible in 1:1 crops. |
| Local lamps: 1.3 ms in the per-pixel walk (0.5 of it lamp-shadow lookups), 0.62 ms light fog. | None: the cost follows the lit area; cone and faint-light exits did not pay ([local-lamp-shadows.md](local-lamp-shadows.md)). | |
| AO 2.7 ms: estimate 1.5, denoise 0.4, composite 0.4. | None: the estimate is bound by its depth reads; a cheaper budget changes the AO ([ambient-occlusion.md](ambient-occlusion.md)). | |

## Round seven: RT shadow edges, near cascades, first sounds (2026-12-22)

Measured in the real game on an RTX 5070 Ti (Vulkan) at 3840x2160 with DLSS Balanced and the settings at or near their
maximum. Races are the same autopilot race in night rain, 35 s each, two runs per case alternating with the old binary.

| Finding | Fix | Measured |
| --- | --- | --- |
| RT sun shadows traced every pixel, though most are fully lit or fully shaded, and 50% resolution broke thin shadows into dashes. | A cheap scout pass finds the edges; only those take the full ray count, at full resolution. Four frames share a larger pattern for the upscaler ([vulkan-ray-shadows.md](vulkan-ray-shadows.md)). | Daytime, eight views, 8 rays: 1.5 ms (50% resolution) to 2.0 ms, against 4.7 ms for 8 rays at 100%. Pixels visibly off a 16-ray 100% image after DLSS: 0.7-1.0% to 0.06-0.13%. In the race: 1.7 to 1.2 ms. |
| The HDR display pass was followed by a copy that changed nothing, the near cascades drew foliage whose shadow falls outside the view's part of the map, and standing cars and props got slightly new poses every frame. | The display pass writes the output itself, that foliage is left out, and standing objects keep their exact pose. | Together with the row above: 81.7 to 89.0 fps with RT sun shadows (1% low 59.9 to 65.4), 85.1 to 87.1 fps without (1% low unchanged at 61.7). |
| The first wind, road noise, siren, horn, whoosh or opponent engine read and decoded its bank on the frame thread. | The game-wide banks of a drive and the engine banks of the other racers go to the decode worker ahead of use, which also hands over the file's bytes. | In a pursuit from free roam, 1.2 to 3.3 ms in four frames to none. Loading the police speech (3 ms, once) stays. |

Seen and left: switching RT sun shadows off while driving takes one long frame (37 ms), which makes the full-size shadow
maps; single frames of 29 ms spent waiting for the GPU appear with the old and the new binary alike.

## Round eight: lamp shadow maps, once-a-second stalls (2026-12-22)

The same race and settings as round seven.

| Finding | Fix | Measured |
| --- | --- | --- |
| With 64 shadowed lamps, most shadow maps in reach of a car, a swaying tree or an animated texture were drawn again in full every frame. | A lamp keeps an image of what stands still, and only the parts of the map that moving casters touch are restored and drawn. Opaque casters whose texture animates no longer count as moving. | Lamp shadows 1.65 to 0.86 ms, their draws 6,300 to 1,250 a frame. With RT sun shadows 78 to 85 fps and 1% low 45 to 64; without, 83 to 89 fps and 48 to 66. |
| Once a second the health history walked every GPU allocation on the frame thread, in normal play too. | Its worker thread makes the report, every five seconds. | 2 ms in one frame of about 85, to none. |
| New meshes of the ray scene were submitted one by one, looked up a texture's layer for every vertex, and scored every texture of every instance. | One submission for all new meshes, the layer kept along runs of the same texture, and each mesh scored once. | Frames where the ray scene took over 0.7 ms longer than its median: 281 to 110 in a race. |
| The lamp grid listed a lamp in the corner cells of its bounding square, which its light cannot reach. | Those cells leave it out. | Within the noise; the image is the same. |

The last three rows together, two release runs per case: with RT sun shadows 85.0 fps before and after, 1% low 65.5 to
67.4; without, 88.6 to 90.0 fps and 67.4 to 69.6. Runs of one binary differ by about 2 fps, so only the 1% low says much.

Tried and dropped, all measured in the same race:

- Lamp lists per 16-pixel screen tile, on top of the world grid: 0.05 ms gained in rain and 0.17 ms dry, after what
  building the lists costs.
- Lamps read from a storage buffer instead of a uniform one: slightly slower.
- Skipping colour and beam reads for lamps that only add a glint: no gain.

What the colour pass still spends in rain (4 ms): the lamps 1.9, cars 1.3 (their reflection ray 0.8, half of it lamps at
the hit), pooled road reflections 0.85, the wet surface 0.55, light fog 0.25, glass 0.2, glare 0.1. The parts overlap.

## Round nine: the safehouse stall and pipelines nothing draws with (2026-12-22)

| Finding | Fix | Measured |
| --- | --- | --- |
| Leaving the world for the safehouse changes the sun glare setting, which prewarms again. By then the scenery materials existed, so it built their 36 clip-plane pipelines for the garage floor's reflection, which holds only a car. | A planar capture builds the scenery and window variants only when it draws scenery or windows. | A player's trace: one frame of 28 s, the first time after an update of the game. Replayed on a cold driver cache: 4.8 s to 1 ms. |
| The ray-traced redraw of pooled roads had pipelines for blend modes and colour formats it never draws in, and those of the cars were built one after another. | Only the main view's format and the two modes it draws in; the cars' on worker threads. | 30 pipelines fewer. Loading a world on a cold driver cache: about 25 to 20 s. |

Where RT sun shadows fall through dense foliage they take 3.5 to 5 ms against 1.5 ms elsewhere, which is most of the
difference between a dip and the average. Tried at four such places and dropped:

- A grid of opacity bounds per texture, to settle most leaf hits without reading the texture: 3.98 to 4.10 ms. One read
  more per hit costs 0.5 ms, so there is little to win, and reading the grid costs as much.
- Leaving out the second half of a pixel's rays when the first half agrees: 0.2 to 0.4 ms gained, as pixels are shaded
  in groups that wait for the slowest. Not worth changing the image for.

Fewer rays do help there (4 instead of 8: 3.7 to 2.5 ms), at the price of noisier edges.

## Round ten: ray-traced geometry of detailed cars (2026-12-23)

| Finding | Fix | Measured |
| --- | --- | --- |
| The hit data of every mesh near the camera shares one buffer of at most 128 MiB, at 64 bytes a vertex. Detailed traffic cars filled it. From then on a mesh that joined could find no room, and the frame packed and uploaded the whole arena (160 MB) again. | A vertex takes 32 bytes: position and texture coordinates as before, colour in its source bytes, the normal as two 16-bit numbers. | A player's trace: 12 such frames of 45 to 54 ms in 20 s, each followed by one of about 30 ms. The same scenes now fill at most half the buffer. |
| The arena kept a second copy of both buffers in memory, resized as meshes joined. | A mesh's data is held until the frame's upload. A buffer that grows is copied on the GPU. | The slowest update along that trace: 11.6 to 2.9 ms, and 19.6 to 3.7 ms with a detailed car. |

## Round eleven: the safehouse, freed memory, first sounds (2026-12-23)

Measured in the career safehouse and its car select at 3840x2160, with the player's mods, capped at 120 fps.

| Finding | Fix | Measured |
| --- | --- | --- |
| mimalloc gives freed memory back on whichever thread allocates once a second has passed. After a car or a set of map sections was dropped, that was one long frame in some unrelated scope. | A thread that draws nothing does it, once a second ([profiling.md](profiling.md)). | Browsing 11 cars: seven frames of 18 to 69 ms to none (both runs with the rest of this round). The thread's turns take up to 15 ms. |
| Each car seen for the first time read the parts of every shared folder again, and unpacked all its vinyls to see which are usable: up to 1.2 GB with high-resolution artwork. | One parts inventory a session. The vinyls are looked through one picture at a time, on up to six threads. | The read of a car: 310 to 350 ms to 50 to 140 ms; about 460 ms for one with 4K vinyls while two are read. |
| The career car select loaded every car again on every step. | The two neighbours and the previous car stay uploaded. | A step to one of them: the next frame. |
| The first thunder, crash or petrol station moment, and the breaker's at the start of a drive, was decoded on the frame thread. | A worker decodes them when the drive starts and they are shared (79 MB). | 70 ms of an 82 ms frame at the start of a drive. |
| The wait for the road gave up after 10 s, while a new build compiles its pipelines for longer: the player ended in the free camera under the map. | It gives up only when nothing loaded for 30 s. | Without a pipeline cache: the car stands on the road. |

In a race the memory freed each second is small (the thread's turns take 0.1 to 2.8 ms), and two runs each way gave the
same frame rate and 1% low (81.7 fps and 60 against 80.9 and 60).

Tried and dropped: one shadow lookup instead of four for lamps seen in a car's reflection, and leaving out lamps behind a
surface earlier. The colour pass stayed at 2.80 ms over eight night views in rain.

## Round twelve: starts and loading screens (2026-12-26)

| Finding | Fix |
| --- | --- |
| A start with empty shader caches built every combination of the scene's pipeline tables, for three picture formats, before the first frame: 857 pipelines with all graphics options on. The window was white and did not answer meanwhile. | A mesh marks the combinations it draws with. Those are built first, on all cores; threads of low priority build the others while the game runs. The format nothing drew into is gone. |
| Nothing showed that the game was starting. | A small window of its own, on its own thread, until the menu can be drawn. It counts the shaders when there are many. |
| The pipeline cache was written when everything was built, so closing the game early lost it. | It is written while the building goes on. |
| A map section that had no ground of its own held up the start of a drive for many seconds. | The world waits only for ground that the current zone brings. The search for the bridge road goes through a grid. |
| The world was built, put in the window and updated in one frame, with the cars read from disk in it. | Each is a frame of its own. The cars are read on the thread that builds the world. |
| Shared sets and map sections went to the graphics card in one piece. | In parts of about 2 MB, at most 10 ms a frame while a loading screen is up. |
| The depth prepass, ambient occlusion and motion passes were dropped whenever the screen showed no camera view, so the first frame after every loading screen made them again. | They rest until the next camera view. |

## Round thirteen: traffic and police car hitches (2026-12-27)

Finding indicator lenses on a car sampled small patches of paint, but decoded each touched texture in full on the
frame thread. The search and lens cut now share a 32-entry cache of 4×4 DXT blocks for that car. They still sample
the same texels of the largest mip. Other formats keep the full decode. The loader, simulation and GPU passes are unchanged.

Release, RTX 5070 Ti, Vulkan, 3840×2160 output, DLSS Performance, High RT, four soft shadow rays, Modern motion blur,
the player's mod selection. Two 33-second traces per build and scene, alternating old and new. FPS columns average
the runs. The 1% low is 1000 divided by the mean duration in ms of the slowest 1% of frames in each run. Worst is
the longest interval across both runs. Counts sum both runs.

| Scene | Average FPS | 1% low FPS | Worst ms | Frames over 25 ms |
| --- | ---: | ---: | ---: | ---: |
| Rockport race, dry | 119.4 → 124.3 | 34.3 → 52.4 | 37.0 → 22.8 | 93 → 0 |
| Rockport chase, heat 3 | 122.9 → 123.8 | 67.1 → 76.2 | 56.3 → 26.5 | 9 → 3 |
| Palmont circuit | 139.8 → 140.4 | 85.7 → 85.2 | 17.0 → 17.0 | 0 → 0 |
| Rockport race, wet night | 90.1 → 91.8 | 31.7 → 44.8 | 37.2 → 25.2 | 98 → 2 |

Each Rockport race installed 51 traffic models. Median install time per run fell from 18.3–20.4 to 9.9–10.9 ms.
Both repeats improved the race and chase lows. Average FPS varied by up to 6% on the same build. Palmont had no
car installs in these windows and its slowest frames spent most of their time recording and submitting GPU work.
The worst chase frame with a car upload fell from 34.7 to 26.5 ms. The old 56.3 ms outlier included 49.9 ms in
frame preparation, cause unknown. A separate 23.6 ms frame included 13.3 ms compiling screen displacement once.

Matched 4K views of two parked traffic cars with indicators held on and off showed no visible change to the lamps.
The 99th percentile of the largest channel difference on the lit rear lenses was at most 1/255. Tests compare block
samples against full DXT1, DXT3 and DXT5 decodes, including partial edges, wrapped UVs and cache collisions.

Left alone: moving lamp fitting onto the model loader could delay the next car. The wet colour pass still took
about 3.9 ms, including 0.8 ms of road reflections. DLSS took 2.3–2.4 ms, motion blur 0.2–0.4 ms and sun shafts
about 0.2 ms. No repeatable graphics or memory bottleneck explained the car stalls.

## Round fourteen — post effects, depth draws and traffic (2026-12-27)

Same setup and definitions as round thirteen, with its result as the new baseline. Two 33-second traces per build
and scene, alternating before and after. The last two columns are mean GPU times in ms. The three effects are
scene treatment, vignette and the screen mask together, including frames that still use the separate draws.

| Scene | Average FPS | 1% low FPS | Worst ms | Three effects | Whole GPU frame |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rockport race, dry | 122.2 → 127.2 | 52.5 → 64.6 | 22.1 → 23.0 | 0.432 → 0.204 | 7.81 → 7.54 |
| Rockport chase, heat 3 | 123.5 → 125.7 | 77.8 → 81.2 | 24.4 → 20.2 | 0.320 → 0.170 | 7.94 → 7.79 |
| Palmont circuit | 139.8 → 142.7 | 80.9 → 82.6 | 17.4 → 65.4 | 0.269 → 0.145 | 6.94 → 6.81 |
| Rockport race, wet night | 91.6 → 91.7 | 46.1 → 53.9 | 24.8 → 23.5 | 0.340 → 0.208 | 10.43 → 10.51 |

- Scene treatment includes the vignette when the next two draws are the vignette and an idle mask. It rounds
  both intermediate results to half precision, like the two images it replaces. Active masks keep their own draws.
  The whole post chain fell from 3.42 to 3.18 ms dry, 3.25 to 3.09 in pursuit and 3.17 to 3.04 in Palmont.
  Wet nights had no consistent overall gain. Post took 3.41 and 3.90 ms against 3.58 and 3.60, with other passes
  including bloom varying between runs.
- Prewarm builds screen displacement for both targets. The pass joins the chain at the first drop as before.
  Inserting it early changed scratch image lifetime and coincided with two wet runs at 3.90 ms post. An earlier
  baseline chase spent 12.9 ms compiling displacement. Warm repeats took 0.2 ms. Neither new chase compiled it.
- Opaque depth and normal draws reuse the bound texture unless writing material guides. Cutouts still bind their
  own texture. Median recording saved 0.02 ms in both races and Palmont. The next encoder finish on a worker
  shortened by 0.25–0.31 ms, overlapping other work. Depth GPU time stayed within 0.003 ms.
- The model loader hands off each car as before. A worker fits its lamps while the frame thread uploads the parts,
  joining in the same install before simulation. Each race installed the same 51 models in order at the first
  traffic update following model customization. Median install times fell from 9.9–10.8 to 6.6–7.1 ms.
  The slowest dry frame containing an upload fell from 22.1 to 17.4 ms. The 23.0 ms frame spent 13.8 ms in the HUD.

At a 30 FPS cap, the first two traffic cars appeared at 10.97–11.04 and 21.17–21.31 simulation seconds
in three baseline races, and at 10.97–11.00 and 21.17–21.20 in two new runs. The later counts and driving
lines varied even between baseline runs. These checks do not establish identical spawns for a whole race.

Matched 4K stills in dry daylight, wet night, Palmont and a car close-up showed no visible regression. The
95th percentile of the largest channel change was 7, 2, 1 and 1 out of 255 respectively. The corresponding
repeat captures of the old build gave 11, 2, 0 and 2. A Vulkan test compares the combined draw with the
separate draws to within one channel step, including transitions to an active mask and frame generation.

One Palmont frame spent 59.4 ms in queue submission, with nearby GPU frames under 8 ms. Its cause is unknown.
The other run peaked at 17.8 ms. No repeat of the 49.9 ms preparation stall from round thirteen.

### Follow-up on lamp fitting and the Palmont stall

The table above used the shared renderer pool for lamp fitting. Up to 13 ray mesh jobs overlapped there, and
a single one took up to 3.8 ms. Finishing command encoders also uses that pool. The final version starts one
scoped thread for the lamps and fits them on the caller if thread creation fails. Four installed cars completed
with all 16 pool workers held. In one more dry race the median cost to start the thread was 0.034 ms on the
caller and 0.267 ms until the worker began fitting. All 51 installs still ran on the first available update.
Median install time was 6.95 ms, average FPS 129.7, 1% low 63.2 and worst frame 19.4 ms.

Three further alternating Palmont runs peaked at 19.8, 17.1 and 16.4 ms before this round and 18.8, 16.2
and 18.2 ms with the final version. None of the 55,928 queue submissions exceeded 15 ms. The longest took
6.46 ms before and 2.38 ms after. The 65.4 ms frame remains unexplained.

### Work measured and left alone

The colour pass took about 3.9 ms on wet nights against 1.8 dry. Switching off one effect at a time between
control intervals gave the following upper bounds. They overlap, and removing any visible effect changes the picture.

| Wet colour work | GPU ms |
| --- | ---: |
| Local lights, including 0.15 for shadow lookups and 0.29 for glints | 1.20 |
| Road redraw, including 0.54 for pools and 0.19 for reflection lookup | 0.79 |
| Wet surfaces | 0.35 |
| Blended layers and soft effects, measured separately | 0.36 and 0.58 |
| Car reflection rays and car raindrops, measured separately | 0.60 and 0.02 |

Sharing the road surface between draws would need a way to preserve reflection inputs and blending order.
Nine trials per alternative against adjacent controls gave the following savings in ms. Vector light masks +0.058,
two early lamp exits +0.001 and −0.004, earlier pool rejection −0.014, earlier glossy cutout rejection −0.031,
hardware face rejection −0.034. The unchanged control measured +0.029 with standard error 0.081. None was kept.
After accounting for nested timers only about 0.03 ms lay outside the top-level GPU scopes. No duplicate draws
were established in ambient occlusion, shadow tracing or the reflection faces.

## Round fifteen — police, HUD and map transitions (2026-12-27)

Same settings as round fourteen. See [the scene timings, ten-minute drive and rejected trials](benchmarks/2026-12-27-frame-times.md).
The repeatable gains were in individual frames and in the amount read during a pursuit.

| Work | Before | After |
| --- | ---: | ---: |
| Shared scenery read for the two roadblock models, direct check | 1218 ms | 68 ms |
| Process reads during 40 seconds of heat 5 | 7.45–7.82 GB | 0.62–1.06 GB |
| Mean preparation of the four largest police car uploads | 13.48 ms | 11.13 ms |
| Peak Custom HUD work in the dry race | 12.80–14.17 ms | 5.94–6.19 ms |
| Peak mesh and texture presentation for the joined map | 113.93–122.21 ms | 6.46–6.88 ms |
| Mean time applying settings on pause | 14.12 ms | 0.02 ms |

The separate roadblock loader change skips unrelated pixels in both passes. Forcing a roadblock in the first
second of the chase gave it physical barriers sooner. Both layouts matched once the props were ready, well
before the measured 35-second heat 5 support delay. Opaque ray meshes skip shadow classification
and triangle partitioning. The Custom HUD paints grit on its loader. The map prepares its active picture on
a worker. Pausing updates sun glare without rebuilding the post passes. Intermittent multi-second stalls were
observed during the investigation. The final paired runs did not reproduce them on either build.

## How to measure

Set `NFSMW_GAME_DIR` to the install first. Then run:

```sh
cargo test --release -p nfsmw --bin nfsmw world_frame_costs -- --ignored --nocapture
cargo test --release -p nfsmw-data --test real_install load_timing -- --ignored --nocapture
```

For timelines, the frame phases are named spans. Open them in Tracy as described in [profiling-bevy.md](profiling-bevy.md).
Build profiles (`release`, `profiling`, `dist`) and the allocator switch are in [profiling.md](profiling.md).
