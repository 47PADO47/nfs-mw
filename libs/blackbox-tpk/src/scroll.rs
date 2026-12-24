//! PC plain-pack texture UV scrolling; see `docs/specs/world-texture-scroll.md`.

use blackbox_chunk::ids;

use crate::layout::{self, InfoLayout};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureScroll {
    pub name_hash: u32,
    pub mode: u8,
    pub step: f32,
    pub speed: [f32; 2],
}

impl TextureScroll {
    pub fn offset(self, seconds: f32) -> [f32; 2] {
        if !seconds.is_finite() || (self.mode == 2 && self.step <= 0.0) {
            return [0.0; 2];
        }
        let t = if self.mode == 2 { (seconds / self.step).trunc() } else { seconds };
        self.speed.map(|speed| (t * speed).fract())
    }
}

/// The moving textures of every plain pack in `data`, whatever the version of the pack.
pub fn read_texture_scrolls(data: &[u8]) -> Vec<TextureScroll> {
    let packs = blackbox_chunk::find_all(data, ids::TEXTURE_PACK_INFO);
    let tables = packs.into_iter().filter_map(|pack| {
        let version = pack.child(ids::TEXTURE_PACK_INFO_HEADER)?.payload.first_chunk::<4>().copied()?;
        let layout = layout::for_version(u32::from_le_bytes(version))?;
        Some((&layout.info, pack.child(ids::TEXTURE_PACK_INFO_TEXTURES)?.payload))
    });
    tables.flat_map(|(info, table)| info.records(table).filter_map(|record| scroll(info, record))).collect()
}

fn scroll(info: &InfoLayout, record: &[u8]) -> Option<TextureScroll> {
    let mode = record[info.scroll_mode];
    if !(1..=2).contains(&mode) {
        return None;
    }
    let word = |at: usize| f32::from(i16::from_le_bytes([record[info.scroll + at], record[info.scroll + at + 1]]));
    Some(TextureScroll {
        name_hash: u32::from_le_bytes(record[info.name_hash..info.name_hash + 4].try_into().ok()?),
        mode,
        step: word(0) / 256.0,
        speed: [word(2) / 1024.0, word(4) / 1024.0],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_and_snap_preserve_signed_wrap_and_speed() {
        let mut scroll = TextureScroll { name_hash: 1, mode: 1, step: 1.0, speed: [0.25, -0.9375] };
        assert_eq!(scroll.offset(2.0), [0.5, -0.875]);
        scroll.mode = 2;
        assert_eq!(scroll.offset(2.5), [0.5, -0.875]);
        scroll.step = 0.0;
        assert_eq!(scroll.offset(2.5), [0.0; 2]);
    }

    fn chunk(id: u32, payload: &[u8]) -> Vec<u8> {
        [&id.to_le_bytes(), &(payload.len() as u32).to_le_bytes(), payload].concat()
    }

    fn pack(version: u32, records: &[u8]) -> Vec<u8> {
        let header = chunk(ids::TEXTURE_PACK_INFO_HEADER, &version.to_le_bytes());
        chunk(ids::TEXTURE_PACK_INFO, &[header, chunk(ids::TEXTURE_PACK_INFO_TEXTURES, records)].concat())
    }

    #[test]
    fn reads_plain_texture_scroll_fields() {
        let mut info = [0u8; 0x7c];
        info[0x24..0x28].copy_from_slice(&123u32.to_le_bytes());
        info[0x52] = 1;
        info[0x58..0x5a].copy_from_slice(&256i16.to_le_bytes());
        info[0x5c..0x5e].copy_from_slice(&960i16.to_le_bytes());
        let scroll = read_texture_scrolls(&pack(5, &info));
        assert_eq!(scroll.len(), 1);
        assert_eq!(scroll[0].name_hash, 123);
        assert_eq!(scroll[0].offset(1.0), [0.0, 0.9375]);
    }

    #[test]
    fn reads_the_fields_of_carbons_records_behind_names_of_any_length() {
        let record = |hash: u32, mode: u8, name: &[u8]| {
            let mut info = vec![0u8; 0x59];
            info[0x0C..0x10].copy_from_slice(&hash.to_le_bytes());
            info[0x36] = mode;
            info[0x3C..0x3E].copy_from_slice(&256i16.to_le_bytes());
            info[0x40..0x42].copy_from_slice(&(-3276i16).to_le_bytes());
            info[0x58] = name.len() as u8;
            info.extend_from_slice(name);
            info
        };
        let still = record(1, 0, b"STILL\0");
        let moving = record(2, 1, b"TRS_WATERFALL_01\0\0");
        let scroll = read_texture_scrolls(&pack(8, &[still, moving].concat()));
        assert_eq!(scroll, [TextureScroll { name_hash: 2, mode: 1, step: 1.0, speed: [0.0, -3276.0 / 1024.0] }]);
    }
}
