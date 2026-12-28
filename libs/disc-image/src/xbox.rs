//! Read the XDVDFS game partition of an Xbox 360 image. See docs/formats/xbox-art.md.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use super::{DiscError, Entry, Image, SECTOR};

const BAD: DiscError = DiscError::Damaged("invalid Xbox directory or file extent");

impl Image {
    /// Open an Xbox 360 game partition, alone or in a full XGD2 disc image.
    pub fn open_xbox(path: impl Into<PathBuf>) -> Result<Self, DiscError> {
        let path = path.into();
        let mut file = File::open(&path)?;
        let length = file.metadata()?.len();
        for base in [0, 0xfd9_0000] {
            let at = base + 32 * SECTOR;
            if at + 28 > length {
                continue;
            }
            file.seek(SeekFrom::Start(at))?;
            let mut descriptor = [0; 28];
            file.read_exact(&mut descriptor)?;
            if &descriptor[..20] != b"MICROSOFT*XBOX*MEDIA" {
                continue;
            }
            let root = extent(base, length, &descriptor[20..])?;
            let mut files = Vec::new();
            let mut pending = vec![(String::new(), root)];
            let mut seen = HashSet::new();
            let mut budget = 32 << 20;
            while let Some((folder, (start, size))) = pending.pop() {
                if !seen.insert(start) || size > budget || folder.len() > 1024 {
                    return Err(BAD);
                }
                budget -= size;
                let mut bytes = vec![0; size as usize];
                file.seek(SeekFrom::Start(start))?;
                file.read_exact(&mut bytes)?;
                for (entry, directory) in entries(&bytes, base, length, &folder)? {
                    if directory && entry.size > 0 {
                        pending.push((format!("{}/", entry.path), (entry.start, entry.size)));
                        continue;
                    }
                    if !directory {
                        files.push(entry);
                    }
                }
                if files.len() + pending.len() > 200_000 {
                    return Err(BAD);
                }
            }
            return Ok(Self { path, volume: "XDVDFS".into(), files });
        }
        Err(DiscError::Damaged("no Xbox 360 game partition"))
    }
}

fn extent(base: u64, length: u64, fields: &[u8]) -> Result<(u64, u64), DiscError> {
    let sector = u32::from_le_bytes(fields[..4].try_into().map_err(|_| BAD)?);
    let size = u32::from_le_bytes(fields[4..8].try_into().map_err(|_| BAD)?) as u64;
    let start = base + u64::from(sector) * SECTOR;
    if start + size > length {
        return Err(BAD);
    }
    Ok((start, size))
}

fn entries(bytes: &[u8], base: u64, length: u64, folder: &str) -> Result<Vec<(Entry, bool)>, DiscError> {
    let mut pending = vec![0];
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    while let Some(at) = pending.pop() {
        if !seen.insert(at) || seen.len() > 200_000 {
            return Err(BAD);
        }
        let row = bytes.get(at..).filter(|r| r.len() >= 14).ok_or(BAD)?;
        let (start, size) = extent(base, length, &row[4..12])?;
        let name = row.get(14..14 + usize::from(row[13])).ok_or(BAD)?;
        let name = std::str::from_utf8(name).map_err(|_| BAD)?;
        if matches!(name, "" | "." | "..") || name.contains(['/', '\\', ':', '\0']) {
            return Err(BAD);
        }
        let path = format!("{folder}{name}");
        out.push((Entry { path, start, size }, row[12] & 16 != 0));
        for pair in row[..4].as_chunks::<2>().0 {
            let child = usize::from(u16::from_le_bytes(*pair)) * 4;
            if child != 0 {
                pending.push(child);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xbox_directory_rejects_bad_extents_names_and_cycles() {
        let mut data = [0; 32];
        data[4] = 1;
        data[8] = 3;
        data[13] = 2;
        data[14..16].copy_from_slice(b"ok");
        let list = entries(&data, 10, 2061, "dir/").unwrap();
        assert_eq!(list[0].0, Entry { path: "dir/ok".into(), start: 2058, size: 3 });
        assert!(entries(&data, 10, 2060, "").is_err());
        assert!(entries(&data[..15], 10, 2061, "").is_err());
        data[14] = b'/';
        assert!(entries(&data, 10, 2061, "").is_err());
        data[14] = b'o';
        data[0] = 4;
        data.copy_within(..16, 16);
        assert!(entries(&data, 10, 2061, "").is_err());
    }
}
