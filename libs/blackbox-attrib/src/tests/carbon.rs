//! Against a real NFS: Carbon install (set `NFSC_GAME_DIR`): the modern layout. Numbers are in
//! `docs/formats/attributes.md` ("Modern layout").

use crate::hash::vlt_hash;
use crate::{Database, Value};

#[test]
fn a_table_of_sixteen_byte_exports_is_modern() {
    let mut table = 3u32.to_le_bytes().to_vec();
    for id in 1..=3u32 {
        for word in [id, vlt_hash("Attrib::CollectionLoadData"), 0x20, 0x100 * id] {
            table.extend_from_slice(&word.to_le_bytes());
        }
    }
    assert_eq!(crate::layout::detect(&table).map(|l| l.name), Some("modern"));
    let mut legacy = 2u32.to_le_bytes().to_vec();
    legacy.resize(4 + 2 * 20, 0);
    assert_eq!(crate::layout::detect(&legacy).map(|l| l.name), Some("legacy"));
}

#[test]
#[ignore = "needs NFS: Carbon (set NFSC_GAME_DIR)"]
fn carbon_attributes_read_with_the_modern_layout() {
    let Some(dir) = std::env::var_os("NFSC_GAME_DIR") else { return };
    let data = std::fs::read(std::path::Path::new(&dir).join("GLOBAL/ATTRIBUTES.BIN")).unwrap();
    let db = Database::open(&data).unwrap();
    assert_eq!(db.vaults().len(), 1);
    let station = db.collection("smackable", "gettystation").expect("gettystation");
    let sequencer = station.get_string_key("EventSequencer").expect("EventSequencer");
    assert_eq!((sequencer.hash64, sequencer.hash32), (None, vlt_hash("gettystation_seq")));
    assert_eq!(sequencer.string.as_deref(), Some("gettystation_seq"));
    assert_eq!(station.get_f32("DETACH_FORCE"), Some(-1.0));
    assert_eq!(station.get_f32("MASS"), Some(7500.0));
    assert!(matches!(station.get("start_sequencer"), Some(Value::Bool(true))));
    // Inherited from `default`.
    assert_eq!(station.get_f32("ExplosionEffect"), Some(1.0));
    assert_eq!((db.classes().len(), db.collections_of("smackable").count()), (80, 254));
}
