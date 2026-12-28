//! Carbon's event engines (`GLOBAL/GLOBALB.LZC`), under keys of their own. Spec: `docs/specs/carbon-breakers.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use anyhow::{Context, Result};
use blackbox_chunk::{find_all, ids};
use blackbox_sequence::Package;

use super::own;
use crate::world::sequences::{Sequence, WorldEvent};

/// `ESpawnFragment`: the smackable collection of the piece it spawns is the word at this offset.
const FRAGMENT: u32 = 0x2554_C48A;
const FRAGMENT_ATTRIBUTES: usize = 12;
/// `ESpawnExplosion`: Carbon keeps its five flags in one byte each from this offset, where this game has a word each.
const EXPLOSION: u32 = 0x31BB_BAE2;
const EXPLOSION_FLAGS: usize = 20;
const EXPLOSION_FLAG_COUNT: usize = 5;

/// Every engine of Carbon's event packages by its own name hash, each fragment's collection already under its new key.
pub fn read(globalb: &[u8]) -> Result<BTreeMap<u32, Sequence>> {
    let mut engines = BTreeMap::new();
    for chunk in find_all(globalb, ids::EVENT_SEQUENCES) {
        let bytes = chunk.aligned_payload(16).get(16..).context("event package has no runtime header")?;
        let mut package =
            Package::parse_with(bytes, &blackbox_sequence::LAYOUT_2006).context("reading Carbon's event sequence")?;
        rekey_fragments(&mut package);
        widen_explosions(&mut package);
        let package = Arc::new(package);
        for (engine, definition) in package.engines.iter().enumerate() {
            engines.insert(definition.name_hash, Sequence { package: package.clone(), engine });
        }
    }
    Ok(engines)
}

/// A spawned piece names its collection in Carbon's keys; the pieces live under the keys [`own`] gives.
fn rekey_fragments(package: &mut Package) {
    let events = package.event_lists.values_mut().flatten();
    for event in events.filter(|e| e.id == FRAGMENT) {
        let Some(word) = event.data.get_mut(FRAGMENT_ATTRIBUTES..FRAGMENT_ATTRIBUTES + 4) else { continue };
        let key = u32::from_le_bytes(word.try_into().expect("four bytes"));
        if key != 0 {
            word.copy_from_slice(&own(key).to_le_bytes());
        }
    }
}

/// Carbon's explosions in this game's layout: the flags (affect this, damage, include players, exclude vehicles, exclude
/// smackables) one word each instead of one byte each.
fn widen_explosions(package: &mut Package) {
    let events = package.event_lists.values_mut().flatten();
    for event in events.filter(|e| e.id == EXPLOSION) {
        let Some(flags) = event.data.get(EXPLOSION_FLAGS..EXPLOSION_FLAGS + EXPLOSION_FLAG_COUNT) else { continue };
        let words: Vec<u8> = flags.iter().flat_map(|&flag| u32::from(flag != 0).to_le_bytes()).collect();
        event.data.truncate(EXPLOSION_FLAGS);
        event.data.extend(words);
    }
}

/// The collections an engine spawns pieces of, in their new keys.
pub fn fragments(sequence: &Sequence) -> BTreeSet<u32> {
    let decoded = sequence.events().filter_map(|event| WorldEvent::decode(event).ok());
    decoded
        .filter_map(|event| match event {
            WorldEvent::Fragment(fragment) if fragment.attributes != 0 => Some(fragment.attributes),
            _ => None,
        })
        .collect()
}

/// Whether the engine has a part in a pursuit breaker: it opens a cop zone, or passes a collapse on to others.
pub fn breaks(sequence: &Sequence) -> bool {
    let profile = sequence.breaker_profile();
    profile.is_breaker() || profile.is_trigger()
}

#[cfg(test)]
mod tests {
    use blackbox_sequence::Event;

    use super::*;

    #[test]
    fn a_fragment_names_its_collection_in_the_new_keys() {
        let mut data = vec![0u8; 48];
        data[..4].copy_from_slice(&FRAGMENT.to_le_bytes());
        data[12..16].copy_from_slice(&0x1234_5678u32.to_le_bytes());
        let mut package = Package::default();
        package.event_lists.insert(1, vec![Event { id: FRAGMENT, data: data.clone() }, Event { id: 7, data }]);
        rekey_fragments(&mut package);
        let list = &package.event_lists[&1];
        assert_eq!(list[0].data[12..16], own(0x1234_5678).to_le_bytes());
        assert_eq!(list[1].data[12..16], 0x1234_5678u32.to_le_bytes(), "other events stay");
    }

    #[test]
    fn an_explosion_has_its_flags_one_word_each() {
        let mut data = vec![0u8; 32];
        data[..4].copy_from_slice(&EXPLOSION.to_le_bytes());
        data[8..12].copy_from_slice(&1.5f32.to_le_bytes());
        data[12..16].copy_from_slice(&3.0f32.to_le_bytes());
        data[16..20].copy_from_slice(&2.0f32.to_le_bytes());
        data[20..25].copy_from_slice(&[1, 0, 0, 1, 0]);
        let mut package = Package::default();
        package.event_lists.insert(1, vec![Event { id: EXPLOSION, data }]);
        widen_explosions(&mut package);
        let Ok(WorldEvent::Explosion(explosion)) = WorldEvent::decode(&package.event_lists[&1][0]) else {
            panic!("not read as an explosion");
        };
        assert_eq!((explosion.speed, explosion.radius, explosion.start_radius), (1.5, 3.0, 2.0));
        assert!(explosion.affect_this && explosion.exclude_vehicles);
        assert!(!explosion.damage && !explosion.include_players && !explosion.exclude_smackables);
    }
}
