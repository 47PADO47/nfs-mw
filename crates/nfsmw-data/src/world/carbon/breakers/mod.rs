//! Carbon's pursuit breakers in this world (`docs/specs/carbon-breakers.md`). Carbon builds them as this game does: a
//! placed prop names a `smackable` collection, the collection an event engine, and the engine collapses the prop, spawns
//! its pieces and opens a zone that wrecks the cops. Its collections and engines are read from its own files and given
//! keys of their own, so that none takes the place of one of Rockport's with the same name; the placements of its
//! breakers take them. Everything else of Carbon's props keeps this game's attributes (`super::props`).

mod engines;
mod markers;
mod smackables;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result};
use blackbox_attrib::Database;
use blackbox_scenery::ObjectSpawner;
use game_install::GameDir;

use crate::world::moment::Marker;
use crate::world::sequences::Sequence;
use crate::world::{PropDynamics, WorldIndex};

const ATTRIBUTES: &str = "GLOBAL/ATTRIBUTES.BIN";
const EVENTS: &str = "GLOBAL/GLOBALB.LZC";
/// What a key of Carbon's is hashed with to give its key here.
const SEED: u32 = 0xC0DE_2006;

/// A key of Carbon's (a collection or an engine) as this world has it. Both games hash the same names, so Carbon's own
/// keys would meet Rockport's.
pub fn own(key: u32) -> u32 {
    blackbox_attrib::hash::lookup2(&key.to_le_bytes(), SEED)
}

/// What the breakers of Carbon's city add to the world, in this world's keys and places.
#[derive(Default)]
pub struct Breakers {
    /// Carbon's engines that its breakers run, by their new keys.
    pub engines: BTreeMap<u32, Sequence>,
    /// Carbon's collections of the breakers and of their pieces, by their new keys.
    pub dynamics: HashMap<u32, Arc<PropDynamics>>,
    /// The track markers of the map icons and the moments, by name hash.
    pub markers: BTreeMap<u32, Vec<Marker>>,
}

impl Breakers {
    /// Reads them from the install. `meta` is the track file the city is read from.
    pub fn load(dir: &GameDir, meta: &[u8]) -> Result<Self> {
        let db = Database::open(&dir.read(ATTRIBUTES).with_context(|| format!("reading {ATTRIBUTES}"))?)
            .with_context(|| format!("reading the collections in {ATTRIBUTES}"))?;
        let events = crate::read_unwrapped(dir, EVENTS)?;
        let all = engines::read(&events).with_context(|| format!("reading the event engines in {EVENTS}"))?;
        let mut breakers = Self { markers: markers::read(meta), ..Self::default() };
        for key in adopted(&db, &all) {
            let Some(dynamics) = smackables::dynamics(&db, key) else { continue };
            if let Some(sequence) = smackables::engine(&db, key).and_then(|engine| all.get(&engine)) {
                breakers.engines.insert(dynamics.event_sequencer, sequence.clone());
            }
            breakers.dynamics.insert(own(key), Arc::new(dynamics));
        }
        log::info!(
            "Carbon: {} collections and {} engines of breakers, {} icon markers",
            breakers.dynamics.len(),
            breakers.engines.len(),
            breakers.markers.get(&blackbox_hash::bstring_hash(crate::world::moment::ICON_MARKER)).map_or(0, Vec::len),
        );
        Ok(breakers)
    }

    /// The keys of the collections the placements take.
    pub fn adopted(&self) -> HashSet<u32> {
        self.dynamics.keys().copied().collect()
    }
}

/// Adds the breakers' engines, collections and markers to `index`. An engine whose key is taken stays out.
pub fn join(index: &mut WorldIndex, breakers: Breakers) {
    for (key, sequence) in breakers.engines {
        if let Err(e) = index.sequences.insert(key, sequence) {
            log::warn!("Carbon: a breaker's engine stays out: {e}");
        }
    }
    index.joined_props.extend(breakers.dynamics);
    for (name, markers) in breakers.markers {
        index.joined_markers.entry(name).or_default().extend(markers);
    }
}

/// Gives a placement of one of the breakers' collections that collection, under its new key.
pub fn adopt(adopted: &HashSet<u32>, spawner: &mut ObjectSpawner) -> bool {
    let key = own(spawner.attributes);
    if !adopted.contains(&key) {
        return false;
    }
    spawner.attributes = key;
    true
}

/// Carbon's keys of the collections whose engines break, and of every piece those spawn, to the last.
fn adopted(db: &Database, engines: &BTreeMap<u32, Sequence>) -> BTreeSet<u32> {
    let collections: Vec<u32> = db.collections_of(smackables::CLASS).map(|c| c.key()).collect();
    let carbon: HashMap<u32, u32> = collections.iter().map(|&key| (own(key), key)).collect();
    let engine = |key: u32| smackables::engine(db, key).and_then(|engine| engines.get(&engine));
    let mut todo: Vec<u32> = collections.into_iter().filter(|&key| engine(key).is_some_and(engines::breaks)).collect();
    let mut adopted = BTreeSet::new();
    while let Some(key) = todo.pop() {
        if !adopted.insert(key) {
            continue;
        }
        let Some(sequence) = engine(key) else { continue };
        todo.extend(engines::fragments(sequence).into_iter().filter_map(|piece| carbon.get(&piece).copied()));
    }
    adopted
}

#[cfg(test)]
mod install_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carbons_keys_move_away_from_their_own() {
        let key = blackbox_attrib::vlt_hash("gazebo");
        assert_ne!(own(key), key);
        assert_eq!(own(key), own(key));
        let adopted = HashSet::from([own(key)]);
        let mut spawner = ObjectSpawner {
            orientation: [0.0, 0.0, 0.0, 1.0],
            position: [0.0; 3],
            model: 0,
            collision: 0,
            attributes: key,
            override_index: 0,
            unique_id: 0,
            exclude_flags: 0,
        };
        assert!(adopt(&adopted, &mut spawner));
        assert_eq!(spawner.attributes, own(key));
        spawner.attributes = blackbox_attrib::vlt_hash("cone");
        assert!(!adopt(&adopted, &mut spawner));
    }
}
