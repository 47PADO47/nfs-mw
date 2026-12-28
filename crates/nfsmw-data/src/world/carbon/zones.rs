//! What the police and the cameras read of Carbon's track besides its roads: its track path zones
//! (`docs/specs/carbon-police.md`).
//!
//! Carbon's zone records have this game's layout, and the types both games share mean the same: tunnels, overpasses,
//! garages, hiding spots and dynamic enclosures. Those of the joined parts are moved with them and added to the zones of
//! the track. The rest stays out: the streaming predictions name Carbon's own section numbers, the traffic patterns name
//! patterns this game does not have, and the types above 14 are Carbon's own.

use blackbox_roads::{TrackZone, TrackZones};
use glam::Vec2;

use super::part::{self, Part};

/// The zone types that mean the same in both games and that something here reads: tunnel, overpass, small overpass,
/// garage, hidden (a hiding spot) and dynamic (`docs/formats/road-network.md`, zone types).
const SHARED_KINDS: [u32; 6] = [3, 4, 5, 7, 8, 10];

/// Carbon's zones that join, moved into this world, from the payload of its track file. None when it has no zones or
/// they do not read; that is logged, and the city then has none.
pub fn read(meta: &[u8]) -> Vec<TrackZone> {
    let zones = match TrackZones::read(meta) {
        Ok(Some(zones)) => zones.zones,
        Ok(None) => return Vec::new(),
        Err(e) => {
            log::warn!("Carbon: its track zones do not read, so it has no tunnels or hiding spots: {e}");
            return Vec::new();
        }
    };
    let joined: Vec<TrackZone> = zones.into_iter().filter_map(joined).collect();
    log::info!(
        "Carbon: {} track zones join ({} hiding spots)",
        joined.len(),
        joined.iter().filter(|z| z.kind == 8).count()
    );
    joined
}

/// `zone` moved with its part, if it is of a shared type and lies in a joined part. Zone space is map space (x, y).
fn joined(zone: TrackZone) -> Option<TrackZone> {
    let own = zone.position.to_array();
    if !SHARED_KINDS.contains(&zone.kind) || !part::joined(own) {
        return None;
    }
    let [dx, dy, dz] = Part::at(own).offset();
    let by = Vec2::new(dx, dy);
    Some(TrackZone {
        position: zone.position + by,
        elevation: zone.elevation + dz,
        bbox_min: zone.bbox_min + by,
        bbox_max: zone.bbox_max + by,
        polygon: zone.polygon.iter().map(|p| *p + by).collect(),
        ..zone
    })
}

/// Adds `zones` after the track's own, which keep their order and so their first-match answers.
pub fn join(track: &mut Option<TrackZones>, zones: Vec<TrackZone>) {
    if zones.is_empty() {
        return;
    }
    track.get_or_insert_with(TrackZones::default).zones.extend(zones);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(kind: u32, at: [f32; 2]) -> TrackZone {
        let at = Vec2::from_array(at);
        TrackZone {
            kind,
            position: at,
            direction: Vec2::X,
            elevation: 12.0,
            visit_info: 0,
            data: [0; 4],
            bbox_min: at - 5.0,
            bbox_max: at + 5.0,
            polygon: vec![at - 5.0, at + Vec2::new(5.0, -5.0), at + 5.0, at + Vec2::new(-5.0, 5.0)],
        }
    }

    #[test]
    fn a_hiding_spot_of_the_city_moves_with_the_city_and_still_holds_its_middle() {
        let moved = joined(zone(8, [4263.0, 2201.0])).expect("a city zone joins");
        let [dx, dy, dz] = Part::City.offset();
        let middle = Vec2::new(4263.0 + dx, 2201.0 + dy);
        assert_eq!(moved.position, middle);
        assert_eq!(moved.elevation, 12.0 + dz);
        assert!(moved.contains(middle));
        assert!(!moved.contains(Vec2::new(4263.0, 2201.0)), "nothing is left where Carbon had it");
    }

    #[test]
    fn only_shared_types_of_the_joined_parts_join() {
        for kind in [6, 9, 15, 16, 17] {
            assert!(joined(zone(kind, [4263.0, 2201.0])).is_none(), "type {kind}");
        }
        assert!(joined(zone(8, [-2000.0, 5600.0])).is_none(), "outside the joined parts");
    }

    #[test]
    #[ignore = "needs Carbon (set NFSC_GAME_DIR)"]
    fn carbons_hiding_spots_and_tunnels_join_in_palmont() {
        let Some(dir) = super::super::open_install(None).unwrap() else { return };
        let meta = crate::read_unwrapped(&dir, "TRACKS/L5RA.BUN").unwrap();
        let zones = read(&meta);
        let count = |kind: u32| zones.iter().filter(|z| z.kind == kind).count();
        println!("hidden {}, tunnels {}, all {}", count(8), count(3), zones.len());
        assert!(count(8) >= 20 && count(3) >= 20, "Carbon's city has hiding spots and tunnels");
        // Everything lies west of Rockport or in the canyon beside it, where the joined parts are.
        assert!(zones.iter().all(|z| z.position.x < -600.0), "every zone moved");
    }

    #[test]
    fn joined_zones_come_after_the_tracks_own() {
        let mut track = Some(TrackZones { zones: vec![zone(3, [0.0, 0.0])] });
        join(&mut track, vec![zone(8, [1.0, 1.0])]);
        let kinds: Vec<u32> = track.unwrap().zones.iter().map(|z| z.kind).collect();
        assert_eq!(kinds, [3, 8]);
        let mut none = None;
        join(&mut none, Vec::new());
        assert!(none.is_none(), "no zones, no table");
    }
}
