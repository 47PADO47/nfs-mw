//! Finding packs, reading their header and dispatching on the pack form.

mod coarse;
mod compressed;
mod plain;
mod ranged;

use blackbox_chunk::{Chunk, ids};

use crate::layout::PackLayout;
use crate::{Error, Result, TexturePack, layout};

pub use coarse::{LeftOut, TextureShape, read_texture_packs_coarse};
#[cfg(test)]
pub(crate) use compressed::read_compressed_texture;
pub use ranged::{read_texture_packs_ranged, visit_textures_ranged};

fn cstr(b: &[u8]) -> String {
    let len = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..len]).into_owned()
}

/// Every texture pack in `file` (a whole file with any wrapper removed).
///
/// Compressed packs address their blobs by offset into `file`, so pass the whole
/// file, not just the pack chunk.
pub fn read_texture_packs(file: &[u8]) -> Result<Vec<TexturePack>> {
    read_texture_packs_filtered(file, |_| true)
}

/// Like [`read_texture_packs`], but only the textures whose name hash `keep` accepts are
/// copied or decompressed. A rejected texture is skipped before its pixels are touched,
/// so it appears in neither `textures` nor `failed`. Everything else is unchanged.
pub fn read_texture_packs_filtered(file: &[u8], keep: impl Fn(u32) -> bool) -> Result<Vec<TexturePack>> {
    blackbox_chunk::find_all(file, ids::TEXTURE_PACK).into_iter().map(|pack| read_pack(file, pack, &keep)).collect()
}

fn read_pack(file: &[u8], pack: Chunk<'_>, keep: &impl Fn(u32) -> bool) -> Result<TexturePack> {
    let err = |detail: &str| Error::Pack { offset: pack.offset, detail: detail.to_owned() };
    let info = pack.child(ids::TEXTURE_PACK_INFO).ok_or_else(|| err("no TexturePackInfo"))?;
    let header = info.child(ids::TEXTURE_PACK_INFO_HEADER).ok_or_else(|| err("no TexturePackInfoHeader"))?;
    let (mut out, layout) = parse_header(pack.offset, header.payload)?;

    if let Some(entries) = info.child(ids::TEXTURE_PACK_INFO_ENTRIES) {
        compressed::read(file, entries, layout, keep, &mut out);
    } else {
        plain::read(pack, info, layout, keep, &mut out).map_err(err)?;
    }
    Ok(out)
}

/// An empty [`TexturePack`] named by its `TexturePackInfoHeader` payload, with the layout of the header's version.
/// `offset` is the pack chunk's offset in the file (for error messages).
pub(crate) fn parse_header(offset: usize, header: &[u8]) -> Result<(TexturePack, &'static PackLayout)> {
    if header.len() < 0x60 {
        return Err(Error::Pack { offset, detail: "TexturePackInfoHeader too short".to_owned() });
    }
    let version = u32::from_le_bytes(header[0..4].try_into().unwrap());
    let layout = layout::for_version(version).ok_or(Error::UnsupportedVersion { offset, version })?;
    let out = TexturePack {
        name: cstr(&header[0x04..0x20]),
        filename: cstr(&header[0x20..0x60]),
        version,
        textures: Vec::new(),
        failed: Vec::new(),
    };
    Ok((out, layout))
}
