//! Sets for one city: authored models, no game data.

use blackbox_hash::bstring_hash;
use blackbox_modding::content::parse_replace_set;
use nfsmw_data::world::SectionData;

use super::super::active::LoadedSet;
use super::super::tests::{section, tree};
use super::super::{TEST_LOCK, set_active};
use super::*;

/// Sections 0 and 1 are Rockport's (a shared set and a tile), 2 and 3 Palmont's.
fn world() -> Vec<StreamingSection> {
    let section = |number: i16, radius: f32| StreamingSection {
        name: String::new(),
        number,
        file_type: 0,
        file_offset: 0,
        size: 0,
        compressed_size: 0,
        perm_size: 0,
        priority: 0,
        center: [0.0; 2],
        radius,
        checksum: 0,
    };
    vec![section(2400, 0.0), section(101, 90.0), section(JOINED + 2400, 0.0), section(JOINED + 101, 90.0)]
}

/// A set that replaces `XT_STOCK` by a tree with the texture `leaf`.
fn set(id: &str, city: &str, leaf: &str, priority: i32) -> LoadedSet {
    let text = format!(
        "format = 1\n[set]\nalways = true\npriority = {priority}\n{city}\n[files]\ngeometry = \"T/G.BIN\"\n\
         [[model]]\ntarget = \"XT_STOCK\"\nmodel = \"NEW\"\n"
    );
    LoadedSet {
        owner: "mod".into(),
        order: 0,
        set: Arc::new(parse_replace_set(id, &text).unwrap()),
        models: vec![tree("NEW", leaf, 10.0, 3.0, 0)],
        added: Vec::new(),
        replaced: Vec::new(),
    }
}

/// The names of the models of section `index` after `active` went over it, as (name hash, texture hash).
fn applied(active: &Active, index: usize) -> Vec<(u32, u32)> {
    let mut data = SectionData { index, ..section(vec![tree("XT_STOCK", "STOCKTEX", 20.0, 7.0, 0)]) };
    active.apply(&mut data);
    data.solids.iter().map(|solid| (solid.name_hash, solid.texture_hashes[0])).collect()
}

#[test]
fn a_set_for_one_city_leaves_the_other_alone() {
    let _lock = TEST_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_cities(&world());
    let [stock, own, plain] = ["XT_STOCK", "PALM", "PLAIN"].map(bstring_hash);
    let stock_texture = bstring_hash("STOCKTEX");
    let one = Active::build(vec![set("a", "city = \"palmont\"", "PALM", 0)]);
    assert_eq!(applied(&one, 1), [(stock, stock_texture)], "a tile of Rockport");
    assert_eq!(applied(&one, 3), [(stock, own)], "a tile of Palmont");
    let key = City::Palmont.key(stock);
    for shared in [0, 2] {
        assert_eq!(applied(&one, shared), [(stock, stock_texture), (key, own)], "beside the game's");
    }
    // A set that holds everywhere goes behind it there, also with a higher priority, and that is no conflict.
    let both = Active::build(vec![set("a", "city = \"palmont\"", "PALM", 0), set("b", "", "PLAIN", 9)]);
    assert!(both.conflicts().is_empty());
    assert_eq!(applied(&both, 1), [(stock, plain)]);
    assert_eq!(applied(&both, 3), [(stock, own)]);
    assert_eq!(applied(&both, 2), [(stock, plain), (key, own)]);

    set_active(Some(Arc::new(one)));
    assert_eq!([0, 1, 2, 3, 99].map(|index| mesh_key(index, stock)), [None, None, Some(key), Some(key), None]);
    assert_eq!(mesh_key(3, own), None, "a model no such set replaces");
    assert_eq!(mesh_keys(3, stock).collect::<Vec<_>>(), [key, stock]);
    assert_eq!(mesh_keys(1, stock).collect::<Vec<_>>(), [stock]);
    set_active(None);
    assert_eq!(mesh_key(3, stock), None);
    set_cities(&[]);
}
