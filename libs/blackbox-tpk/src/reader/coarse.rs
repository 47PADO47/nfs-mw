//! Packs read without the finest levels of their big textures: what is left out is said, so it can be read when it is needed.

use std::io::{Read, Seek};

use super::ranged::{Wanted, read_wanted};
use crate::{PixelFormat, Result, TexturePack, mip_level_size};

/// What a texture is, before its pixels are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureShape<'a> {
    pub name: &'a str,
    pub name_hash: u32,
    pub format: PixelFormat,
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
}

impl TextureShape<'_> {
    /// The bytes of the levels from `first` on.
    pub fn bytes_from(&self, first: u32) -> usize {
        (first..self.mip_levels).map(|level| self.level_bytes(level)).sum()
    }

    /// The bytes of one level.
    pub fn level_bytes(&self, level: u32) -> usize {
        mip_level_size(self.format, self.width, self.height, level)
    }
}

/// The finest levels of a texture that a read left in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftOut {
    pub name_hash: u32,
    /// The size of the texture with these levels.
    pub width: u32,
    pub height: u32,
    /// How many levels were left out.
    pub levels: u32,
    /// Where they are in the source, largest first, one after the other.
    pub offset: u64,
    pub len: usize,
}

/// What a coarse read leaves in the source.
pub(super) struct Coarse<'a> {
    /// How many of a texture's finest levels to leave out.
    pub skip: &'a dyn Fn(&TextureShape<'_>) -> u32,
    pub left_out: Vec<LeftOut>,
}

/// Like [`read_texture_packs_ranged`](crate::read_texture_packs_ranged) for the chunks in `range` of the source, but `skip` says for
/// each texture how many of its finest levels to leave out. At least one level is always read. Only the textures of plain packs without
/// a palette are asked about; a compressed texture is inflated whole.
pub fn read_texture_packs_coarse<R: Read + Seek>(
    src: &mut R,
    range: std::ops::Range<u64>,
    skip: impl Fn(&TextureShape<'_>) -> u32,
) -> Result<(Vec<TexturePack>, Vec<LeftOut>)> {
    let mut wanted = Wanted {
        keep: &|_| true,
        coarse: Some(Coarse { skip: &skip, left_out: Vec::new() }),
        take: &mut |pack, texture| pack.textures.push(texture),
    };
    let packs = read_wanted(src, range, &mut wanted)?;
    let left_out = wanted.coarse.map(|coarse| coarse.left_out).unwrap_or_default();
    Ok((packs, left_out))
}
