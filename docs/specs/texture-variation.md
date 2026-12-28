# Texture variation

Independent enhancement of the native renderer; not original-game parity. One F8 option on the Materials tab, **Texture
variation**, off by default and saved with the appearance lighting. With it off every texture is read once, as authored.

Large tiled ground and wall textures repeat every 5-60 m. On open grass, long cliffs and long concrete walls that shows as
a grid. The option treats a named list of textures (`scenes/world/materials/variation.rs`) in one of four ways. Road strips
have their own option (`road-surface-detail.md`, "Road variation"); facades, windows, cut-outs and decals are never touched.

## Shifted ground

Open grass, earth, cliff faces and plain cracked concrete have no joints, stripes or signs, so parts of them can be read at
another place of the same picture. A smooth value noise over the texture coordinates (one cell per repeat) picks one of
eight offsets, and the picture blends into the next offset where the noise moves between them; the difference between the two
reads moves the seam, which keeps it from showing as a soft line. This is technique 3 of Inigo Quilez's article "Texture
repetition". Both reads use the pixel's own gradients, so the mip level stays that of the single read.

- Normal-mapped materials (`normal.wgsl`) move their diffuse, normal and specular maps together. Parallax relief is marched at
  the offset that weighs most at the pixel.
- Mown stripes and field bands only move along the longer side of the picture.
- The slope pictures with grass over a band of rock (`TRNS_CLIFFC`, `TRNS_GRASSC`) never move: the band would climb into the grass.

Cost where it applies: one more read of each map.

## Sliding walls

Brick, stone and stained concrete repeat along the wall; across it runs an authored picture with a coping at the top and dirt
at the foot. Those textures are only read at another place along their length, so every course, coping and drip line stays
level and the two reads meet in a seam of 56 % of a band (60 % on open ground).

- The noise that picks the offset is in world metres, not in texture repeats. Copies of one model share their coordinates,
  and would otherwise all look the same.
- The offsets of neighbouring bands are multiples of the golden ratio, so they are always far apart.
- The noise spans four offsets. With eight, changes up to every 20 cm showed as curved bands on plain concrete. A second noise
  of 20 cm, a fifth of an offset either way, roughens the line of each change.
- A picture that holds several equal panels moves by whole panels. The joints meet and the panels are shuffled: the canal
  walls (quarters), the freeway barrier (eighths), the stadium wall (quarters).

## Stains of single panels

A picture of one panel or bay cannot slide. Its joints and details stay, but the stains that an eighth of the picture shows are
divided out and replaced with those from elsewhere along the wall. Only brightness changes, by at most -22 % and +28 %: more
would copy a pillar's outline onto the brick next to it. The reads use the mip level the pixel covers when that is coarser,
so the effect goes away with distance instead of shimmering.

Cost: three reads of a small mip level of the diffuse map.

## Textures of mods

A mod's texture asks for a treatment with the end of its name (`docs/modding/api-replace.md`, "Texture variation").

## Tone

All listed textures get soft brightness patches that are anchored in the world: value noise in three dimensions (so walls vary
along their height too) at 50, 17 and 5 m, and a warmer or cooler hue over 35 m. Each octave is centred on its mean and scales
linear light, so the surface as a whole keeps its brightness. An octave fades out before a pixel covers a quarter of its size.
Ground takes the full strength, built surfaces 55 % of it (45 % of the hue). Grass edges, paths and other strips that join the
shifted ground take the ground's tone, so both sides of a join change together. All use one field, so neighbours agree.
