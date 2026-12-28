//! Palmont's props against this game's attributes: set `NFSMW_GAME_DIR` and `NFSC_GAME_DIR`.

use std::collections::{BTreeMap, HashMap, HashSet};

use blackbox_attrib::{Database, vlt_hash};

use crate::world::carbon::{CarbonCity, open_install};
use crate::world::{DEFAULT_TRACK, PropDynamics, WorldIndex};

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn every_prop_of_palmont_reacts_when_hit() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let Some(carbon) = open_install(None).unwrap() else { return };
    let dir = game_install::GameDir::open(path).unwrap();
    let db = Database::open(&dir.read("GLOBAL/ATTRIBUTES.BIN").unwrap()).unwrap();
    let smackable: HashMap<u32, String> =
        db.collections_of("smackable").map(|c| (c.key(), c.name().unwrap_or("?").to_owned())).collect();
    for own in super::stand_ins() {
        let collection = db.collection_by_key(vlt_hash("smackable"), vlt_hash(own)).expect(own);
        assert!(PropDynamics::read(collection).is_some(), "{own} has no dynamics");
    }
    let mut index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let first = index.sections.len();
    let sections = index.join(CarbonCity::load(&carbon).unwrap()).unwrap();
    let bounds: HashSet<u32> = index.prop_bounds.iter().map(|b| b.name_hash).collect();
    let (mut total, mut shaped) = (0, 0);
    let mut unknown: BTreeMap<String, usize> = BTreeMap::new();
    for i in first..index.sections.len() {
        let data = sections.load(i).unwrap();
        let mut names = HashMap::new();
        for section in &data.scenery {
            for hook in &section.override_hooks {
                let instance = &section.instances[usize::from(hook.instance_index)];
                let name = section.info_of(instance).map_or("?", |info| info.name.as_str());
                names.insert(u32::from(hook.override_index), name.to_owned());
            }
        }
        for spawn in &data.spawners {
            total += 1;
            shaped += usize::from(bounds.contains(&spawn.collision));
            let carbons_own = index.joined_props.contains_key(&spawn.attributes);
            if !carbons_own && !smackable.contains_key(&spawn.attributes) {
                let name = names.get(&spawn.override_index).cloned().unwrap_or_default();
                *unknown.entry(format!("{:08x} {name}", spawn.attributes)).or_default() += 1;
            }
        }
    }
    println!("{total} placements, {shaped} with bounds; without a reaction: {unknown:#?}");
    assert!(total > 8000 && shaped * 100 > total * 99);
    assert!(unknown.is_empty());
}
