//! Compressed packs: one JDLZ / HUFF blob per texture, addressed by file offset.

use blackbox_chunk::Chunk;

use crate::info::InfoRecord;
use crate::layout::PackLayout;
use crate::{Error, Result, Texture, TexturePack};

pub(super) fn read(
    file: &[u8],
    entries: Chunk<'_>,
    layout: &'static PackLayout,
    keep: &impl Fn(u32) -> bool,
    out: &mut TexturePack,
) {
    for e in entries.payload.chunks_exact(layout.entry_len) {
        let hash = u32::from_le_bytes(e[0..4].try_into().unwrap());
        if !keep(hash) {
            continue;
        }
        match read_compressed_texture(file, e, layout) {
            Ok(t) => out.textures.push(t),
            Err(why) => out.failed.push((hash, why.to_string())),
        }
    }
}

/// The fields of one streaming entry: `(hash, file offset, blob size, inflated size)`.
pub(crate) fn entry_fields(entry: &[u8]) -> (u32, usize, usize, usize) {
    let u32_at = |o: usize| u32::from_le_bytes(entry[o..o + 4].try_into().unwrap());
    (u32_at(0), u32_at(4) as usize, u32_at(8) as usize, u32_at(12) as usize)
}

/// The error for a blob that does not lie inside the file.
pub(crate) fn outside_error(hash: u32, offset: usize, csize: usize) -> Error {
    Error::Texture { hash, detail: format!("blob 0x{offset:X}+{csize} lies outside the file") }
}

/// One streaming entry: `{hash, file offset, blob size, inflated size, flags…}`.
pub(crate) fn read_compressed_texture(file: &[u8], entry: &[u8], layout: &'static PackLayout) -> Result<Texture> {
    let (hash, offset, csize, usize_) = entry_fields(entry);
    let blob = offset
        .checked_add(csize)
        .and_then(|end| file.get(offset..end))
        .ok_or_else(|| outside_error(hash, offset, csize))?;
    inflate_texture(hash, blob, usize_, layout)
}

/// Where the trailer of an inflated blob begins: its info record and its platform record, which are the last of it. A record
/// of a version with a tail says itself how long that is, so the one that fits its own length and `hash` is looked for.
fn trailer_start(block: &[u8], hash: u32, layout: &PackLayout) -> Option<usize> {
    let start = |tail: usize| block.len().checked_sub(layout.info.len + tail + layout.plat_len);
    let Some(tail_len) = layout.info.tail_len else { return start(0) };
    let name_hash = layout.info.name_hash;
    (0..=u8::MAX).filter_map(|tail| Some((tail, start(tail.into())?))).find_map(|(tail, at)| {
        let record = &block[at..];
        let fits = record[tail_len] == tail && record[name_hash..name_hash + 4] == hash.to_le_bytes();
        fits.then_some(at)
    })
}

/// Inflates one texture's blob (`usize_` bytes once inflated) and builds the texture from its pixels and trailer.
pub(crate) fn inflate_texture(hash: u32, blob: &[u8], usize_: usize, layout: &'static PackLayout) -> Result<Texture> {
    let err = |detail: String| Error::Texture { hash, detail };
    let block = ea_compress::unwrap(blob)?;
    if block.len() != usize_ {
        return Err(err(format!("inflated to {} bytes, expected {usize_}", block.len())));
    }
    let split = trailer_start(&block, hash, layout).ok_or_else(|| err(format!("no trailer in {usize_} bytes")))?;
    // The trailer is small: copy it, so the inflated block itself becomes the image without a second copy.
    let tail = block[split..].to_vec();
    let (record, plat) = tail.split_at(tail.len() - layout.plat_len);
    let rec = InfoRecord { raw: record, layout };
    if rec.name_hash() != hash {
        return Err(err(format!("trailer names 0x{:08X}", rec.name_hash())));
    }
    let image_end = rec.image_size().min(split);
    // Unconfirmed: a palette, if any, follows the image inside the block.
    let palette = block.get(image_end..(image_end + rec.palette_size()).min(split)).unwrap_or_default().to_vec();
    let mut image = block.into_owned();
    image.truncate(image_end);
    Ok(rec.build(plat, image, palette))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trailer_with_a_name_behind_it_is_found_by_its_own_length() {
        let layout = crate::layout::for_version(8).unwrap();
        let mut block = vec![0; 64];
        let mut record = vec![0; layout.info.len + 9 + layout.plat_len];
        record[layout.info.tail_len.unwrap()] = 9;
        record[layout.info.name_hash..layout.info.name_hash + 4].copy_from_slice(&77u32.to_le_bytes());
        block.extend(record);
        assert_eq!(trailer_start(&block, 77, layout), Some(64));
        assert_eq!(trailer_start(&block, 78, layout), None);
        assert_eq!(trailer_start(&[0; 20], 0, layout), None);
        let fixed = crate::layout::for_version(5).unwrap();
        assert_eq!(trailer_start(&[0; 200], 0, fixed), Some(200 - 0x9C));
    }
}
