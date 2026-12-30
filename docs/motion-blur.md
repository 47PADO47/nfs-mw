# Motion blur

The Video page and the F8 panel offer three choices:

- **Off**
- **Original**: the original's radial blur. The edges of the picture smear away from its middle at high speed
  (`docs/specs/speed-effects.md` section 4b). `motion_blur_strength`, 0 to 2.
- **Modern**: every pixel is smeared along its own movement on screen. `[modern_motion_blur]`: `enabled`, `strength` 0 to 1
  and `camera_turns` 0 to 1. Native renderer only; another renderer draws the original's.

A profile without the table keeps the original's blur. The rest of this page is about the modern one.

## What it blurs

- **Travel** in full: road, walls, props and traffic that pass by.
- **Turning** for a small share (`camera_turns`, 0.15): the shader works out what a camera that only turned would do and
  shortens the movement by it. The direction stays the one on screen.
- **The player's car** not at all. Inside the car's box the car itself is what stands still, so the body stays sharp and the
  road under it streaks.
- **Almost still pixels** not at all: near the vanishing point, and the camera's small shakes.

The shutter stays open for `strength` / 60 seconds, whatever the frame rate, so 60 and 120 frames a second look the same. With
frame generation a streak is at most half the way between two drawn frames. A streak ends at 5.5 % of the picture's height.

Nothing is blurred on the first frame after a camera cut, in menus, in scenes, with the free camera, while the world is held,
in the mirror and in single-frame captures.

## Passes

`libs/blackbox-render/src/gpu/post/motion_blur.rs` and `shaders/motion_blur.wgsl`. The motion vectors are those of the
temporal upscaler; without one the motion pass runs for the blur alone, without jitter. The blur runs on linear light after the
upscaler and before exposure and bloom, so the interface is never touched.

1. Velocity and distance per pixel, at half the output size. The nearest surface around a pixel speaks for it.
2. The longest movement per tile of 32 pixels, then of a tile and its neighbours.
3. Up to 20 samples along that movement, weighted by distance and by whether each sample's own movement reaches the pixel.
4. The result over the full-size picture; pixels that stand still keep the full-size picture.

Moving glass and lettering use the part's previous transform in the shared motion vectors. The motion pass starts its own
depth image with opaque depth and keeps the nearest visible layer. Texture gaps leave the background vector intact. The
lighting passes still use opaque surfaces. Detached parts have their own identities from the frame they break free.

The velocity pass draws the already exposed streaks again to exclude them from the gather. It approximates the player's
nitrous jet with discs along the visible path. Gas samples only other gas, following the exhaust with a little lag towards
the tip. The maximum length is 0.5% of the image height. These effect footprints never enter the upscaler's vectors.
Other particles still use background motion. Rain is drawn after blur because its streaks already include camera motion
(`rain_after` in `gpu/post/mod.rs`).

The tiles and the weights follow McGuire et al., *A Reconstruction Filter for Plausible Motion Blur* (2012), and Guertin et al.,
*A Fast and Stable Feature-Aware Motion Blur Filter* (2014).
