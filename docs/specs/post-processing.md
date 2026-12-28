# Post-processing

Design of the optional image effects of this rewrite. They are new; the original game has none that
this reproduces, so nothing here is a claim about the original.

- **Sources read:** public descriptions only: Krzysztof Narkowicz, "ACES Filmic Tone Mapping Curve"
  (2016); the Call of Duty: Advanced Warfare post-processing talk (SIGGRAPH 2014, the 13-tap downsample);
  Timothy Lottes, "FXAA" (NVIDIA white paper, 2009) and the public walkthroughs of FXAA 3.11.
- **Data inputs:** none from the game; the effects read the rendered scene.

## Behaviour

The scene is drawn into an HDR image (`Rgba16Float` when the GPU can render to, blend into and filter it,
else the surface format). A chain of fullscreen passes then reads it and the last pass, `resolve`,
clamps to the display range and writes the surface. The effects sit at the front of the chain, in this
order, each present only when enabled:

1. **Bloom.** Highlights are picked in linear light, reduced over at most six half-size images and blended back, so an
   even area keeps its brightness: see [bloom and camera glare](../bloom-flare.md).
2. **Tone mapping.** `colour = aces(max(c, 0) * exposure)` per channel with
   `aces(x) = clamp(x (2.51 x + 0.03) / (x (2.43 x + 0.59) + 0.14), 0, 1)`. `aces(1) = 0.804`.
3. **FXAA.** Per pixel: skip when local luma contrast is below `max(0.0312, 0.125 * max luma)`; estimate
   sub-pixel aliasing from the 3x3 neighbourhood (strength 0.75); decide whether the edge is horizontal or
   vertical; move half a texel across the edge; walk along it both ways (up to 12 steps, growing from 1 to
   8 texels) until the luma departs from the edge's mean by a quarter of the steepest gradient; shift the
   sample across the edge by `0.5 - (distance to the nearer end) / (edge length)` when that end lies on
   the right side of the edge; finally sample there. Colours are clamped to 0..1 for the luma decisions
   because, without tone mapping, highlights may exceed 1.

Bloom and tone mapping work in linear HDR values; FXAA assumes display-range colours, so it follows
tone mapping. The game's art is authored for a non-sRGB pipeline and the surface is UNORM, so "linear"
here means "the values the game always wrote".

## Constants

| Constant | Value | Reason |
|---|---|---|
| Bloom levels | at most 6 | covers about 1/64 of the screen width of blur |
| FXAA edge threshold, minimum, sub-pixel | 0.125, 0.0312, 0.75 | the usual "default quality" values |
| Exposure range | 0.1 to 8 | renderer API; the game keeps 1.0 |

## Defaults

All three are off, so the frame passes through only `resolve` and stays pixel-identical to the frame
without this feature. A filmic curve changes the authored look, bloom softens bright areas and
FXAA softens textures; none is a fair default for a game that is being restored faithfully.

## How to check it

Compare the screenshots of [post-processing.md](../post-processing.md): the default must equal an
earlier build's capture; ACES must darken and flatten; bloom must spread the light of lamps without
brightening even areas; FXAA must change edge pixels only (flat areas stay equal).
