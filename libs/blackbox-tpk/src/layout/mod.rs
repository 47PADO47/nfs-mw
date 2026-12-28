//! Record layouts per TPK version.
//!
//! Each supported version gets one file with a [`PackLayout`] constant. Add a
//! game by adding its version here once its layout is documented in
//! `docs/formats/textures.md`.

mod v5;
mod v8;

use std::ops::Range;

/// Field offsets inside one `TextureInfo` record.
#[derive(Debug, Clone)]
pub struct InfoLayout {
    /// Fixed part of a record.
    pub len: usize,
    /// Offset of the byte that says how many bytes follow the fixed part, in versions whose records differ in size.
    pub tail_len: Option<usize>,
    pub name: Range<usize>,
    pub name_hash: usize,
    pub image_placement: usize,
    pub palette_placement: usize,
    pub image_size: usize,
    pub palette_size: usize,
    /// `u16` each.
    pub width: usize,
    pub height: usize,
    pub compression_type: usize,
    pub mip_levels: usize,
    /// `ApplyAlphaSorting`: set on textures drawn alpha-blended and depth-sorted (glass, leaf cards).
    pub alpha_sorting: usize,
    pub alpha_usage: usize,
    pub alpha_blend: usize,
    /// `Flags` (`u8`): bit 1 marks textures drawn on both faces.
    pub flags: usize,
    /// `TilableUV` (`u8`): the axes the texture repeats on, bit 0 across and bit 1 down.
    pub tilable_uv: usize,
    /// How the texture moves (`u8`), and where the `i16` step and the two `i16` speeds of it begin.
    pub scroll_mode: usize,
    pub scroll: usize,
}

/// Everything version-specific about a pack.
#[derive(Debug, Clone)]
pub struct PackLayout {
    pub version: u32,
    /// Which game(s) are known to use it, for messages and docs.
    pub used_by: &'static str,
    pub info: InfoLayout,
    /// Size of one platform (`Comps`) record and the offset of its D3DFORMAT.
    pub plat_len: usize,
    pub plat_format: usize,
    /// Size of one streaming entry (compressed packs).
    pub entry_len: usize,
    /// Alignment of `TexturePackDataArray`'s payload.
    pub data_align: usize,
}

impl InfoLayout {
    /// The records of a `TextureInfo` table, one after the other. Ends at a record that does not fit.
    pub(crate) fn records<'a>(&'static self, mut table: &'a [u8]) -> impl Iterator<Item = &'a [u8]> {
        std::iter::from_fn(move || {
            let tail = match self.tail_len {
                Some(at) => usize::from(*table.get(at)?),
                None => 0,
            };
            let (record, rest) = table.split_at_checked(self.len + tail)?;
            table = rest;
            Some(record)
        })
    }
}

/// All supported layouts.
pub const LAYOUTS: &[&PackLayout] = &[&v5::V5, &v8::V8];

/// The layout for a `TexturePackInfoHeader` version.
pub fn for_version(version: u32) -> Option<&'static PackLayout> {
    LAYOUTS.iter().copied().find(|l| l.version == version)
}
