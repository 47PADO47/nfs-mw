# Filtered reflection quality [rewrite]

The local capture remains sharp for Original PC materials, polished chrome and
clear puddles. Enhanced materials use a separate GGX-filtered environment.
This extends the existing paint filter rather than adding another reflection
technique. There is no new temporal history, reprojection or extra geometry ray.

## Spatial filtering

The integration source has nine spatial mip levels at up to 256 texels per cube
face. The first level averages a bounded source footprint (up to 8x8 samples),
then subsequent levels average four child texels. GGX samples the resulting
pyramid through seamless cube views across face boundaries. Encoded and linear source pyramids keep the two existing material
contracts separate. Both sums now share a single source fetch per tap. Decode
each linear sample before averaging. A 1024-pixel face uses 4×4 samples per
seed texel, or 6,291,456 source reads across all six faces instead of 12,582,912.

GGX integration selects source LOD using the sample probability and its solid
angle, so rare samples over broad lobes represent an area rather than isolated
sharp texels. It retains 64 deterministic samples and cosine normalization.
With N = V, tangent-space directions, cosine weights and source mip levels
depend only on roughness. Build that kernel once per level when binding the
source, drop below-horizon taps, and reuse it across both outputs.
The output has eight roughness levels with a 128x128 base face (previously 64).
The integration and source texture storage totals approximately 10 MiB, versus
0.5 MiB for the previous filter, independent of the capture resolution. This is
additional to the raw capture, RT caches and other renderer resources.

Resources and bindings persist between updates. Rebuild only after the source
changes and a consumer needs filtering; a cached frame records no filtering
dispatches. Partial cube refresh still waits for a complete face cycle before
refreshing the filtered copy and diffuse lighting. Scheduling and reprojection
remain separate follow-ups.

## Split-sum response on layered finishes

The enhanced car material response combines the GGX-filtered environment with
an integrated scale and bias for Schlick Fresnel, weighted by correlated Smith
visibility. The 64×64 RG16F table costs 16 KiB. Columns sample the square root
of N·V to retain grazing detail. Rows sample perceptual roughness. Each cell
averages 512 deterministic visible normals sampled via the spherical cap of
[Dupuy and Benyoub](https://arxiv.org/abs/2306.05044). The residual weight
is G2(V,L) / G1(V). Below-horizon light contributes zero to the average.
Build once per process, with no external assets, per-frame integration or extra
reflection rays. The process uses the same minimum slope as the direct lobe.

This affects the body, flake, clearcoat and wet film response of opted-in
materials. Thin glass keeps its separate opacity and angle-dependent model.
This is single-scattering specular IBL. The capture still has limited range,
and the artistic lighting rig and display-encoded scene remain in use.

## Consumers and boundaries

Custom paint, carbon, glass and metal retain their material roughness and blend
between raw sharp reflections and the filtered environment. Legacy matte paint
retains its encoded averaging/finish tuning; layered materials use linear IBL.

Enhanced wet-road redraws also bind the filtered environment. The probe fallback
uses roughness 0.32 for a water film, approaching 0.07 for standing water. Clear
puddles retain the raw capture. Exact SSR/RT geometry hits are unchanged. Rough
secondary metal hits in road RT also use the filtered probe. Capture passes bind
the static fallback, avoiding a read/write feedback loop with their own cube.

This does not fix missing reflected geometry, approximate RT hit shading,
transparency, or single-ray roughness integration. Original PC sampling and
capture texels are unchanged. Unsupported compute devices keep the raw fallback.

## Validation and references

GPU regressions cover constant energy, a sub-texel checker moving between phases,
continuous colors across cube edges, probe replacement/restoration, material
isolation and original material fixtures. Separate ignored timestamp diagnostics
measure filter rebuild/cache cost and synthetic six-face/one-face/cached captures.
Those diagnostics are not a gameplay benchmark or a frame-rate guarantee.

The mathematical reference is Filament's [pre-filtered importance sampling]
(https://google.github.io/filament/main/filament.html#annex/importancesampling/pre-filteredimportancesampling),
under Apache-2.0. Sampling, footprint reduction and the Rust/WGSL implementation
are independent; no code was copied. The earlier source review of rustyAC's
[CSP research](https://github.com/thesupersupersigma/rustyAC/blob/master/docs/csp/rendering_config.md)
(GPL-3.0-or-later, reference only) motivated reviewing the existing filter.
Its CSP notes are research, not an implemented dependency.
