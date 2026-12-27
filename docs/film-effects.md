# Film camera effects

Three optional effects make the picture look filmed. All are **off by default**, each has one strength, and the HUD, the menus and the
rear-view mirror never get them.

| Effect | Config (`[appearance.film]`) | Console | What it does |
|---|---|---|---|
| Film grain | `grain` | `film_grain` | Fine moving noise. Strongest in the darker middle tones, little in the dark, none in black, less than half in a bright sky and in lamps. |
| Lens distortion | `lens` | `lens_bend` | Bends the picture outward a little, as a wide lens does. The corners stay, so there is no border. |
| Chromatic aberration | `fringe` | `colour_fringe` | Red and blue drift apart near the edge of the picture; the middle stays clean. |

The strengths are 0 to 1 in the file and 0 to 100 in the console (`set film_grain 35`). They are on the F8 pages **Advanced** and
**Look** under *Film camera*, where the **Cinematic** switch sets all three to a light mix or turns them all off.

## How it is drawn

One pass (`post/film.rs`, `shaders/film.wgsl`) at the output size. It runs after DLSS, FSR and every other effect on the scene, so an
upscaler neither smooths the grain nor sees a bent image, and before the HDR display mapping and the HUD. In HDR the grain is
therefore relative to the same white as the scene and fades further in what is brighter than white. With everything off the pass is
not in the chain and costs nothing.

- **Grain** changes 24 times a second whatever the frame rate; at one picture per frame it would average away at high frame rates.
  A grain is one pixel up to 1440 lines and grows with the picture above that.
- **Lens distortion** reads the place `p (1 + b r^2) / (1 + b)` for a place `p` of the picture, with `r` the share of the distance to a
  corner and `b` at most 0.12. It reads with a Catmull-Rom filter, so the picture stays sharp. World marks of the HUD project through
  the inverse (`LensBend::shown_at`, used by `HudCamera::project`), so they stay on their places. Menus and the pointer are not
  part of the bent picture and need no correction.
- **Chromatic aberration** scales red outward and blue inward by at most 0.3% of the distance from the centre.

DLSS frame generation makes its pictures from the depth and motion of the straight image. While it is switched on, the lens distortion
and the fringes are left out; the grain stays. The Bevy renderer draws none of them.

The random numbers come from the PCG hash described in Jarzynski and Olano, *Hash Functions for GPU Rendering* (JCGT 2020). The shader
is the project's own.
