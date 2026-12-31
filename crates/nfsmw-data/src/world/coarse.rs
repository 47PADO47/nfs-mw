//! Sections read without the finest levels of their big textures (`docs/texture-streaming.md`). A shared set stays loaded for the whole
//! drive, but most of its textures are far from the car most of the time. Such a set is read **coarse**: the finest levels of its big
//! textures stay in the file, and [`FinerLevels`] says where, so they can be read when the car comes near.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use blackbox_streaming::StreamingSection;
use blackbox_tpk::{LeftOut, PixelFormat, Texture, TextureShape};

use super::SectionData;
use super::section::parse_section;

/// How many of its finest levels a texture gives up at most: half the size on each side per level.
const MOST_SKIPPED: u32 = 2;
/// A texture is made coarser until it is this small.
const COARSE_BYTES: usize = 192 * 1024;
/// The chunk header: id and size, eight bytes.
const HEADER: u64 = 8;
/// Sections start at a multiple of this, and what is inside is aligned from there.
const SECTION_ALIGN: u64 = 0x800;

/// Says by name and name hash whether a texture may be read coarse.
pub type MayCoarsen = dyn Fn(&str, u32) -> bool + Send + Sync;

/// The levels a coarse texture lacks, and where they are.
#[derive(Clone)]
pub struct FinerLevels {
    pub name_hash: u32,
    pub format: PixelFormat,
    /// The size of the texture with these levels.
    pub width: u32,
    pub height: u32,
    /// How many levels are missing.
    pub levels: u32,
    /// Their bytes together.
    pub len: usize,
    source: Source,
}

/// Where levels are: the first one at the offset, the rest after it.
#[derive(Clone)]
pub(super) enum Source {
    File {
        path: Arc<Path>,
        offset: u64,
    },
    /// The whole texture, kept in memory by its owner, and where the levels start in it.
    Memory(Arc<Texture>, usize),
}

impl FinerLevels {
    /// What a coarse read of the file `path` left out of a texture of this format.
    pub(super) fn of(rest: &LeftOut, format: PixelFormat, path: &Arc<Path>) -> Self {
        Self {
            name_hash: rest.name_hash,
            format,
            width: rest.width,
            height: rest.height,
            levels: rest.levels,
            len: rest.len,
            source: Source::File { path: path.clone(), offset: rest.offset },
        }
    }

    /// Read the missing levels, largest first, one after the other.
    pub fn read(&self) -> std::io::Result<Vec<u8>> {
        match &self.source {
            Source::File { path, offset } => {
                let mut file = File::open(path)?;
                file.seek(SeekFrom::Start(*offset))?;
                let mut bytes = vec![0; self.len];
                file.read_exact(&mut bytes)?;
                Ok(bytes)
            }
            Source::Memory(texture, offset) => match texture.data.get(*offset..offset + self.len) {
                Some(bytes) => Ok(bytes.to_vec()),
                None => Err(std::io::ErrorKind::UnexpectedEof.into()),
            },
        }
    }

    /// The size and the bytes of missing level `level`.
    pub fn level(&self, level: u32) -> ([u32; 2], usize) {
        let bytes = blackbox_tpk::mip_level_size(self.format, self.width, self.height, level);
        ([(self.width >> level).max(1), (self.height >> level).max(1)], bytes)
    }

    /// The same without the `count` finest levels, for a player who gave them up in the settings; `None` when no level is left.
    pub fn without_finest(mut self, count: u32) -> Option<Self> {
        if count == 0 {
            return Some(self);
        }
        if count >= self.levels {
            return None;
        }
        let gone: usize =
            (0..count).map(|l| blackbox_tpk::mip_level_size(self.format, self.width, self.height, l)).sum();
        match &mut self.source {
            Source::File { offset, .. } => *offset += gone as u64,
            Source::Memory(_, offset) => *offset += gone,
        }
        self.len -= gone;
        self.width >>= count;
        self.height >>= count;
        self.levels -= count;
        Some(self)
    }
}

/// How many of its finest levels the texture gives up: none when it is small, or when the renderer could not draw the rest compressed.
pub(super) fn skipped(shape: &TextureShape<'_>) -> u32 {
    if !matches!(shape.format, PixelFormat::Dxt1 | PixelFormat::Dxt3 | PixelFormat::Dxt5) {
        return 0;
    }
    let blocks = |level: u32| [shape.width, shape.height].iter().all(|side| side.is_multiple_of(4 << level));
    (1..=MOST_SKIPPED.min(shape.mip_levels.saturating_sub(1)))
        .take_while(|&level| blocks(level) && shape.bytes_from(level - 1) > COARSE_BYTES)
        .last()
        .unwrap_or(0)
}

/// `whole` without its finest levels, and those levels, which `source` has from the first one on. `None` when it is too small for that.
pub(super) fn cut(whole: &Texture, source: Source) -> Option<(Texture, FinerLevels)> {
    let shape = TextureShape {
        name: &whole.name,
        name_hash: whole.name_hash,
        format: whole.format,
        width: whole.width,
        height: whole.height,
        mip_levels: whole.mip_levels,
    };
    let levels = skipped(&shape);
    if levels == 0 || !whole.palette.is_empty() {
        return None;
    }
    let len = shape.bytes_from(0) - shape.bytes_from(levels);
    let texture = Texture {
        name: whole.name.clone(),
        data: whole.data.get(len..)?.to_vec(),
        width: whole.width >> levels,
        height: whole.height >> levels,
        mip_levels: whole.mip_levels - levels,
        palette: Vec::new(),
        ..*whole
    };
    let (name_hash, format, width, height) = (whole.name_hash, whole.format, whole.width, whole.height);
    Some((texture, FinerLevels { name_hash, format, width, height, levels, len, source }))
}

/// Read and parse a section, leaving the finest levels of the big textures `may` accepts in the file `path`. `None` when the section is
/// not built so that this can be done: it must then be read whole.
pub(super) fn load(
    file: &mut File,
    path: &Arc<Path>,
    index: usize,
    section: &StreamingSection,
    may: &dyn Fn(&str, u32) -> bool,
) -> Result<Option<SectionData>> {
    let Some((bytes, packs)) = without_packs(file, section)? else { return Ok(None) };
    let mut data = parse_section(index, &bytes).with_context(|| format!("parsing section {}", section.name))?;
    // The frames of an animation are shown in place of another texture, whose distance is the only one known.
    let frames: std::collections::HashSet<u32> = data.anims.iter().flat_map(|a| a.frames.iter().copied()).collect();
    // Of two textures with one hash the first is drawn, so only that one is made coarser.
    let seen = std::cell::RefCell::new(std::collections::HashSet::new());
    let skip = |shape: &TextureShape<'_>| {
        let first = seen.borrow_mut().insert(shape.name_hash);
        match first && !frames.contains(&shape.name_hash) && may(shape.name, shape.name_hash) {
            true => skipped(shape),
            false => 0,
        }
    };
    for range in packs {
        let (packs, left_out) = blackbox_tpk::read_texture_packs_coarse(file, range, skip).context("texture packs")?;
        for pack in packs {
            for (hash, why) in &pack.failed {
                log::debug!("texture 0x{hash:08X} in {}: {why}", pack.name);
            }
            data.textures.extend(pack.textures);
        }
        data.finer.extend(left_out.iter().filter_map(|rest| finer(rest, &data.textures, path)));
    }
    data.decoded = vec![None; data.textures.len()];
    Ok(Some(data))
}

fn finer(rest: &LeftOut, textures: &[Texture], path: &Arc<Path>) -> Option<FinerLevels> {
    let format = textures.iter().find(|texture| texture.name_hash == rest.name_hash)?.format;
    Some(FinerLevels::of(rest, format, path))
}

/// A section's bytes without its texture pixels, and where the packs are in the file.
pub(super) type Unpacked = (Vec<u8>, Vec<std::ops::Range<u64>>);

/// Replace each plain pack by its info chunk and padding, preserving scroll records and the alignment of
/// subsequent chunks. The separate animation packs stay intact. Compressed sections need a whole read.
pub(super) fn without_packs<F: Read + Seek>(file: &mut F, section: &StreamingSection) -> Result<Option<Unpacked>> {
    let (base, len) = (u64::from(section.file_offset), u64::from(section.size));
    let (mut bytes, mut packs) = (Vec::new(), Vec::new());
    let mut at = 0u64;
    while at + HEADER <= len {
        file.seek(SeekFrom::Start(base + at))?;
        let mut header = [0u8; HEADER as usize];
        file.read_exact(&mut header)?;
        let id = u32::from_le_bytes(header[..4].try_into().expect("four bytes"));
        let size = u64::from(u32::from_le_bytes(header[4..].try_into().expect("four bytes")));
        if id == blackbox_chunk::BARE_JDLZ_ID {
            return Ok(None);
        }
        let whole = (HEADER + size).min(len - at);
        if id == blackbox_chunk::ids::TEXTURE_PACK && whole == HEADER + size {
            let Some(info) = plain_info(file, base + at + HEADER, size)? else {
                return Ok(None);
            };
            packs.push(base + at..base + at + whole);
            // The padding header takes the place of the outer pack header.
            let padding = (size - info.len() as u64) % SECTION_ALIGN;
            bytes.extend_from_slice(&info);
            bytes.extend_from_slice(&0u32.to_le_bytes());
            bytes.extend_from_slice(&(padding as u32).to_le_bytes());
            bytes.resize(bytes.len() + padding as usize, 0);
        } else {
            bytes.extend_from_slice(&header);
            let rest = whole - HEADER;
            let read = file.by_ref().take(rest).read_to_end(&mut bytes)?;
            if (read as u64) < rest {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
            }
        }
        at += whole;
    }
    Ok(Some((bytes, packs)))
}

/// Whether the texture packs at the top level of `range` can be read coarse: none is in a compressed blob or holds compressed textures.
pub(super) fn stored_plain<F: Read + Seek>(file: &mut F, range: std::ops::Range<u64>) -> Result<bool> {
    let mut at = range.start;
    while at + HEADER <= range.end {
        file.seek(SeekFrom::Start(at))?;
        let mut header = [0u8; HEADER as usize];
        file.read_exact(&mut header)?;
        let id = u32::from_le_bytes(header[..4].try_into().expect("four bytes"));
        let size = u64::from(u32::from_le_bytes(header[4..].try_into().expect("four bytes")));
        let pack = id == blackbox_chunk::ids::TEXTURE_PACK;
        if id == blackbox_chunk::BARE_JDLZ_ID || (pack && plain_info(file, at + HEADER, size)?.is_none()) {
            return Ok(false);
        }
        at += HEADER + size;
    }
    Ok(true)
}

/// The info chunk (header included) already needed to distinguish plain and compressed packs.
fn plain_info<F: Read + Seek>(file: &mut F, at: u64, size: u64) -> Result<Option<Vec<u8>>> {
    let mut pos = at;
    while pos + HEADER <= at + size {
        file.seek(SeekFrom::Start(pos))?;
        let mut header = [0u8; HEADER as usize];
        file.read_exact(&mut header)?;
        let id = u32::from_le_bytes(header[..4].try_into().expect("four bytes"));
        let len = u32::from_le_bytes(header[4..].try_into().expect("four bytes"));
        if pos + HEADER + u64::from(len) > at + size {
            return Ok(None);
        }
        if id == blackbox_chunk::ids::TEXTURE_PACK_INFO {
            let mut info = vec![0; header.len() + len as usize];
            info[..header.len()].copy_from_slice(&header);
            let payload = &mut info[header.len()..];
            file.read_exact(payload)?;
            let entries = blackbox_chunk::ids::TEXTURE_PACK_INFO_ENTRIES;
            let compressed = blackbox_chunk::chunks(payload).filter_map(Result::ok).any(|chunk| chunk.id == entries);
            return Ok((!compressed).then_some(info));
        }
        pos += HEADER + u64::from(len);
    }
    Ok(None)
}

#[cfg(test)]
#[path = "coarse_tests.rs"]
mod tests;
