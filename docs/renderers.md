# Renderers and graphics settings

Two things decide how the game is drawn, and they are separate settings:

- **`renderer`** is *who draws*: the native **Black Box** renderer (`blackbox`, the default) or the
  optional **Bevy** renderer (`bevy`).
- **`backend`** is *which graphics API* the renderer uses: `auto`, `vulkan`, `dx12` or `gl`. The Video options
  row **Graphics API (After Restart)** cycles only through the APIs this PC has a GPU for (`auto` is always there),
  and the Bevy renderer skips `gl`.

The Bevy renderer is a **spike**: it draws the world (meshes, textures, fog, alpha test, blending, sky), the post
chain (bloom, tone mapping, FXAA, SMAA, TAA, FSR 1), and the temporal and ray-traced options its build includes
(`fsr3`, `dlss` or `dlss-mock`, `ray-tracing`). It is in the default build, with FSR 3; `--no-default-features` leaves both out. The settings, menu rows
and checks described here work the same way for either renderer. What it draws, how it was measured and what
is missing: [bevy-backend.md](bevy-backend.md). The design is in
[the plan](plans/gfx-renderers/README.md) and [ADR 0004](decisions/0004-swappable-renderers.md).

The default renderer is `blackbox`, with post effects and ray tracing off at native resolution.
Glossy cars use local scenery reflections at medium quality. Off releases their capture resources
and restores the static sky; simple car shading skips captures ([low-end.md](low-end.md)).

## Car reflections

The native renderer captures scenery around the car, including objects behind the main camera, using the
original-style car material response. Video options offer **Car Reflections**: off, low (64-pixel faces
at up to 15 Hz), medium (128 at up to 30 Hz), or high (256 every frame). These rates and sizes are rewrite
tuning choices, rather than recovered retail PC constants. The six faces update together and stay on
the GPU. The player car, HUD and effects are excluded.
The high setting refreshes every rendered frame for high-frame-rate driving. Capture buffers are
reused and all six faces use one queue submission. The optional Bevy backend retains its static sky
and does not offer this capture setting.

Use `--reflections off|low|medium|high`, `NFSMW_REFLECTIONS`, the `reflections` config key, or
`reflections off` / `reflections medium` in the F12 console for comparison. Only the user's base-game
scenery assets are required. This covers paint, glass and other car-shader surfaces; wet-road and water
reflection shaders are separate work. See [the specification](specs/car-reflections.md) and
[provenance](provenance/car-reflections.md) for established behavior and remaining parity limits.

## Choosing a renderer

```toml
renderer = "blackbox"   # or "bevy"
```

or `--renderer bevy`, `NFSMW_RENDERER=bevy`, `set renderer bevy` in the F12 console, or the Renderer
row at the bottom of the Video options (in the main menu and the pause menu). The choice **applies
after a restart**; the console and the menu say so.

If you ask for `bevy` and this build does not have it (it needs the `renderer-bevy` cargo feature, which
is on by default, so only a `--no-default-features` build lacks it), or this PC has no usable Vulkan or Direct3D 12 adapter (the Bevy renderer has no
OpenGL), the game logs why and starts `blackbox` instead. It never fails to start because of the
setting.

## What each renderer can do

| Feature | `blackbox` | `bevy` |
|---|---|---|
| Upscalers `off`, `bilinear`, `fsr1` | yes | yes |
| Anti-aliasing `fxaa` | yes | yes |
| Bloom | yes | no |
| Tone mapping `aces` | yes | yes |
| Anti-aliasing `smaa` | yes (Vulkan, DX12) | yes |
| Anti-aliasing `taa` | no | yes (Vulkan and DX12) |
| Upscaler `fsr3` (temporal, any GPU) | yes (Vulkan, DX12; a device with 4 storage textures and 8 storage buffers per stage) | yes (Vulkan, DX12; `fsr3` build) |
| Upscaler `fsr4` (experimental) | no | not built yet (no tester) |
| Upscaler `dlss` | no | Vulkan, NVIDIA RTX only (`dlss` build; `dlss-mock` runs it as TAA plus FSR 1) |
| `ray_tracing` | no | GPUs with ray queries (Solari, `ray-tracing` build; works on RTX, the look is a stand-in); noisy without DLSS Ray Reconstruction |
| Graphics APIs | Vulkan, DX12, OpenGL | Vulkan, DX12 |

`blackbox` supports OpenGL and low-end PCs. Native Vulkan/DX12 also offer spatial SMAA
and the optional [graphics lab prototypes](graphics-lab.md).
`dlss` needs the NVIDIA DLSS SDK at build time, so it is a separate build option. `dlss-mock` builds without
the SDK. `fsr4` has no tester yet. Frame generation and DLSS 5 are not planned.
Status of each: [upscaling.md](upscaling.md#status) and [status.md](plans/gfx-renderers/status.md).

## The settings

Settings resolve like every other setting: **command line, then environment, then the config file,
then the graphics preset, then the defaults**, key by key. A value that does not parse is ignored with
a warning and the next layer decides.

| Setting | Config key | Environment | Command line | Values | Default |
|---|---|---|---|---|---|
| Renderer | `renderer` | `NFSMW_RENDERER` | `--renderer` | `blackbox`, `bevy` | `blackbox` |
| Graphics API | `backend` | `NFSMW_BACKEND` | `--backend` | `auto`, `vulkan`, `dx12`, `gl` | `auto` |
| Anti-aliasing | `post_aa` | `NFSMW_POST_AA` | `--post-aa` | `off`, `fxaa`, `smaa`, `taa` | `off` |
| Upscaler | `upscaler` | `NFSMW_UPSCALER` | `--upscaler` | `auto`, `off`, `bilinear`, `fsr1`, `fsr3`, `fsr4`, `dlss` | `auto` in a new profile, else `fsr1` |
| Upscale quality | `upscale_quality` | `NFSMW_UPSCALE_QUALITY` | `--upscale-quality` | `auto`, `native`, `quality`, `balanced`, `performance`, `ultra_performance` | `auto` in a new profile, else `quality` |
| Render scale | `render_scale` | `NFSMW_RENDER_SCALE` | `--render-scale` | `50` to `200` (percent) | `100` |
| Upscale sharpness | `upscale_sharpness` | `NFSMW_UPSCALE_SHARPNESS` | `--upscale-sharpness` | `0` to `100` | `80` |
| Tone mapping | `post_tonemap` | `NFSMW_POST_TONEMAP` | `--post-tonemap` | `off`, `aces` | `off` |
| Bloom (native) | `physical_bloom` in `[appearance.optics]` | - | - | `0` to `1` | `0` |
| Ray tracing | `ray_tracing` | `NFSMW_RAY_TRACING` | `--ray-tracing` | `off`, `low`, `medium`, `high` | `off` |
| Preset | `graphics_preset` | `NFSMW_GRAPHICS_PRESET` | `--graphics-preset` | `custom`, `low`, `medium`, `high`, `ultra` | `custom` |

- `upscaler` as `auto` takes `dlss`, else `fsr3`, else `off` ([upscaling.md](upscaling.md#auto)). `fsr1` does nothing at a
  render scale of 100.
- `upscale_quality` sets the render size of the **temporal** upscalers (`fsr3`, `fsr4`, `dlss`):
  `native` 100 %, `quality` 67 %, `balanced` 59 %, `performance` 50 %, `ultra_performance` 33 %
  (`auto` is `quality`). They take their size from it and ignore `render_scale`. `render_scale` and
  `upscale_sharpness` belong to `bilinear` and `fsr1`. See [upscaling.md](upscaling.md).
- A temporal upscaler does its own anti-aliasing, so it replaces `post_aa`.
- `smaa` is spatial AA on native Vulkan/DX12 and Bevy; `taa` is Bevy-only.

### What needs a restart

- **`renderer`** always.
- **`ray_tracing`** switching between `off` and any level, on a renderer that has it. Changing the level
  while it is on does not.
- Everything else applies at once, in the menus and in the console.

### Presets

`graphics_preset` stands for a set of the settings above (and the cost settings of
[low-end.md](low-end.md)); picking one applies all of its keys. `ultra` is new:

| Setting | `low` | `medium` | `high` | `ultra` |
|---|---|---|---|---|
| `post_aa` | `off` | `fxaa` | `fxaa` | `taa` |
| bloom, unless one is set | - | - | `0.3` | `0.3` |
| `ray_tracing` | `off` | `off` | `off` | `medium` |
| `render_scale`, `upscaler` | `75`, `bilinear` | `100`, `fsr1` | `100`, `fsr1` | `100`, `fsr1` |

A preset is a set of *requests*. What a renderer runs is decided afterwards from what it can do, so
**`ultra` on `blackbox` is `high`**: the `taa` and `medium` ray tracing it asks for are downgraded (to
`fxaa` and `off`) with a log line. `ultra` asks for no temporal upscaler on purpose: `dlss` versus `fsr3`
depends on your GPU, and asking for either would make the renderer draw at two thirds resolution.
Choose a temporal upscaler yourself.

## When a renderer cannot do what you asked

The settings are what you *request*; the renderer maps them onto what it can run:

- A missing upscaler falls back along `fsr4 > fsr3 > fsr1 > bilinear > off` and `dlss > fsr3 > fsr1 >
  bilinear > off`. `dlss` or `fsr4` requested on `blackbox` therefore runs as `fsr3` on a device that can
  (else as `fsr1`), at the render size of its quality mode (`dlss` at `quality` is `fsr3` at 67 %).
- A temporal upscaler turns `post_aa` off (it does its own anti-aliasing). A missing `taa` or `smaa`
  becomes `fxaa`, then `off`.
- Ray tracing the renderer lacks is `off`; without a denoiser it is allowed but noisy.

The game **logs every downgrade once, when it changes** (`graphics: upscaler: dlss -> fsr1 (not
supported by the blackbox renderer on vulkan)`), and the F12 console shows the whole picture:

```text
> gfx
renderer:     blackbox
graphics api: vulkan (requested backend: auto)
adapter:      <your GPU>
capabilities:
  anti-aliasing: off, fxaa, smaa
  upscalers:     off, bilinear, fsr1
  tone mapping:  off, aces
  bloom:         yes
  ray tracing:   no
  render scale:  0.25 to 2.00
  BC textures:   yes
  needs restart: nothing
settings (requested -> effective):
  antialiasing    taa       -> fxaa      not supported by the blackbox renderer on vulkan
  upscaler        dlss      -> fsr1      not supported by the blackbox renderer on vulkan
  upscale quality quality   -> quality
  render scale    1.00      -> 0.67      set by the upscale quality
  ...
```

**The console refuses a value the running renderer cannot do** and leaves the setting alone:

```text
> set upscaler dlss
dlss is not available with the blackbox renderer (available: auto, off, bilinear, fsr1)
```

**The menus only offer what works.** A menu row has no greyed-out state, so rows the renderer cannot do
(Ray Tracing, and the Upscale Quality row, which only temporal upscalers use) are *left out*, and the
toggles skip values it cannot run: the Anti-Aliasing row of `blackbox` cycles `off` and `fxaa`.

**Stored values are kept.** A value in the config file for something the running renderer cannot do
(`ray_tracing = "high"`, `post_aa = "taa"`) stays there untouched, so switching renderer later brings it
back; only the *effective* value changes, and the rows show that (a stored `taa` reads as FXAA on
`blackbox`). Changing a hidden row's value is not possible; picking a preset does rewrite the keys it sets.

## The Vulkan pipeline cache

The native renderer keeps the driver's compiled pipelines in a file, so the next start compiles fewer of them and
the first use of an effect or a car shader hitches less (see [low-end.md](low-end.md), "Start-up and first use").
The Bevy backend keeps its own file for the passes it builds (see "Bevy backend" below).

- **Where:** per user, in `<local data dir>/nfsmw/cache/pipelines/`: `%LOCALAPPDATA%\nfsmw\data\cache\pipelines\`
  on Windows, `~/.local/share/nfsmw/cache/pipelines/` on Linux. `BLACKBOX_PROFILE_DIR` moves it to
  `<root>/nfsmw/cache/pipelines/`.
- **Which file:** one per GPU, named `wgpu_pipeline_cache_vulkan_<vendor>_<device>`. The driver checks its own header
  (driver version and UUID) and starts empty on a mismatch or a damaged file, so a stale file costs only the compile
  time it would have saved.
- **When it is written:** after the 300th frame (on a thread of its own), and when the renderer is dropped, each time
  only when something new was compiled. The data goes to a `.tmp` file that is renamed over the old one. A crash before
  the 300th frame keeps the previous file.
- **How large it gets:** a driver never drops a pipeline from its cache, so each new build adds its own. A file above
  128 MiB is not read; that start compiles everything once and its save replaces the file.
- **Backends:** Vulkan only. Direct3D 12 and OpenGL have no such file (the driver keeps its own cache), so nothing is
  read or written there.
- **Safe to delete:** it is derived data and is rebuilt on the next start. Never ship it, copy it to another machine or
  sync it (see [licensing.md](licensing.md)): it belongs to one GPU and one driver.
- **For developers:** `RendererOptions::pipeline_cache_dir` names the directory. Tools and tests pass `None`, which
  keeps no cache. `Renderer::save_pipeline_cache` saves on demand.
- **Bevy backend:** the passes it builds for itself take the cache too: the world effects, the UI layer, FSR 1, the
  radial blur and FSR 3 (`blackbox_gpu_passes::pipeline_cache` is the one copy of the code). It keeps its own file in
  `<local data dir>/nfsmw/cache/pipelines-bevy/` (`BlackboxBevyRenderPlugin::pipeline_cache_dir`), so the two renderers
  never overwrite each other's pipelines. It saves after its 300th frame and when the render world is dropped at exit.
- **SMAA on the blackbox renderer:** SMAA 1x is our own WGSL port in `libs/blackbox-smaa` (MIT-style, from
  [iryoku/smaa](https://github.com/iryoku/smaa), with the `smaa` crate 0.21.0 as the reference). Its three passes take
  the same cache, so they are not compiled from scratch on each start.
- **Not cached on the Bevy side:** Bevy's own pipelines (materials, meshes, lights, and the post-processing Bevy
  builds itself). bevy_render 0.20 creates them with `cache: None`, so the backend cannot cache them from here.

## Checking it

```sh
cargo test -p nfsmw                       # settings, console, menus and fallbacks (no GPU needed)
cargo test -p blackbox-gfx                # the capability resolver
nfsmw view-world --exec "gfx" --exec "set upscaler dlss" --screenshot gfx.png
nfsmw view-world --upscaler dlss --render-scale 100 --screenshot dlss-as-fsr1.png   # logs the downgrade
```

## For developers

`libs/blackbox-gfx` holds the types and the pure `resolve(requested, capabilities)`;
`crates/nfsmw/src/settings/graphics.rs` builds the request from the settings,
`app/graphics.rs` sends it to the renderer (once per change) and logs what comes back,
`settings/availability.rs` answers "does the renderer offer this value?" for the console and the menus,
and `app/render/select.rs` decides which renderer starts.
