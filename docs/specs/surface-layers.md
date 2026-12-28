# Surface layers

Independent enhancement of the native renderer; not original-game parity. Two F8 options on the Materials tab, saved with the
appearance lighting: **Varied surfaces** (with **Surface wear**) and **Decals**. Both are on by default; the Original PC style turns Varied surfaces off. Without a mod
that supplies maps, Varied surfaces still draws the wear and the open ground below, on the textures the game lists; Decals has
nothing to draw and is greyed out. With them off every texture is read as authored. While Varied surfaces is on, the older [texture variation](texture-variation.md) is off.

Shader: `surface_layers.wgsl`; data: `gpu/surface_layers.rs`, `blackbox_gfx::SurfaceLayers`. Mods supply the maps
and the decals ([api-surfaces.md](../modding/api-surfaces.md)); the game itself has none.

## Varied surfaces

A picture with joints stays exactly where it is. Nothing slides, so joints, relief, gloss, signs and shadows of cut-outs keep
their places and there are no seams.

- **Variation map.** A 512 x 512 picture beside the texture. Its colour is a gain that evens the picture out: per brick for
  bricks, blocks, planks and panels, by local means for mortar and for pictures without regions. Its alpha is the number of
  the brick. A brick then takes the mean colour of another brick of the same picture, chosen by a hash of the repeat and
  the brick's number. This is the mean exchange of Lutz and Gilet, "Real-time by-example texture synthesis and filtering
  using local statistics exchange" (Computer Graphics Forum 45, 2026, doi:10.1111/cgf.70355), written from the paper. Here
  the target is the inverse gain at a random texel of the map, which needs no second table.
- **From afar** the exchange fades out before a pixel covers a brick, and the evened mean stays. The map has its own mips: the
  mean of the gains and the most frequent brick.
- **Wear.** A listed material has a slow drift in value and warmth over 19 m and 7.5 m. Upright faces also
  get runs of damp in groups separated by clean stretches. The same broad fields control where the runoff
  starts and how much fine detail shows. The downward streaks combine 48 cm fans with 9.5 cm trails.
  Each octave fades with the screen footprint. Materials with a gain map or their own stain treatment take
  62% of the effect. The slider scales the result in stops, from none at zero to twice the stops at 200%.
  Wear is anchored in world coordinates. The shader does not assume a UV seam is the foot of a wall.
  Authors place contact marks and drip origins at actual edges with decals.
- **Open ground** (grass, earth, cliffs: the textures the older option shifts) is read with hex tiling: three reads at random
  offsets, blended near the edges of hexagons (Mikkelsen, "Practical Real-Time Hex-Tiling", JCGT 11, 2022), without the
  rotation, because mown stripes and relief have a direction.

Limits: shapes do not change, so a sharp crack or chip still repeats. Ray-traced hits show the authored picture.

## Decals

A decal is a rectangle on a surface with a picture, projected in the surface's own shading. It is lit, shadowed, fogged and
wetted like the surface, cannot flicker against it and follows its relief. **Paint** covers the colour, a **stain**
multiplies it.

- A decal shows on surfaces within 0.25 m of its plane that face the same way within about 40 degrees, and only to a viewer
  in front of it, so it does not come through a thin wall.
- It lies on opaque world textures except glass, water, plants and the sky. Cars and people do not take it. A prop that is
  knocked away leaves the decal behind.
- Each surface pixel looks up its 8 m cell in plan. The low 14 hash bits choose one of 16,384 slots.
  Four more bits select a bit in the slot's 16-bit presence mask. An absent bit ends the lookup after one read,
  even when distant cells share the slot. A hit still tests the projected rectangles in order, at most
  24 listings per slot. The header occupies 256 KiB. A slot collision can add work but cannot project a
  distant picture onto a different surface.
- Only the main view and the colour guide of Ray Reconstruction draw them, not reflection captures.

## Relief and gloss

A normal-mapped receiver can also sample a companion BC3 layer. The packed placement holds a
seven-bit colour index and the stain bit in the centre texel. The up texel's fourth component
holds the one-based companion layer, zero for colour alone. Companion layers follow the colour
pictures in the existing array. A missing companion consumes no layer and disables relief for
that picture. The colour-only passes keep their original projection.

After the plane and rectangle tests, a companion's alpha offsets the projected UV along the view ray
by up to 6 mm of signed height. Limit grazing slopes to four and reject samples beyond the border.
Sample both pictures at this UV with the original gradients. Red and green give right and down
normal components. Rotate them with the placement, then project the result onto the material's
tangent frame and renormalise. Blue replaces specular intensity. Composite both in placement order
with the colour coverage before wet shading. This local parallax does not change silhouettes or
cast shadows.

## Resources

Two texture arrays and one list texture in the shadow receiver group (three more sampled textures per stage, 21; 22 with
hardware rays), and in the depth prepass while it draws the surface colour. Each map and each BC3 decal picture (1024 x 1024) uses about 1.4 MB of video memory.
The arrays hold up to 64 maps and 128 colour pictures, each with at most one optional companion of the same size.
