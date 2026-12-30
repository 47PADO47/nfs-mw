# Enhanced sky prototype

The native Enhanced sky replaces the three authored texture layers with a per-pixel
atmosphere and a shallow cloud volume. Original PC keeps the existing shader and
layer arithmetic. The F8 Sky switch switches the sky independently;
the selection is saved with appearance settings. Existing custom profiles default
to Enhanced sky; choosing Original PC explicitly selects the authored sky.

F8 Sky > Sky details exposes cloud speed (0–4), sun size (0.5–3), sun
brightness (0–3), sky brightness (0.25–2) and extra sunrise/sunset warmth (0–2).
Each control has a reset; Save for startup and named appearance presets retain them.
They affect Enhanced sky only. Cloud speed 0 holds the cloud field. Changing speed
repositions the field. Cloud amount stays under the existing weather controls.

Manual Clock hour changes now seek the Enhanced cloud field as well as the sun.
The seek uses the configured seconds per game hour; it does not advance simulation.
Normal midnight wrapping and weather/speed edits do not seek the clouds. Freeze
time still holds sunlight while wind continues in unpaused gameplay.

## Appearance and integration

- Analytic Rayleigh-shaped colour, forward haze, low-sun reddening and a solar disk.
- The visible disk defaults to 2 times its 0.53-degree baseline. Its size does not
  control shadow softness. SDR sky highlights use a shoulder before adding the
  cloud-attenuated disk, retaining contrast against bright haze/clouds. HDR keeps
  above-white radiance. Optional [bloom and sun glare](bloom-flare.md) are separate native controls.
- The clear day is hazy, as Rockport's is: the authored sky has about 1.5 times as much blue as red light at every hour, clean
  Rayleigh air 5 to 7 times. A little over half of the day sky (`DAY_HAZE`) is therefore haze, which is also brighter (`HAZE_LIGHT`).
  Both fade out as the sun gets low, so sunset and night keep their own colours, and the extra light fades out with the cloud cover.
- A continuous weather coverage field changes cloud density, rather than fading
  separate cloud images. Wind advects periodic 3D gradient/cellular noise. Bounded
  height-dependent wind shear bends the field without stretching it during long
  sessions or hour seeks. Erosion detail moves separately and slowly rises.
  Cloudy weather increases wind speed without changing the update cadence.
- Clouds occupy a 2–6 km slab. A 96–384 step view march integrates extinction
  and illumination. Four sun samples and a four-octave scattering approximation
  provide self-shadowing and softer interior light.
- Cloud light is integrated in linear space, then converted to the native scene
  and cubemap's display-encoded colour contract. Authored fog is decoded before mixing.
- The main view, mirror, car cubemap and wet-road sky use the same shader, weather,
  sun and world-space density. The horizon blends toward the scene fog colour.
- At night the lamps of the cities light the clouds in a dull, nearly neutral grey (`city_sky_glow`, F8 Sky, 0 to 2). It is strongest
  low over the streets, weak in a clear sky, and out of town only a faint light in the direction of the city is left.
- At the existing orbit endpoints, sunlight on clouds and the sun-facing horizon
  become warmer. The opposite horizon retains a cooler tint. The orbit is unchanged;
  this does not add a below-horizon sunset, sun glare or new world-lighting equations.
- Existing shadowed captures and local car irradiance remain in place. This does
  not add unoccluded global sky light to cars inside tunnels.

The 128-cubed base field, 32-cubed erosion field and horizontal weather map are
generated once on the GPU without game assets. Cloud radiance and transmittance
are rendered into a 1536×384 upper-hemisphere map in linear RGBA16F. Nearby views
share that map, including reflection faces and mirrors. The atmosphere and sun disk
are still evaluated per pixel in each view, keeping the solar disk sharp.

The map updates whenever wind time, cloud coverage or sunlight changes. Wind and
slow sun drift rebuild one of eight horizontal row bands per frame, cycling, so each
texel is still a complete single-frame march (at most seven frames old, no blending
with history). Only the frame's own view marches a band; its reflection faces, mirror
and road capture share the map. A visible jump in coverage, sunset warmth or sun
direction rebuilds every row at once, including at frozen time. Each band is marched
from the eye of its own frame, so the map follows a moving camera; only a held map
(no wind) rebuilds every row after a camera move of 32 m. The light
march uses four steps per occupied pair of view samples. Nearby eyes share one
origin: their cloud parallax is approximated because the cloud base is 2 km high.
Cloud detail has a fixed angular resolution and is bilinearly reconstructed;
longitude wraps across the seam. No previous-frame blending or fixed reflection
cadence is introduced. Car and scenery reflection rendering remains independent.

## Sunlight sampling

The daytime march keeps the opacity of each view sample and evaluates the coarser
sunlight field once per adjacent pair. If the samples have opacities A and B,
their visible weights are A and (1 − A) × B. The weighted average position gives
the exact integral of the linear height-dependent fill over the two samples and
approximates direct sunlight. A lone occupied sample keeps its own position.
The early termination test still applies to each sample, including the last odd
step near the horizon. At night the march uses single steps with no sun probes.

The four sunlight intervals are 0.4, 0.7, 1.1 and 1.8 km wide. Each uses its
midpoint and matching noise footprint. This resolves shadows closer to the visible
surface while retaining a 4 km total path. View samples use more of the existing
cellular erosion field to break up edges. The extra detail fades out between
80 and 240 metres per sample so distant clouds and the broad shadow map retain
their coarse filtering. These are artistic choices in the enhanced sky only.

Two occupied samples now take two view density evaluations and four sunlight
evaluations, down from ten evaluations in total. Empty pairs and pairs with
only one occupied sample save no probes. The fraction of occupied pairs varies
with weather, so compare GPU cloud timings on the same view and clock.

The ignored GPU test `paired_cloud_light_matches_per_sample_marches_across_the_hemisphere`
compares full RGBA16F maps at three cloud cover and sun combinations against
an unpaired shader. It checks transmittance and bounds both mean linear RGB
error and the share of texels with a channel error over 0.01.

Below the twilight cutoff (sun direction Z at or below −0.12), the atmosphere
uses the night gradient and fog directly. The solar disk and cloud sunlight
terms are zero. Only pixels within the procedural moon's antialiased edge need
its surface noise. At 95% cloud coverage and above the existing veil hides
both stars and moon, so those calculations are skipped in every view.

## Limits

This is an artistic analytic approximation, **not** an implementation of Hillaire's
multiple-scattering LUT atmosphere. It retains the existing shared sun orbit and
world lighting, including the current clock's dusk-based night behaviour. A full
24-hour solar orbit, moon/stars, city night lighting and exposure need separate work.

Optional [cloud shadows](cloud-shadows.md) project sunlight attenuation onto the city.
Authored weather still controls world sunlight. The flat slab and finite horizon fade approximate a ground-level
sky; flying through clouds is outside the supported camera range. Noise repeats
at large distances. Distant clouds can show noise patterns and blocky detail; these
remain known visual limitations for later refinement. No performance claim is made from shader sample counts alone.

## References

The architecture draws on [Hillaire's atmosphere reference](https://github.com/sebh/UnrealEngineSkyAtmosphere)
(MIT), [SkyGL](https://github.com/kotivas/skygl) (MIT), and
[Godot's shared sky/environment design](https://godotengine.org/article/custom-sky-shaders-godot-4-0/).
Density remapping, cloud-type height profiles and the multiple-scattering approximation
are adapted from SkyGL at `edbbb0148091bd85261dec0a2164bc026ff01a3e`; its MIT
notice is retained in `sky_clouds.wgsl`. Noise generation and renderer integration
are independently implemented. The model follows the base/detail separation
described in [Guerrilla's 2015 cloud presentation](https://www.guerrilla-games.com/read/the-real-time-volumetric-cloudscapes-of-horizon-zero-dawn).
This does not reproduce the complete Nubis or SkyGL renderer.

## Distant cloud sampling

The density textures now contain filtered mip chains. Cloud view and lighting
samples choose their density detail from the ray segment and angular footprint.
A fixed midpoint replaces the interleaved screen pattern; longer horizon paths
use up to 384 samples instead of a fixed 96. This improves the source image
without temporal reconstruction. The shared angular map can still limit distant
silhouettes; this does not extend the day/night orbit.

## Sky variants

A mod's [sky variant](modding/sky-variants.md) (the 2012 mod's **NFS Most Wanted 2012**, Options > Gameplay > Sky) puts cloud domes into
the shared cloud map in place of the march: two equirectangular pictures of the upper hemisphere, blended by the hour of the day clock and
chosen by the cloud cover, lit by a tint, and turned so the sun painted in a dome is under the drawn sun. The atmosphere, the solar disk, the sun
glare, the fog and the stars stay as described above; the moon is the variant's picture at night in the full day/night cycle. While a variant is
chosen the sky is the Enhanced one (the Original PC layers cannot show a panorama) and the procedural cloud shadows are off. Without a
variant nothing here changes.
