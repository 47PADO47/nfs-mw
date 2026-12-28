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
- **Wear.** Textures on the older option's list also get its large patches, plus streaks down walls and blotches of 2.3 and
  0.7 m on level ground. All fields are fixed in the world, centred on their mean in linear light, and gone before a pixel
  covers a quarter of an octave, as on the roads (`road-surface-detail.md`).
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
- Every pixel of such a surface looks up its 8 m cell (in plan, hashed into 4096 slots) and tests the decals listed there, at
  most 24. A cell without decals costs one read.
- Only the main view and the colour guide of Ray Reconstruction draw them, not reflection captures.

## Resources

Two texture arrays and one list texture in the shadow receiver group (three more sampled textures per stage, 21; 22 with
hardware rays), and in the depth prepass while it draws the surface colour. A map takes 1.4 MB and a decal picture (BC3,
1024 x 1024) 1.4 MB of video memory.
