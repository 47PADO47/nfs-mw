# Post-processing

Two optional effects run on the finished 3D scene: bloom and spatial anti-aliasing.
They are separate switches, **all off by default**, so the default image is exactly the one the game
drew before they existed. The HUD and the menus are drawn afterwards and are never affected.
The design is in [the spec](specs/post-processing.md).

| Effect | Config key | Environment | Command line | Values (default first) |
|---|---|---|---|---|
| Anti-aliasing | `post_aa` | `NFSMW_POST_AA` | `--post-aa` | `off`, `fxaa`, `smaa`, `taa` |
| Colour grading strength (of a mod's grading, below) | `grading_strength` | `NFSMW_GRADING_STRENGTH` | `--grading-strength` | `0` to `1` (default `1`) |

Bloom has a strength, `physical_bloom` in the `[appearance.optics]` table: see [bloom and camera glare](bloom-flare.md).

Settings resolve like every other setting: command line, then environment, then the per-user config
file, then the default. A value that does not parse is ignored (with a warning) and the next layer
decides. Values are lower case; `FXAA`, `on` or `ultra` are rejected. The key `post_tonemap` of older files is ignored: the ACES
tone mapping it chose is gone, and the picture is as with `off`.

The Video options have Anti-Aliasing on the first page and Bloom on the Advanced page. The change shows at once and is
saved when you leave the settings screen. In the F12 console, `get post_aa`, `set post_aa fxaa` and the shorthand
`post_aa fxaa` (likewise `physical_bloom 30`, in percent) read and change the same settings for the run; they are not saved.

`smaa` runs spatial SMAA 1x on native Vulkan/DX12 and on Bevy. `taa` remains Bevy-only
([renderers.md](renderers.md)); native logs a downgrade to FXAA for a stored TAA request.
The Anti-Aliasing menu row cycles only the values the renderer can run. The separate
[graphics lab](graphics-lab.md) offers live comparisons without more menu rows.

## What each effect does

- **Bloom.** Bright lights glow softly: part of their light is spread over several half-size images and blended back,
  so an even area keeps its brightness. It is native only and not in the Original PC style.
- **Anti-aliasing (`fxaa`).** Smooths jagged edges and shimmering thin lines of the 3D scene with a
  single cheap pass (FXAA, written from the published description of version 3.11). It blurs textures
  very slightly. With render scale below 1.0 it runs before the image is scaled up, which is what
  upscalers want as input.
- **Anti-aliasing (`smaa`).** Native SMAA 1x detects edges and computes spatial blending weights
  on the display image after upscaling. It has no jitter or frame history. The UI is drawn afterwards.

The effects run in a fixed order: bloom, the [colour look](colour-looks.md), anti-aliasing. Anti-aliasing comes last so it
sees the final colours. The speed and pursuit radial blur is not a setting: the game drives it each frame,
and it runs after these effects, before the speedbreaker vignette and the HUD. It is in the chain only
while the blur is on, so it costs nothing otherwise (see [speed effects](specs/speed-effects.md), section 4a). Each effect that is off costs nothing: no pass is created for it. With all
of them off the scene is drawn straight into the window; bloom draws it in a 16-bit float
image (twice the memory and bandwidth), FXAA alone in the window's own format.

The native F8 Look tab also offers a separate vignette intensity slider. It
darkens the scene edges without changing the HUD. Its default is off, and it is
suppressed during active DLSS Frame Generation to avoid interpolation artifacts,
and excluded from the rear-view mirror. The original treatment screen-gain map
is neutral so its embedded vignette does not stack with this setting.

A scene can also hand the renderer a **grade** with the same per-frame screen effects (`FocusFilter::grade`, a
`ScreenGrade`): a darkening vignette that multiplies the frame towards a colour at the screen edge, a colour multiplier
and a contrast about mid grey. It is not a setting: only a mod's nitrous variant uses it today
([nitrous variants](modding/nitrous-variants.md)). The native renderer draws it as one pass right after the radial
blur (`post/grade.rs`), in the chain only while the grade is not neutral; the Bevy backend ignores it.

A mod can also give the picture a **colour grade** with 3D look-up tables (cubes): one filtered 3D texture sample per pixel, right
after these effects, with a strength (`grading_strength`, the Video row Color Grading Strength) and, between two cubes, a blend by the
hour and the weather. Its look is chosen with the Color Grading row (Video page), which shows only while a mod offers one; off by
default. The native renderer draws it; Bevy ignores it. [Spec](specs/colour-grading.md).

## The last step to the screen

The scene is drawn and changed in 16-bit colour. A clear night sky covers only some eight steps of an 8-bit screen, so rounded
as it is it shows wide bands. In every style but Original PC the last copy to the screen adds noise of at most one step before
it rounds (`post/dither.rs`): blue noise with a triangular spread, the same in every frame, fading out at pure black and pure
white. It comes after the upscaler and the colours and before the HUD, so a generated frame has it too. HDR10 output does the same with its
ten-bit steps (`shaders/fg_hdr10.wgsl`); scRGB output is 16-bit and needs none.

## Checking them

Screenshots go through the same chain (`--screenshot`), so effects can be compared without a window:

```sh
nfsmw view-world --drive --drive-script "2" --screenshot base.png
nfsmw view-world --drive --drive-script "2" --exec "set physical_bloom 30" --screenshot bloom.png
nfsmw view-world --drive --drive-script "2" --post-aa fxaa --screenshot fxaa.png
nfsmw view-world --drive --drive-script "2" --exec "set post_aa smaa" --screenshot console.png
```

The renderer's own checks are `cargo test -p blackbox-render` (shader validation, parameter layouts,
chain planning) and, on a machine with a GPU,
`cargo test -p blackbox-render -- --ignored post_effects` (light
spilling from a bright square, a slanted edge before and after FXAA, the order of the chain).

## Licences and credits

The bloom filters are the 13-tap downsample and 3x3 tent upsample described in public conference talks. FXAA is an independent
implementation of Timothy Lottes' published algorithm; no code of the NVIDIA reference header was
copied. All shader code is the project's own (MIT OR Apache-2.0).

Film grain, lens distortion and chromatic aberration have [their own page](film-effects.md).

See [Bloom and camera glare](bloom-flare.md) for the native optical effects.
