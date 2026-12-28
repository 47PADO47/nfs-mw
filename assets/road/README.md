# Asphalt detail field

`asphalt-detail.png` is the tiling field of the road surface detail
([spec](../../docs/specs/road-surface-detail.md)). It is no game texture.

Source: Poly Haven, **Asphalt 03** by Charlotte Baglioni (photography) and Dario Barresi (processing),
https://polyhaven.com/a/asphalt_03. License: **CC0 1.0 Universal**,
https://creativecommons.org/publicdomain/zero/1.0/ (https://polyhaven.com/license). Attribution is optional; this
project credits the authors.

Inputs: the 2K PNG maps `asphalt_03_nor_gl_2k.png` (MD5 `69300de87fa39c4d6f4008f69fda5c3a`) and
`asphalt_03_rough_2k.png` (MD5 `8a4b381a39d40d834398057d3493ca57`) from `dl.polyhaven.org`, as listed by
`https://api.polyhaven.com/files/asphalt_03` (files hash `43fb4f1e6c03b6cff2ae0783f403d5b9e52268be`). The material
covers 2.05 x 2.05 m and tiles.

`tools/bake_asphalt_detail.py` made the file, and remakes it byte for byte from those two maps (numpy 2.5, Pillow 13):

- the normal map's slopes (OpenGL convention) and the roughness lose everything broader than about 4 cm (a Gaussian
  high-pass with sigma 40 source texels, wrapping), because the game's own road textures own that scale;
- slopes and roughness are box-filtered from 2048 to 512 texels (4 mm each over the source's 2.05 m);
- the height is integrated from the slopes (Frankot-Chellappa, spectral derivative), so its slopes follow the
  photographed normals;
- 8-bit grey and alpha, 512 x 512: grey the height (to 4 standard deviations), 128 the mean, one step 0.0030101571 of
  surface slope per texel, the step at which central differences give the source's RMS slope of 0.083 back
  (`SLOPE_PER_STEP` in `crates/nfsmw/src/scenes/world/materials/road_surface.rs`); alpha the roughness, 128 the
  mean, one step 1/1020 of perceptual roughness. 0.45 % of the height texels clip at the 4-sigma range.

The game derives the slopes back from the height (central differences across the wrapping edges) when it loads the
field: the derived slopes correlate 0.75 with the source's high-passed slopes at 512 texels. The file is embedded in
the executable and needs no mod or modded install. 410,527 bytes; `xtask/src/leak.rs` pins it byte for byte.
