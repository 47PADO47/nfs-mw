//! Reads the files of a CD or DVD image (`.iso`): the ISO 9660 directory tree, with the long Joliet names when the disc has them.
//!
//! The image is a file the user made of a disc they own. Nothing here gets around a copy protection: a protected or encrypted
//! file is read as the bytes it is. Every number in the image is checked against the file before it is used.
//!
//! Layout: ECMA-119 (ISO 9660), and the Joliet supplement for the second volume descriptor with UCS-2 names.

mod directory;
#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub use directory::Entry;

/// The size of a sector of the images this reads.
pub(crate) const SECTOR: u64 = 2048;
/// The first volume descriptor.
const DESCRIPTORS: u64 = 16;
/// The most descriptors looked at.
const MAX_DESCRIPTORS: u64 = 32;

/// Why an image does not read.
#[derive(Debug, thiserror::Error)]
pub enum DiscError {
    #[error("cannot read the disc image: {0}")]
    Io(#[from] io::Error),
    #[error("this is not a disc image with files in it (no ISO 9660 volume)")]
    NotADisc,
    #[error("this is a raw copy of a disc (2352 bytes a sector); save it as an ISO file first")]
    RawSectors,
    #[error("the disc image is damaged: {0}")]
    Damaged(&'static str),
}

/// An open disc image and the list of its files.
#[derive(Debug)]
pub struct Image {
    path: PathBuf,
    volume: String,
    files: Vec<Entry>,
}

impl Image {
    /// Open the image at `path` and read its directory tree.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, DiscError> {
        let path = path.into();
        let mut file = File::open(&path)?;
        let length = file.metadata()?.len();
        let volume = find_volume(&mut file, length)?;
        let files = directory::read_tree(&mut file, length, volume.root, volume.joliet)?;
        Ok(Self { path, volume: volume.name, files })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The name the disc was given.
    pub fn volume(&self) -> &str {
        &self.volume
    }

    /// Every file, with its path in the disc.
    pub fn files(&self) -> &[Entry] {
        &self.files
    }

    /// Open one file of the disc for reading.
    pub fn read(&self, entry: &Entry) -> io::Result<Section> {
        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(entry.start))?;
        Ok(Section { file, start: entry.start, length: entry.size, at: 0 })
    }
}

/// One file of the disc, as a stream of its own.
#[derive(Debug)]
pub struct Section {
    file: File,
    start: u64,
    length: u64,
    at: u64,
}

impl Read for Section {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let left = self.length.saturating_sub(self.at).min(buffer.len() as u64) as usize;
        let read = self.file.read(&mut buffer[..left])?;
        self.at += read as u64;
        Ok(read)
    }
}

impl Seek for Section {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.length.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        let place = target.and_then(|at| Some((at, self.start.checked_add(at)?)));
        let Some((at, place)) = place else { return Err(io::ErrorKind::InvalidInput.into()) };
        self.file.seek(SeekFrom::Start(place))?;
        self.at = at;
        Ok(at)
    }
}

/// The volume whose tree is read.
struct Volume {
    name: String,
    root: directory::Extent,
    joliet: bool,
}

/// The Joliet volume when there is one, else the plain one.
fn find_volume(file: &mut File, length: u64) -> Result<Volume, DiscError> {
    let mut best: Option<Volume> = None;
    for index in 0..MAX_DESCRIPTORS {
        let at = (DESCRIPTORS + index) * SECTOR;
        if at + SECTOR > length {
            break;
        }
        let mut sector = [0u8; SECTOR as usize];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut sector)?;
        if &sector[1..6] != b"CD001" {
            break;
        }
        let joliet = sector[0] == 2 && matches!(&sector[88..91], b"%/@" | b"%/C" | b"%/E");
        match sector[0] {
            1 | 2 if sector[0] == 1 || joliet => {
                let root = directory::root(&sector)?;
                let name = directory::text(&sector[40..72], joliet).trim().to_owned();
                if joliet || best.is_none() {
                    best = Some(Volume { name, root, joliet });
                }
            }
            255 => break,
            _ => {}
        }
    }
    match best {
        Some(volume) => Ok(volume),
        None if is_raw(file)? => Err(DiscError::RawSectors),
        None => Err(DiscError::NotADisc),
    }
}

/// Whether the file starts with the sync mark of a raw CD sector.
fn is_raw(file: &mut File) -> io::Result<bool> {
    let mut head = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.take(12).read_to_end(&mut head)?;
    Ok(head == [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0])
}
