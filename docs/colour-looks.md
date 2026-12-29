# Colour looks

One list decides the colours of the whole picture. It is *Visual treatment* on the F8 pages **Overview** and **Look** and in the Video options
(*Visual Treatment*), and it switches at once, also while driving.

| Look | What it is |
|---|---|
| Original | the [visual treatment](visual-treatment.md) of the original game |
| MW subtle | a share of the treatment of the reference mod |
| Untouched | the scene as it is lit, cut off at white |
| Natural | neutral colours, soft highlights, a little more light |
| Modern | more contrast and colour |
| Film | softer contrast, muted colours, warm highlights |

Every look but Untouched has a strength and keeps its own. **Brighter nights** is separate and off by default: it lifts the dark parts
of the picture as the world turns to night, with any look, and leaves a day alone.

| Console | File |
|---|---|
| `colour_look modern` | `visual_treatment` for the first three looks; `modern_look` in `[appearance.colour]` for the others |
| `colour_look_strength 80` | `treatment_strength` for the first two; `natural`, `modern` and `film` in `[appearance.colour]` |
| `brighter_nights on` | `brighter_nights` in `[appearance.colour]` |

An existing profile keeps its picture: `visual_treatment` `off` is Untouched, `low` is Original at 50%, `high` is Original and
`reference` is MW subtle, each with the strength it had. A modern look does not touch those keys, so a build that does not know it
still shows the treatment.

## The colour steps, in order

"Encoded" is the sRGB-like scale the original's lighting works in: 0.5 looks half as bright as 1. "Linear" is the amount of light.

| # | Step | Works in | In HDR |
|---|---|---|---|
| 1 | The scene: materials, lamps, sky, fog, particles | encoded | the same |
| 2 | DLSS or FSR 3 | encoded, 16-bit float | the same |
| 3 | Auto exposure | encoded; meters the light, multiplies the picture | the same |
| 4 | Bloom | linear | the same |
| 5 | Visual treatment (Original, MW subtle) | encoded, cut to 0..1 before; its highlights [roll off](#highlights-of-the-treatment) | not cut, no roll-off |
| 6 | **Picture step**: brighter nights, then the look, then its tone curve | linear | no tone curve |
| 7 | Vignette, FXAA, a mod's colour cube, radial blur, spatial upscaling, drops on the lens, film effects | encoded | the same |
| 8 | Display mapping | clamp | PsychoV in linear light, then the screen's own peak |
| 9 | SMAA, then the HUD and the menus | display | display |

The interface is drawn after all of this, so no look changes its colours.

The picture step is one pass (`post/picture.rs`, `shaders/picture.wgsl`). Its place is the list `AFTER` in that file: the passes it
follows. Moving the look means changing that list.

## Light above white

Without a look and without HDR output, the scene's materials, sky, windows and cars cut their own result at white, as the original
does. That happens in step 1, before anything else sees the picture, so a tone curve after it has nothing left to work with. While a look is on, those shaders keep what is above white, the
same extension the HDR output uses (`PostChain::keeps_highlights`). The other looks keep the cut, and with it the picture they had.

What the original arithmetic clamps halfway (its ambient and sun light, the lamps' own glow) stays clamped, and textures that were
painted bright or yellow stay so. A look recovers the light on them, not detail that was never stored.

## Highlights of the treatment

The treatment of the original adds tinted light to a picture that can already be full, up to 1.8 times white in red, and then cuts it off
at white. Skies, light sidewalks and yellow leaves lose their detail that way, and their hue shifts, because red is cut first. Its black
curve takes nine tenths of the light from the darkest places.

| Look | Highlights and shadows |
|---|---|
| Original at 100% | exactly the original: cut off |
| Original from 90% to 100% | from the soft form to the original |
| Original up to 90%, MW subtle | highlights roll off, the deepest shadows keep a little more light |

The roll-off (`treatment_composite.wgsl`) starts at 0.55 and bends the light above it so that the brightest value this treatment can make
of white, which it works out per pixel, arrives at white. Nothing is cut and a treatment that adds no light is not changed. As in the tone curve
below, it mixes bending all channels together (65%, keeps the hue) with bending each alone. HDR output takes only the shadows
from it: PsychoV maps the highlights.

## Tone curve and look

They are two functions of the shader, because they do two jobs.

- The **look** (`grade`) is taste: exposure, contrast around middle grey, a lift of the deepest shadows, a tint for shadows and
  highlights, saturation. Contrast is a gain on the brightness of a pixel, so it does not change its colour.
- The **tone curve** (`shoulder`) only fits the light into the screen. Up to its knee it changes nothing, above it bright light bends
  towards white. It mixes two ways of bending: all channels together, which keeps the colour of a lamp but turns bright yellow
  orange, and each channel alone, which keeps yellow but bleaches lamps. Gran Turismo 7 describes such a mix (SIGGRAPH 2025, *Driving
  Toward Reality*); the formulas here are the project's own. HDR output leaves this step to PsychoV.

There is no separate setting for the curve. The game's own light rarely passes white (at noon about half a percent of the picture,
elsewhere next to nothing), so in the same picture the curves are hard to tell apart. Exposure and colour balance make the difference:
the untreated picture is darker than a photo of the same place, and its shade is blue.
