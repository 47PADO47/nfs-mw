//! TPK version 8: NFS: Carbon (PC). The fields of version 5 in the same order, without the name in front; the name follows
//! the record, with its length in a byte, so records differ in size (`docs/formats/textures.md`).

use super::{InfoLayout, PackLayout};

pub const V8: PackLayout = PackLayout {
    version: 8,
    used_by: "NFS: Carbon (PC)",
    info: InfoLayout {
        len: 0x59,
        tail_len: Some(0x58),
        name: 0x59..0x158,
        name_hash: 0x0C,
        image_placement: 0x14,
        palette_placement: 0x18,
        image_size: 0x1C,
        palette_size: 0x20,
        width: 0x28,
        height: 0x2A,
        compression_type: 0x2E,
        mip_levels: 0x32,
        alpha_sorting: 0x38,
        alpha_usage: 0x39,
        alpha_blend: 0x3A,
        flags: 0x3B,
        tilable_uv: 0x33,
        scroll_mode: 0x36,
        scroll: 0x3C,
    },
    plat_len: 0x18,
    plat_format: 0x0C,
    entry_len: 24,
    data_align: 0x80,
};

#[cfg(test)]
mod tests {
    use super::V8;
    use crate::info::InfoRecord;

    #[test]
    fn records_of_different_length_follow_each_other() {
        let record = |name: &str, hash: u32| {
            let mut r = vec![0u8; 0x59];
            r[0x0C..0x10].copy_from_slice(&hash.to_le_bytes());
            r[0x58] = name.len() as u8 + 3;
            r.extend_from_slice(name.as_bytes());
            r.extend_from_slice(&[0; 3]);
            r
        };
        let table = [record("ROAD_D", 7), record("LONGER_ROAD_N", 9), vec![0; 20]].concat();
        let read: Vec<_> = V8
            .info
            .records(&table)
            .map(|raw| InfoRecord { raw, layout: &V8 })
            .map(|r| (r.name(), r.name_hash()))
            .collect();
        assert_eq!(read, [("ROAD_D".to_owned(), 7), ("LONGER_ROAD_N".to_owned(), 9)]);
    }
}
