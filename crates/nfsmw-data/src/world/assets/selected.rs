//! Selected shared models without decoding unrelated meshes or texture pixels.
use std::io::{self, Read, Seek, SeekFrom};

use super::*;
use crate::world::coarse;

impl SharedAssets {
    /// Read only models with the supplied name hashes and the textures/animation frames they use.
    /// Two bounded passes allow textures and animation definitions to precede their models in other sections.
    pub fn load_selected(dir: &GameDir, track: &str, hashes: &[u32]) -> Result<Self> {
        if hashes.is_empty() {
            return Ok(Self { assets: Vec::new() });
        }
        let index = WorldIndex::open(dir, track)?;
        let mut file = dir.open_file(&index.stream_file)?;
        let mut solids = Vec::new();
        let mut anims = Vec::new();
        for i in index.shared() {
            let section = &index.sections[i];
            // The texture section alone can be several GiB. Keep the alignment of the geometry and
            // animation chunks, falling back to the original bytes for compressed sections.
            let bytes = match coarse::without_packs(&mut file, section)
                .with_context(|| format!("reading model data in section {}", section.name))?
            {
                Some((bytes, _)) => bytes,
                None => dir
                    .read_range(&index.stream_file, u64::from(section.file_offset), section.size as usize)
                    .with_context(|| format!("reading section {}", section.name))?,
            };
            solids.extend(
                blackbox_solid::read_solids_filtered(&bytes, |hash| hashes.contains(&hash))
                    .with_context(|| format!("selected solids in section {}", section.name))?,
            );
            anims.extend(blackbox_tpk::read_texture_anims(&bytes));
        }
        let needed = texture_hashes(solids.iter().flat_map(|solid| solid.texture_hashes.iter().copied()), &anims);
        let mut textures = HashMap::new();
        for i in index.shared() {
            let section = &index.sections[i];
            let mut source = Section::new(&mut file, section.file_offset, section.size)?;
            for mut pack in blackbox_tpk::read_texture_packs_ranged(&mut source, |hash| needed.contains(&hash))
                .with_context(|| format!("selected textures in section {}", section.name))?
            {
                crate::texture_packs::apply_file(dir, &index.stream_file, &mut pack.textures);
                for texture in pack.textures {
                    textures.entry(texture.name_hash).or_insert(texture);
                }
            }
        }
        Ok(Self::assemble(solids, anims, textures))
    }
}

pub(super) fn texture_hashes(hashes: impl Iterator<Item = u32>, anims: &[TextureAnim]) -> HashSet<u32> {
    let mut hashes: HashSet<u32> = hashes.collect();
    // Match SharedAssets::assemble: only animations referenced directly by a selected model contribute frames.
    let frames: Vec<u32> = anims
        .iter()
        .filter(|anim| hashes.contains(&anim.name_hash))
        .flat_map(|anim| anim.frames.iter().copied())
        .collect();
    hashes.extend(frames);
    hashes
}

/// Make the same section-relative offsets available to the seekable reader as to the slice reader.
/// Pack alignment and compressed entries are relative to the section, even far into the track file.
struct Section<'a, R> {
    stream: &'a mut R,
    start: u64,
    len: u64,
    position: u64,
}

impl<'a, R: Seek> Section<'a, R> {
    fn new(stream: &'a mut R, start: u32, len: u32) -> io::Result<Self> {
        let (start, len) = (u64::from(start), u64::from(len));
        if stream.seek(SeekFrom::End(0))? < start + len {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        stream.seek(SeekFrom::Start(start))?;
        Ok(Self { stream, start, len, position: 0 })
    }
}

impl<R: Read> Read for Section<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let count = buf.len().min((self.len - self.position) as usize);
        let read = self.stream.read(&mut buf[..count])?;
        self.position += read as u64;
        Ok(read)
    }
}

impl<R: Seek> Seek for Section<'_, R> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let pos = match from {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::Current(delta) => self.position.checked_add_signed(delta),
            SeekFrom::End(delta) => self.len.checked_add_signed(delta),
        };
        let pos = pos.filter(|&p| p <= self.len).ok_or(io::ErrorKind::InvalidInput)?;
        self.stream.seek(SeekFrom::Start(self.start + pos))?;
        self.position = pos;
        Ok(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn section_uses_relative_offsets_and_never_reads_its_neighbours() {
        let mut file = Cursor::new(b"prefixABCDtail");
        let mut section = Section::new(&mut file, 6, 4).unwrap();
        assert_eq!(section.seek(SeekFrom::End(-2)).unwrap(), 2);
        let mut bytes = [0; 8];
        assert_eq!(section.read(&mut bytes).unwrap(), 2);
        assert_eq!(&bytes[..2], b"CD");
        assert!(section.seek(SeekFrom::Current(1)).is_err());
        assert_eq!(section.seek(SeekFrom::Current(-3)).unwrap(), 1);
        assert_eq!(section.seek(SeekFrom::Start(0)).unwrap(), 0);
        assert_eq!(section.read(&mut bytes).unwrap(), 4);
        assert_eq!(&bytes[..4], b"ABCD");
        assert!(Section::new(&mut file, 6, 9).is_err());
    }
}
