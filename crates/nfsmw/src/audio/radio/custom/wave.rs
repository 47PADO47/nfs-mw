//! The WAV demuxer exposes external tags only. Read a bounded RIFF INFO list, skipping PCM by size.
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use super::decode::Tags;

pub(super) fn supplement(path: &Path, tags: &mut Tags) -> io::Result<()> {
    let mut file = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut head = [0; 12];
    file.read_exact(&mut head)?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return Ok(());
    }
    for _ in 0..128 {
        let mut header = [0; 8];
        if file.read_exact(&mut header).is_err() {
            break;
        }
        let len = u32::from_le_bytes(header[4..].try_into().expect("chunk size"));
        if &header[..4] == b"LIST" && len <= 128 * 1024 {
            let mut list = vec![0; len as usize];
            file.read_exact(&mut list)?;
            if let Some(fields) = list.strip_prefix(b"INFO") {
                fields_into(fields, tags);
                break;
            }
            file.seek_relative(i64::from(len & 1))?;
            continue;
        }
        file.seek(SeekFrom::Current(i64::from(len) + i64::from(len & 1)))?;
    }
    Ok(())
}

fn fields_into(mut data: &[u8], tags: &mut Tags) {
    while let Some(header) = data.get(..8) {
        let size = u32::from_le_bytes(header[4..].try_into().expect("field size")) as usize;
        let Some(field) = data[8..].get(..size) else { break };
        let slot = match &header[..4] {
            b"INAM" => Some(&mut tags.title),
            b"IART" => Some(&mut tags.artist),
            b"IPRD" => Some(&mut tags.album),
            _ => None,
        };
        if let Some(slot) = slot
            && slot.is_none()
        {
            let value = String::from_utf8_lossy(field);
            let value = value.trim_end_matches(char::from(0)).trim();
            if !value.is_empty() {
                *slot = Some(value.to_owned());
            }
        }
        data = data.get(8 + size + size % 2..).unwrap_or_default();
    }
}

#[test]
fn padded_fields_and_a_truncated_field_preserve_the_valid_tags() {
    let mut tags = Tags::default();
    fields_into(b"INAM\x03\0\0\0AB\0\0IART\x04\0\0\0One\0IPRD\x09\0\0\0x", &mut tags);
    assert_eq!(tags.title.as_deref(), Some("AB"));
    assert_eq!(tags.artist.as_deref(), Some("One"));
    assert!(tags.album.is_none());
}
