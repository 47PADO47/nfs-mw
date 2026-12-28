//! The position markers of Carbon's track that the breakers read: the map icon at each breaker (`IconMarker`) and the
//! places of the cinematic moments, moved with the part of the map they stand in. Spec: `docs/specs/carbon-breakers.md`.

use std::collections::BTreeMap;

use glam::Vec3;

use crate::world::carbon::{part, place};
use crate::world::moment::{Marker, track_markers};

/// The markers of the joined parts of `meta` (Carbon's `TRACKS/L5RA.BUN`) in this world's places, by name hash.
pub fn read(meta: &[u8]) -> BTreeMap<u32, Vec<Marker>> {
    let mut all = track_markers(meta);
    for markers in all.values_mut() {
        markers.retain(|m| part::joined([m.position.x, m.position.y]));
        markers.iter_mut().for_each(|m| m.position = Vec3::from_array(place::moved(m.position.to_array())));
    }
    all.retain(|_, markers| !markers.is_empty());
    all
}
