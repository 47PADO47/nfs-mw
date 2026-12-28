# Custom paint response

This is an optional reconstruction enhancement [rewrite], not original PC
shader parity. Custom Glossy paint opts in; Original material families retain
their equations. Other surface layers and indirect lighting are described in
[Custom car materials](custom-car-materials.md). The earlier matte reflection
tuning described here remains separate from those new layers.

F8 > Lighting > Car material response toggles this extension independently of
clearcoat. Vulkan and DX12 support this extension; limited compute backends
retain the legacy response. It defaults on for Custom Glossy; older saved settings inherit that
default. Disabling it restores the legacy response without reloading a car.

The game-specific layer selects perceptual roughness and coat strength from
the installed paint family. These are tuning choices, not measured calibration or a decoding of
the original GLOSS byte. Keep authored GLOSS unchanged in the data model.
The renderer receives generic surface parameters with an explicit opt-in.

At night, hardware reflection hits on ordinary vehicle surfaces use the car
lighting rig. A bright painted panel or printed accessory cannot acquire a
lamp's intensity just because its texture is light. Apply the night exposure
and bright-source controls to the environment independently of the passive
vehicle contribution, including where a ray fades into the probe. Preserve
emissive lights, the daytime response and the road reflection pass.

In Custom Glossy, traffic body paint also uses the coated surface on fixed
liveries. A fixed texture still supplies the pigment and artwork. Use 0.30
roughness and 0.78 coat to soften highlights relative to showroom gloss.
Fixed police liveries use their existing 0.30 roughness and 0.65 coat.
Enable the existing wet film on painted surfaces while keeping background
vehicles on their environment capture. Glass, tires and cargo keep their
separate responses. Original shading and the player's finish stay unchanged.

Use a GGX normal distribution, Smith masking and Schlick Fresnel for the paint
sun highlight. Its width and peak change together; widening the distribution
must not arbitrarily increase integrated energy. Existing authored material
ramps remain inputs to the hybrid model. The installed MATTE01 material has
a zero environment ramp [file]; Custom paint receives a minimum dielectric
reflection with 4 percent normal-incidence gain and a roughness-limited grazing
response [rewrite]. This is an approximate hybrid, not split-sum PBR. This does not make the whole car PBR.

Filter the current environment into a separate cube with roughness levels.
Each level integrates reflected directions using GGX importance sampling and
cosine weights. A fixed sequence avoids temporal noise. Regenerate only when
the source environment changes and a Custom paint surface needs it. Preserve
the original cube, including its mip zero, for legacy and Original draws.
Reduce screen reflection contribution as roughness increases; rough paint
must not recover sharp details through the optional screen-space path.

Rough paint (perceptual roughness at least 0.45) combines the legacy diffuse
result, reflected environment and sun specular in linear light, then encodes
the result for the legacy scene pipeline. The cube is display-encoded, so its
4 percent dielectric reflectance must not multiply encoded bytes directly.
Matte base and coat sample the same linear environment pyramid as layered paint.
Decoding each source sample before filtering preserves bright details in broad reflections; see [reflection filtering](../reflection-filtering.md). There is no ambient floor.

Global clearcoat remains an enable switch. Opted-in paint scales that coat by
its own finish strength; matte uses roughness 0.52 and coat strength 0.25.
Rough paint's coat uses its own broad highlight and filtered environment,
with coat roughness 85 percent of the surface roughness (minimum 0.35).
For satin paint with a fixed vinyl, coverage from the installed artwork mask blends
coat roughness towards 0.23 and coat strength towards 0.82. Covered and uncovered
pixels can share the same RGB. The enhanced body draw samples coverage from its
opaque composite texture. Spoilers without the artwork use the base finish.
Metallic paint retains its neutral clearcoat above a broader, tinted pigment highlight.
Resolved fine flakes vary the direct pigment highlight. Distant flakes contribute its mean.

Gloss, metallic, pearl, chrome and recognized non-paint surfaces now use the
separate layered response. Matte retains its tuned reflection model; indirect
lighting uses the shared linear-light correction. No global exposure or fixed
ambient lift is introduced.

References for the mathematical models: [Filament material and IBL theory]
(https://google.github.io/filament/main/filament.html), sections 4.4 and 9.2.
Equations are independently implemented; no source code is imported.

Validation must cover constant-environment energy, roughness-dependent detail
filtering, environment replacement/restoration, highlight shape, material
isolation and Original pixel regressions on Vulkan and DX12. Compare actual
installed paint at identical camera, lighting, color and exposure.

The standalone car viewer accepts `paint <installed part-name> [RRGGBB]` to
compare actual installed paint at a fixed orbit angle. Its existing model parts
and camera stay in place. This is a developer preview command.
