//! The directory records of the disc (ECMA-119 section 9.1).

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use super::{DiscError, SECTOR};

/// The most files a disc is read for, the deepest folder, and the largest folder table.
const MAX_FILES: usize = 200_000;
const MAX_DEPTH: usize = 32;
const MAX_FOLDER_BYTES: u64 = 32 * 1024 * 1024;

const FLAG_FOLDER: u8 = 0x02;
const FLAG_CONTINUES: u8 = 0x80;

/// A file of the disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its path in the disc, with `/` between the folders.
    pub path: String,
    pub size: u64,
    /// Where it starts in the image, in bytes.
    pub(crate) start: u64,
}

/// A run of bytes of the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Extent {
    start: u64,
    size: u64,
}

struct Record {
    name: String,
    extent: Extent,
    flags: u8,
}

fn number(bytes: &[u8]) -> u64 {
    bytes.iter().take(4).rev().fold(0, |value, byte| value << 8 | u64::from(*byte))
}

/// Text of a descriptor or a record: UCS-2 on a Joliet volume, plain otherwise.
pub(crate) fn text(bytes: &[u8], joliet: bool) -> String {
    if !joliet {
        return bytes.iter().map(|byte| char::from(*byte)).collect::<String>().trim_end_matches('\0').to_owned();
    }
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_owned()
}

/// The root folder of a volume descriptor.
pub(crate) fn root(descriptor: &[u8]) -> Result<Extent, DiscError> {
    let (record, _) = record(&descriptor[156..190], false).ok_or(DiscError::Damaged("no root folder"))?;
    Ok(record.extent)
}

/// The record at the start of `bytes` and its length. `None` at the end of a sector's records.
fn record(bytes: &[u8], joliet: bool) -> Option<(Record, usize)> {
    let length = usize::from(*bytes.first()?);
    let bytes = bytes.get(..length).filter(|_| length >= 34)?;
    let name = bytes.get(33..33 + usize::from(bytes[32]))?;
    let extent = Extent { start: number(&bytes[2..6]) * SECTOR, size: number(&bytes[10..14]) };
    let name = match name {
        [0] => ".".to_owned(),
        [1] => "..".to_owned(),
        _ => text(name, joliet),
    };
    Some((Record { name, extent, flags: bytes[25] }, length))
}

/// A record's name without the version (`;1`) and the dot of a name without an extension. `None` when it could lead out of the
/// folder it is in.
fn plain_name(name: &str) -> Option<&str> {
    let name = name.split(';').next().unwrap_or(name).trim_end_matches('.');
    let safe = !name.is_empty() && !name.contains(['/', '\\', ':', '\0']);
    safe.then_some(name)
}

/// Every file below the folder `root`.
pub(crate) fn read_tree(file: &mut File, length: u64, root: Extent, joliet: bool) -> Result<Vec<Entry>, DiscError> {
    let mut files: Vec<Entry> = Vec::new();
    let mut seen = BTreeSet::from([root.start]);
    let mut folders = vec![(String::new(), root, 0)];
    while let Some((folder, extent, depth)) = folders.pop() {
        let records = read_folder(file, length, extent, joliet)?;
        let mut before: Option<usize> = None;
        for record in records {
            let Some(name) = plain_name(&record.name) else { continue };
            let path = match folder.is_empty() {
                true => name.to_owned(),
                false => format!("{folder}/{name}"),
            };
            if record.flags & FLAG_FOLDER != 0 {
                if depth < MAX_DEPTH && seen.insert(record.extent.start) {
                    folders.push((path, record.extent, depth + 1));
                }
                continue;
            }
            let Extent { start, size } = record.extent;
            if start + size > length {
                return Err(DiscError::Damaged("a file runs past the end; the image is not complete"));
            }
            let continues = record.flags & FLAG_CONTINUES != 0;
            match before {
                Some(index) if files[index].path == path => {
                    if files[index].start + files[index].size != start {
                        return Err(DiscError::Damaged("a large file is in pieces"));
                    }
                    files[index].size += size;
                }
                _ => files.push(Entry { path, size, start }),
            }
            before = continues.then(|| files.len() - 1);
            if files.len() > MAX_FILES {
                return Err(DiscError::Damaged("too many files"));
            }
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn read_folder(file: &mut File, length: u64, extent: Extent, joliet: bool) -> Result<Vec<Record>, DiscError> {
    if extent.size > MAX_FOLDER_BYTES || extent.start + extent.size > length {
        return Err(DiscError::Damaged("a folder runs past the end; the image is not complete"));
    }
    let mut bytes = vec![0u8; extent.size as usize];
    file.seek(SeekFrom::Start(extent.start))?;
    file.read_exact(&mut bytes)?;
    let mut records = Vec::new();
    // A record never crosses a sector: what is left of one is zeros.
    for sector in bytes.chunks(SECTOR as usize) {
        let mut at = 0;
        while let Some((record, used)) = record(&sector[at..], joliet) {
            at += used;
            if record.name != "." && record.name != ".." {
                records.push(record);
            }
        }
    }
    Ok(records)
}
