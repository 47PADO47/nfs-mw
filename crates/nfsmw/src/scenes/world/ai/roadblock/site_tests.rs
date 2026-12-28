use super::*;
use blackbox_roads::{RoadNetwork, RoadNode, RoadProfile, RoadSegment, Zone, zone};

fn road() -> TrafficWorld {
    let nodes = [-500.0, -30.0, 30.0, 500.0]
        .into_iter()
        .enumerate()
        .map(|(i, z)| RoadNode {
            position: Vec3::Z * z,
            profile: 0,
            segments: match i {
                0 => vec![0],
                3 => vec![2],
                _ => vec![i as u16 - 1, i as u16],
            },
        })
        .collect();
    let segments = (0..3)
        .map(|i| RoadSegment {
            packed_xz: None,
            nodes: [i, i + 1],
            length: [470.0, 60.0, 470.0][i as usize],
            road: None,
            flags: match i {
                1 => flags::DECISION | flags::INTERSECTION,
                _ => 0,
            },
            start_handle: Vec3::ZERO,
            end_handle: Vec3::ZERO,
        })
        .collect();
    // RoadProfile applies the sign on the left of the middle.
    let zones = vec![Zone { kind: zone::TRAFFIC, width: 4.0, offset: 2.0 }; 2];
    TrafficWorld::new(RoadNetwork { nodes, segments, profiles: vec![RoadProfile { middle: 1, zones }], roads: vec![] })
}

#[test]
fn roadblock_walk_crosses_a_junction_before_checking_its_destination() {
    let site = road().roadblock_site(Vec3::Z * -150.0, Vec3::Z).expect("valid road beyond the junction");
    assert!((site.centre.z - 100.0).abs() < 1.0, "{:?}", site.centre);
    assert!(site.forward.dot(Vec3::Z) > 0.99);
}

#[test]
fn roadblock_walk_starts_at_the_target_inside_a_junction() {
    let site = road().roadblock_site(Vec3::ZERO, Vec3::Z).expect("target's decision segment is a valid origin");
    assert!((site.centre.z - 250.0).abs() < 1.0, "{:?}", site.centre);
}

#[test]
fn roadblock_walk_still_rejects_a_destination_inside_a_junction() {
    let result = road().roadblock_site(Vec3::Z * -260.0, Vec3::Z);
    assert!(result.is_err_and(|reason| reason.contains("junction")));
}

#[test]
fn narrow_road_refuses_spikes_but_still_fits_a_plain_roadblock() {
    use blackbox_pursuit::roadblock::{NORMAL, SPIKES, cars_asked, pick};
    // Two four-metre lanes leave only three metres after clearance, so the five-metre minimum applies.
    let site = road().roadblock_site(Vec3::Z * -150.0, Vec3::Z).unwrap();
    assert!((site.cr_width - 6.0).abs() < 0.01, "{site:?}");
    assert!((site.road.left.distance(site.road.right) - 8.0).abs() < 0.01);
    let cars = cars_asked(site.cr_width);
    assert!(pick(&SPIKES, site.cr_width, cars).is_none());
    assert_eq!(pick(&NORMAL, site.cr_width, cars).unwrap().min_width, 5.5);
}

#[test]
#[ignore = "requires installed road profiles"]
fn installed_roadblock_width_uses_the_driving_bounds_at_the_destination() {
    use blackbox_pursuit::roadblock::{SPIKES, cars_asked, pick};
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let track = nfsmw_data::world::WorldIndex::open(&dir, nfsmw_data::world::DEFAULT_TRACK).unwrap();
    let mut world = TrafficWorld::new(track.road_network.clone().unwrap());
    // The bend, a second approach on the same road, and the wide stretch beyond it.
    for (at, direction, width, cars) in [
        ([-2149.085, 227.019, -16.237], [-0.2795, 0.0, -0.95992], 10.520, 1),
        ([-2167.535, 227.508, -94.728], [-0.16807, 0.0, -0.98578], 9.948, 1),
        ([-2214.866, 229.587, -200.517], [-0.75581, 0.0, -0.65304], 31.793, 4),
    ] {
        let site = world.roadblock_site(Vec3::from_array(at), Vec3::from_array(direction).normalize()).unwrap();
        println!("target {at:?}, layout width {:.3} m", site.cr_width);
        assert!((site.cr_width - width).abs() < 0.005, "{site:?}");
        let layout = pick(&SPIKES, site.cr_width, cars_asked(site.cr_width)).unwrap();
        assert_eq!(layout.cars, cars, "{site:?}");
    }
}

#[test]
#[ignore = "requires installed road profiles"]
fn installed_roadblock_walk_reaches_the_recorded_highway_sites() {
    use blackbox_pursuit::roadblock::{NORMAL, SPIKES, centre};
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let track = nfsmw_data::world::WorldIndex::open(&dir, nfsmw_data::world::DEFAULT_TRACK).unwrap();
    let mut world = TrafficWorld::new(track.road_network.clone().unwrap());
    // Several short bends, a restricted origin, and two overlapping curves at a junction.
    for (at, direction, layout, expected) in [
        ([-1695.589, 167.028, 1533.463], [0.01111, 0.0, 0.99169], &SPIKES[8], [-1820.171, 168.859, 1696.417]),
        ([-1695.584, 167.238, 1534.108], [0.01111, 0.0, 0.99169], &SPIKES[8], [-1820.625, 168.807, 1696.419]),
        ([-4562.323, 253.754, 2417.041], [0.41826, 0.0, 0.90792], &SPIKES[8], [-4422.813, 265.390, 2608.016]),
        ([-2118.073, 146.600, 1838.609], [0.95189, 0.0, -0.29667], &SPIKES[8], [-1920.946, 159.680, 1711.516]),
        ([-2325.59, 240.551, -310.142], [-0.62979, 0.0, -0.77558], &NORMAL[14], [-2481.54, 244.21, -503.23]),
    ] {
        let site = world.roadblock_site(Vec3::from_array(at), Vec3::from_array(direction).normalize()).unwrap();
        let actual = centre(layout, &site.corridor);
        assert!(actual.distance(Vec3::from_array(expected)) < 0.01, "{at:?} -> {actual:?}");
    }
}
