# Enhanced world ambient lighting

This optional enhancement replaces part of the ambient response on world,
tree, prelit prop and normal-mapped scenery materials. Original PC style and
unlit/no-fog artwork retain their equations. It does not add global illumination.

The CPU projects a deterministic analytic sky/ground field into nine RGB
spherical-harmonic coefficients. The atmosphere follows the existing enhanced
sky's broad gradient, sun direction, sunset warmth and cloud-coverage colour.
It excludes the sun disk: direct sunlight already supplies that energy.
With the authored sky, ambient and fog colours supply the broad sky estimate.
Ground reflectance is a neutral estimate, not a road texture or car-local capture.

Cosine convolution uses band factors 1, 2/3 and 1/4. The field is normalized
to unit mean per colour channel in the existing display-encoded material domain.
The authored ambient already contains weather/time colour; this avoids tinting
blue dusk shadows blue a second time while retaining directional colour variation.
Each surface's authored ambient colour, intensity, baked vertex colour and AO
remain inputs. The directional ratio is bounded to 0.45–1.65 and blended with
uniform ambient (default 65%). Normal-mapped roads evaluate the perturbed normal;
wet films use their water normal. Direct sunlight and specular are unchanged.

This is not a physical radiometric conversion of original artwork. It avoids
adding a second ambient light and preserves weather-dependent authored intensity.
Cloud positions, wind and camera orientation cannot flicker the field. Coverage
and sun changes are continuous. There is no history, noise, GPU readback, extra
geometry pass, shadow map, texture allocation or per-pixel texture sample.
The small CPU projection and nine-term shader evaluation still require profiling.

The global field cannot detect a tunnel or nearby wall. Baked occlusion remains
essential; this does not reconstruct local bounce or remove baked lighting.
The existing cloud-shadow pass stays independent; this field uses mean coverage.
Cubemap/mirror captures share the same world field without feeding their own
reflections back into ambient light. Primary raster materials are covered;
off-screen RT-hit material shading remains an approximation.

Enhanced style enables it. F8 > Lighting > Directional sky and ground light
provides an immediate comparison; Advanced world lighting controls the balance.
The game menu's existing Enhanced style is the normal entry point. No new preset
family or redundant quality switch is introduced. Older custom settings keep it
off until selected. Settings save the override and balance independently.

Traffic and police paint families (`TRAFFIC_` and `COP_`) receive a restrained
coated finish, including fixed-livery cars that cannot be repainted. The authored
textures, reflection strengths and material identities stay intact. This uses the
existing shared environment fill with its authored diffuse-light response.
Precoloured traffic atlases keep their authored diffuse energy instead of the
player-car material's linear-albedo fill uplift. Indirect and upper/lower strength
controls retain their existing captured-light behaviour.
Traffic is still limited by the shared capture, rather than per-vehicle probes.
Background vehicles keep filtered cubemap reflections without the player's nearby
placement correction or sharp RT/screen-space reflection pass. Only identified
body paint receives the restrained coated finish. Other traffic materials keep
their authored response, except `DULLPLASTIC` cargo/trim which explicitly removes
specular/reflection layers and clearcoat. Its diffuse ramps are capped at unity
to remove the authored 1.2x boost on already-coloured cargo atlases. This policy
is limited to background vehicles; player-car material and indirect-light response are unchanged.

## Directional ambient occlusion

F8 > Lighting > World lighting > Directional AO (bent normals) uses the open
direction estimated by XeGTAO to steer the sky and ground field. It requires
directional sky and ground light and either XeGTAO method. The feature is
off by default and stores its setting with the appearance profile.

It adjusts only the existing diffuse ambient term on eligible world
receivers. The scalar AO still applies once. Open surfaces retain their
authored direction. Capture views and surfaces without screen AO keep their
ordinary direction. See [ambient occlusion](ambient-occlusion.md) for filtering.

## Roughness-based world highlights

F8 > Materials > Roughness-based world highlights gives normal-mapped scenery
a dielectric GGX highlight with Smith visibility and Schlick Fresnel, using the
same roughness for sunlight and local lamps. It preserves the existing display
colour domain, texture gains, vertex lighting and wet reflection masks. Known
stock asphalt strips use perceptual roughness 0.86, known concrete sidewalk
textures use 0.68, and other normal-mapped scenery uses 0.78. The values are
artistic defaults, and the stock diffuse identifiers come from the texture
inventory in [the road texture format notes](formats/chameleon-road-textures.md).
The water film and puddles retain their own shading.

World highlight anti-aliasing optionally widens the highlight based on the
screen-space variation of the shading normal. It works at render resolution
before upscaling and can be compared independently with DLSS enabled. Both
controls default off. Original PC projection retains its authored highlights.
The equations follow the repository's existing car BRDF and
[Filament's material notes](https://google.github.io/filament/main/materials.html).
No reference shader code or visual assets were imported for the highlights.

The Materials tab's Asphalt detail, Road variation and Road paint material options add close-range
relief, world-anchored tone and wear variation and a paint response to the road strips; see
[road surface detail, road variation and road paint](specs/road-surface-detail.md). All default off.

## References

The SH diffuse irradiance principle is described in
[Google Filament](https://google.github.io/filament/Filament.html#lighting/imagebasedlights/irradianceenvironmentmaps)
(Apache-2.0), already credited in NOTICE. Implementation is independent, reusing
this renderer's SH basis and atmosphere equations. No external code or assets
were imported.

Compare fixed views in sunny/cloudy weather and at low sun. Inspect road fill,
wall and rock faces, tree crowns and shaded props. Baked dark crevices should
remain dark. Drive into tunnels and check for overly blue fill or washed-out
surfaces. Traffic bodywork should have broader reflections than glass or chrome.
