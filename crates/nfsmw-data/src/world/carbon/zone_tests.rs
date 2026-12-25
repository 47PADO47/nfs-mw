//! The zones Palmont's roads run through. Needs the installs: set `NFSMW_GAME_DIR` and `NFSC_GAME_DIR`.

use blackbox_streaming::Numbering;
use glam::Vec3;

use super::{BORDER, CarbonCity, open_install};
use crate::world::{DEFAULT_TRACK, WorldIndex};

/// Between the places looked at along a road, metres.
const STEP: f32 = 5.0;

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn every_road_of_palmont_is_in_a_zone_the_game_follows() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let Some(carbon) = open_install(None).unwrap() else { return };
    let dir = game_install::GameDir::open(path).unwrap();
    let mut index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    index.join(CarbonCity::load(&carbon).unwrap()).unwrap();
    let net = index.road_network.as_ref().unwrap();
    let visible = &index.visible;
    let (mut places, mut nowhere, mut ignored) = (0, Vec::new(), Vec::new());
    for segment in &net.segments {
        let [a, d] = segment.nodes.map(|n| net.node(n).position);
        let (b, c) = match segment.is_curved() {
            true => (a + segment.start_handle, d + segment.end_handle),
            false => (a.lerp(d, 1.0 / 3.0), a.lerp(d, 2.0 / 3.0)),
        };
        let count = (segment.length / STEP).ceil().max(1.0) as usize;
        for i in 0..=count {
            let t = i as f32 / count as f32;
            let u = 1.0 - t;
            let p: Vec3 = a * u * u * u + b * 3.0 * u * u * t + c * 3.0 * u * t * t + d * t * t * t;
            let at = [p.z, -p.x];
            if at[0] > BORDER {
                continue;
            }
            places += 1;
            match visible.drivable_at(at).map(|zone| zone.section) {
                None => nowhere.push(at),
                Some(zone) if !visible.in_region(zone) => ignored.push((Numbering::name(zone), at)),
                Some(_) => {}
            }
        }
    }
    println!("{places} places on Palmont's roads");
    assert!(places > 40_000, "Palmont's roads are there");
    assert!(nowhere.is_empty(), "{} places in no zone, the first at {:?}", nowhere.len(), nowhere[0]);
    assert!(ignored.is_empty(), "{} places in a zone the game ignores: {:?}", ignored.len(), ignored[0]);
}
