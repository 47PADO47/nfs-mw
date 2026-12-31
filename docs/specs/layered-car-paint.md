# Layered car paint [rewrite]

An enhancement of the Enhanced car shading, on by default. It is not a reconstruction of the original: the Original PC
shadings keep their own arithmetic, and `Layered Car Paint` off (Video options, F8 > Lighting > Cars, console
`layered_car_paint off`) restores the response of [Custom car materials](custom-car-materials.md) without a reload. The
setting is `layered_paint` in `[appearance.lighting]`. Shader: `paint_layers.wgsl`.

## What the older response lacked

- The captured surroundings are display-referred and end at white. An open sky is several times brighter than the paint
  below it, so a coat that reflects four percent of a clipped sky hardly shows.
- A surface takes its colour times the light of the rig, without a division by pi, while the highlights did have that
  division inside their distribution. Highlights were therefore about three times too weak against the paint.
- Metallic paint kept most of the flat body colour of solid paint, so the two looked alike.

## Layers

All sums are in linear light. From the outside in:

| Layer | Which paint | Reflectance |
|---|---|---|
| Clear coat | gloss, metallic, pearl, carbon, printed film | 4.5% head on, all of it edge on; sharp; takes its share twice from what lies below |
| Flakes | metallic | the hue of the paint, 5% for black up to 85%; broad; deeper hue at a slant (longer way through the lacquer) |
| Mica | pearl | the edge colour of the installed paint, or the hue turned with the angle for a plain swatch; silky |
| Metal | chrome, bare metal, polished rims | 42 to 95%, tinted; no body colour at all |
| Body | all but metal | the diffuse colour with the sun, sky and bounce light on it |

Colour below a clear coat is deeper than the bare pigment: half of the light leaving it is turned back inside the coat and
passes the pigment again (`under_coat`). White does not change, and two thirds of the lost lightness is given back.

Matte paint has no coat: one broad lobe of a rough lacquer. Printed film over matte paint keeps a gloss of its own by its
coverage. Vinyl on metallic and pearl paint tints the flakes pixel by pixel, so artwork stays readable.

Lamps of the city and headlights spread broadly over flakes and mica in the colour of the paint.

Window glass, lamp glass (`HEADLIGHTGLASS`, `BRAKELIGHTGLASS`) and the panes of traffic all follow one rule: 4% head on,
everything edge on, and what the glass mirrors hides what is behind it. Lamp glass keeps its artwork at full strength.

## The brightness of the surroundings

`open_light` gives a daytime capture its range back: up to 2.8 times for white, a quarter less for shade. The night has its own boost for lamps and signs (`env_lights`), so the factor fades out with the night blend. There the sharp
layers hold the dark, evenly lifted part of the capture back to 40% (`mirrored_light`): mirrored in full it is a grey haze
over the paint.

With ray tracing the sharp layers mirror traced geometry. Without it they use the live capture around the car; broad
layers always use the filtered capture. No ray or texture is added by this response except one more filtered lookup.

The strengths are choices, tuned on photographs of real cars in sun, under cloud and at night; the equations are the GGX,
Smith and Schlick terms already used by the renderer.
