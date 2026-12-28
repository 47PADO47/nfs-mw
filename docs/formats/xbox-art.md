# Xbox 360 disc artwork

## Disc and archive **[verified on the USA edition]**

The read-only importer recognizes the XDVDFS descriptor 32 sectors into a game partition at byte 0 or
0xFD90000. A sector is 2,048 bytes. The descriptor starts with `MICROSOFT*XBOX*MEDIA`, followed by the
root directory's sector and byte length as little-endian u32 values. Each directory is a tree of entries.
The two u16 child offsets count four-byte units from the directory start. Zero means no child. Next come
the sector and length, an attribute byte (bit 4 marks directories), a one-byte name length and the name.
The launcher checks the SHA-256 of `default.xex` without executing it. The complete image was tested.
The partition-only layout has not been tested with a retail image.

`NFS/ZDIR.BIN` has 1,390 records of six little-endian u32 values. Fields 0, 1, 2 and 4 give the
[hash](models.md) of the uppercase backslash path, the number of the ZZDATA archive, the sector within
it and the byte count. The launcher checks each requested range against its archive and its measured
SHA-256 before decoding it. The lookup table in `crates/nfsmw-launcher/src/xbox/usa.rs` contains only
measurements. The disc supplies all pixels.

## Textures **[verified]**

The streamed [v5 packs](textures.md) share their 24-byte entry layout with PC. There are 10,874 matching
vinyl and mask IDs in 43 nonempty packs. Each has one linear 1,024 × 1,024 image. The eight selected
sky records include four linear 1,024 × 512 images and four tiled caps. The caps have five levels from
256 down to 16. The last occupies the upper right quadrant of a 32 × 32 tile. Reverse each four-byte
pixel. Use the PC trailer with the new image layout, byte count and D3D format 21. Preserve the other
sky records byte for byte. Rebuild offsets and containing lengths after compression.

The other selection contains 71 images from the world stream and one from InGameA. They match PC names
and hashes, are larger on both axes with the same aspect ratio and passed a thumbnail comparison.
The table specifies each compressed section's range, then each image's hash, byte offset in the
unpacked section, dimensions and format. The first entry uses the uncompressed InGameA bundle.
Stream blocks have logical offsets and may be out of order. Plain console data arrays align to 4,096 bytes.
The importer untiles the top level in units of 4 × 4 blocks, swaps bytes within each u16, and regenerates
the smaller levels in the same BC1, BC2 or BC3 format. All 72 top levels match the reference conversion.

The 2D tile layout follows the address mapping documented by [Xenia](https://github.com/xenia-project/xenia)
and [ReXGlue SDK](https://github.com/rexglue/rexglue-sdk) (both BSD-3-Clause). Independent Rust implementation.
