# World texture scrolling

The installed PC track stores animated UV settings in each 124-byte texture
info record: mode at 0x52, signed step at 0x58, and signed S/T speeds at
0x5a/0x5c. The PC texture setup converts speed using 1/1024 and step using
1/256. Smooth mode 1 adds the fractional part of elapsed seconds times speed
to the diffuse UV. Snap mode 2 first truncates elapsed seconds divided by the
step. A zero step disables snap scrolling. Use the signed fractional part;
repeat sampling handles negative UVs. Mode 0 is stationary. Mode 3 contains
static offset/scale values and is outside this change.

The Rosewood campus fountain uses `TRN_WATERFALL_A`, smooth mode, with a
T speed of 960: 0.9375 texture repeats per second. Its mesh is
`XW_CAMPUS_RINGWALLC_1B_00`. The neighbouring fountain emitter separately
produces mist and sparkle particles.

The global packs carry the same records. In the installed `GLOBALB.LZC`
(read after its compression wrapper is removed), `OBJ_CHECKPOINT_SCROLL`, the
activity marker band texture, uses smooth mode with S and T speeds of 960 and
-160: 0.9375 and -0.15625 repeats per second. Global scroll records apply to
the shared materials as resident section records do.

Texture scrolling runs with the world animation clock and preserves the
texture's normal sampling, filtering and mipmaps. When reading a plain shared
pack with the finest levels deferred, keep the texture info alongside the
non-pixel chunks. The scroll list must be identical to a whole read, even
when no mip levels of a particular texture are deferred. Keep the separate
frame sequences and their original timing. A texture can do both, as the
water sequence does.

The street fountain in D16 also uses `TRN_WATERFALL_A`.
Its water is part of the D56 terrain, with the ordinary world effect. Its
animation comes from the shared Y0 pack. No special fountain material or
projected image is needed.

Compressed packs, alternate material families and exact cross-platform
behavior need separate validation.

NFS: Carbon's packs are of a later version, whose records hold the same fields
at other places: the mode at 0x36, the step at 0x3c and the speeds at
0x3e/0x40. Its fountains are read with them.

See [provenance](../provenance/world-texture-scroll.md).
