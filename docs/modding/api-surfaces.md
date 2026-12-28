# Mod files: variation maps and decals (`surfaces/`)

A mod can make repeating walls differ from place to place and put graffiti, posters and dirt on the world, without code. The
renderer side is in [specs/surface-layers.md](../specs/surface-layers.md). The player switches both off in F8, Materials.

`surfaces/<name>.toml` next to the mod's `files/`; every path is under `files/`:

```toml
format = 1
places = "SURFACES/PLACES.txt"

[[picture]]                       # at most 64 for all mods together
name = "TAG_01"
file = "SURFACES/TAG_01.dds"      # DXT5, 1024 x 1024, all 11 mip levels
blend = "paint"                   # paint covers, stain multiplies

[[map]]                           # at most 64 for all mods together
texture = "ARC_BROWNBRICKWALL"    # the stored name of the texture it belongs to (at most 23 characters)
file = "SURFACES/M_BRICK.dds"     # uncompressed RGBA, 512 x 512, all 10 mip levels
```

A picture or map that a later mod names again is replaced. A file that is missing or of another kind is logged and left out.

## Places

One decal per line; `#` starts a comment:

```text
# NAME  x y z  nx ny nz  width height  roll  opacity  [r g b]
TAG_01  120.0 -40.0 13.2  0 1 0  2.4 1.2  -3  0.9
LEAK_02 131.5 -40.0 14.0  0 1 0  0.8 3.0   0  0.6  0.9 0.85 0.8
```

Metres in the world, z up. The position is the middle of the decal and must be within 0.25 m of the surface; the normal points
out of the surface. The top of the picture is world up along the surface (+y on level ground), and roll turns it
counterclockwise as seen from in front. Keep the outer 8 texels of a picture transparent, and give transparent texels the
colour of their neighbours, or edges show a rim.

Place leaks under a real ledge, dirt where walls meet pavement, and sparse chips on the exposed faces.
Avoid covering every repeat. The renderer lists up to 24 decals per hashed grid slot and logs excess
placements. Prefer a single picture of a cluster where several marks overlap. Reuse a picture name
from an enabled base pack to add placements without spending another picture slot. If the base pack
is absent, the game skips those placements.

## Maps

Each texel of a map belongs to the texel of the picture at the same place.

- Colour: the gain `2^((v / 255 - 0.5) * 4)` in linear light, per channel, that brings the place to the mean of its kind. In a
  brick: the mean of all bricks divided by the mean of this brick. In mortar, or a picture without bricks: the wanted
  mean divided by the local mean.
- Alpha: the number of the brick, 1 to 255; 0 for mortar and pictures without bricks. Bricks with a number swap colours.
- Mips: the mean of the colours and the most frequent alpha.
