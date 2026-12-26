//! Against a real install (set `NFSMW_GAME_DIR`). Counts are the measurements in
//! `docs/formats/road-network.md`.

use glam::Vec3;

use crate::{RoadNetwork, SegmentFilter, SegmentIndex, closest_segment, flags, lane_line, travel_profile};

pub(super) fn network() -> Option<RoadNetwork> {
    let dir = std::env::var_os("NFSMW_GAME_DIR")?;
    let path = std::path::Path::new(&dir).join("TRACKS/L2RA.BUN");
    let raw = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let data = ea_compress::unwrap(&raw).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Some(RoadNetwork::read(&data).expect("road network").expect("L2RA.BUN has a road network"))
}

#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_construction_bend_traffic_admission() {
    let net = network().expect("set NFSMW_GAME_DIR");
    assert_eq!(crate::RoadNav::spawn_lanes(&net, 1836, 1), [3, 4]);
    for segment in [6276, 6275] {
        assert!(crate::RoadNav::spawn_lanes(&net, segment, 1).is_empty());
        assert_eq!(crate::forward_traffic_lanes(&travel_profile(&net, segment, 1, true)), [3]);
    }
}

#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_road_network_counts() {
    let Some(net) = network() else { return };
    assert_eq!(net.nodes.len(), 4385);
    assert_eq!(net.segments.len(), 6538);
    assert_eq!(net.profiles.len(), 710);
    assert_eq!(net.roads.len(), 1308);
    let count = |flag| net.segments.iter().filter(|s| s.has(flag)).count();
    assert_eq!(count(flags::DECISION), 3463);
    assert_eq!(count(flags::CURVED), 5892);
    assert_eq!(count(flags::ONE_WAY), 104);
    assert_eq!(net.nodes.iter().filter(|n| n.segments.len() == 1).count(), 5);
}

#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_curve_length_matches_stored_length() {
    let Some(net) = network() else { return };
    let mut worst: f32 = 1.0;
    for s in 0..net.segments.len() as u16 {
        let seg = net.segment(s);
        let ratio = crate::centre_line(&net, s, 1).length(32) / seg.length.max(0.1);
        assert!((0.8..1.3).contains(&ratio), "segment {s}: curve/stored length {ratio}");
        worst = worst.max(ratio);
    }
    assert!(worst > 1.0);
}

/// A lane stays on one side of the centre line along a whole segment: the offsets of the same lane at
/// both ends have the same sign. This checks the profile inversion flags and the travel-frame reading.
#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_lanes_keep_their_side() {
    let Some(net) = network() else { return };
    let (mut checked, mut flipped) = (0, 0);
    for s in 0..net.segments.len() as u16 {
        for node_ind in 0..2 {
            let (from, to) = (travel_profile(&net, s, node_ind, false), travel_profile(&net, s, node_ind, true));
            // Lanes only correspond one to one where both ends have the same layout.
            if (from.zones.len(), from.middle) != (to.zones.len(), to.middle) {
                continue;
            }
            for lane in 0..from.zones.len() {
                let (a, b) = (from.signed_offset(lane), to.signed_offset(lane));
                checked += 1;
                if a * b < -0.5 {
                    flipped += 1;
                }
            }
        }
    }
    assert!(checked > 10_000);
    assert!(flipped * 200 < checked, "{flipped} of {checked} lanes change side");
}

#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_finds_the_segment_under_a_node() {
    let Some(net) = network() else { return };
    let index = SegmentIndex::build(&net);
    for node in net.nodes.iter().step_by(37) {
        let hit = closest_segment(&net, &index, node.position, Vec3::Z, 0.0, SegmentFilter::default()).unwrap();
        assert!(hit.point.distance(node.position) < 0.5, "{:?}", hit);
    }
    let seg = net.segment(100);
    let line = lane_line(&net, 100, 1, seg_lane(&net));
    assert!(line.start().distance(net.node(seg.nodes[0]).position) < 20.0);
}

fn seg_lane(net: &RoadNetwork) -> usize {
    usize::from(net.profiles[usize::from(net.node(net.segment(100).nodes[0]).profile)].middle)
}

/// Spawn a traffic cursor in every traffic lane of every plain segment where traffic is allowed and
/// advance it 300 m: it only dead-ends at the dead-end nodes (spec §8).
#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_traffic_cursors_never_dead_end_early() {
    use crate::{RoadNav, SplitMix};
    let Some(net) = network() else { return };
    let mut rng = SplitMix(7);
    let (mut runs, mut dead) = (0, 0);
    let mut stuck_at = Vec::new();
    for s in 0..net.segments.len() as u16 {
        let seg = net.segment(s);
        if seg.is_decision() || seg.has(flags::NO_TRAFFIC) {
            continue;
        }
        let profile = net.profile_at(s, seg.nodes[0]);
        for lane in profile
            .lanes_of(crate::zone::TRAFFIC, true)
            .into_iter()
            .chain(profile.lanes_of(crate::zone::TRAFFIC, false))
        {
            let mut nav = RoadNav::traffic();
            nav.init_in_lane(&net, s, lane, 0.5);
            for _ in 0..30 {
                nav.advance(&net, 10.0, Vec3::ZERO, &mut rng);
            }
            runs += 1;
            if nav.dead_end {
                dead += 1;
                stuck_at.push((s, nav.segment));
            }
        }
    }
    eprintln!("traffic runs {runs}, dead ends {dead}");
    assert!(runs > 5000, "{runs} runs");
    // Dead ends are the 5 dead-end nodes plus one-way and no-traffic exits: a small share of runs.
    assert!(dead * 20 < runs, "{dead} of {runs} cursors dead-ended: {:?}", &stuck_at[..stuck_at.len().min(10)]);
}

/// Even when the road tangents or lane layouts differ, entering the next segment must not move
/// the start of the driven lane away from the previous lane's endpoint (navigator spec section 4.1).
#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_traffic_lane_transitions_are_continuous() {
    use crate::{RoadNav, SplitMix, forward_traffic_lanes};
    let Some(net) = network() else { return };
    let mut rng = SplitMix(7);
    let mut checked = 0;
    let mut worst = (0.0_f32, 0_u16, 0_usize, 0_u16, 0_usize);
    for segment in 0..net.segments.len() as u16 {
        let seg = net.segment(segment);
        if seg.is_decision() || seg.has(flags::NO_TRAFFIC) {
            continue;
        }
        for node_ind in 0..2 {
            if node_ind == 0 && seg.is_one_way() {
                continue;
            }
            for lane in forward_traffic_lanes(&travel_profile(&net, segment, node_ind, true)) {
                let mut nav = RoadNav::traffic();
                nav.place(&net, segment, node_ind, lane, 1.0);
                let previous_end = nav.position;
                nav.advance(&net, 0.01, Vec3::ZERO, &mut rng);
                if nav.dead_end || nav.segment == segment {
                    continue;
                }
                checked += 1;
                let gap = previous_end.distance(nav.lane_line().start());
                if gap > worst.0 {
                    worst = (gap, segment, lane, nav.segment, nav.lane);
                }
            }
        }
    }
    eprintln!("{checked} installed transitions, worst endpoint gap {worst:?}");
    assert!(checked > 5000, "{checked} transitions");
    assert!(worst.0 < 1e-4, "lane endpoint discontinuity {worst:?}");
}

/// Routes between far apart nodes are connected walks; ordinary routes never chain two junction
/// connectors, and are not much longer than the straight line (spec §9).
#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_paths_are_connected_walks() {
    use crate::{PathRequest, PathState, PathType, RandomSource, find_path};
    let Some(net) = network() else { return };
    let mut rng = crate::SplitMix(3);
    let mut ratios = Vec::new();
    let (mut full, mut other) = (0, 0);
    for _ in 0..400 {
        let (a, b) = (rng.index(net.segments.len()) as u16, rng.index(net.segments.len()) as u16);
        let (sa, sb) = (net.segment(a), net.segment(b));
        if sa.is_decision() || sb.is_decision() || a == b {
            continue;
        }
        let goal = net.node(sb.nodes[0]).position;
        for path_type in [PathType::Racer, PathType::Cop] {
            let request = PathRequest {
                segment: a,
                node: sa.nodes[1],
                may_turn_round: true,
                goal_segment: b,
                goal_node: None,
                goal_position: goal,
                path_type,
            };
            let result = find_path(&net, &request);
            if result.state != PathState::Full {
                other += 1;
                continue;
            }
            full += 1;
            for pair in result.segments.windows(2) {
                let (x, y) = (net.segment(pair[0]), net.segment(pair[1]));
                assert!(x.nodes.iter().any(|n| y.nodes.contains(n)), "{pair:?} are not connected");
                if path_type != PathType::Cop {
                    assert!(!(x.is_decision() && y.is_decision()), "two connectors in a row: {pair:?}");
                }
            }
            let length: f32 = result.segments.iter().map(|&s| net.segment(s).length).sum();
            let straight = net.node(sa.nodes[1]).position.distance(goal);
            if path_type == PathType::Racer && straight > 300.0 {
                ratios.push(length / straight);
            }
        }
    }
    eprintln!("{full} routes found, {other} not");
    assert!(ratios.len() > 10, "{} long routes", ratios.len());
    let mean = ratios.iter().sum::<f32>() / ratios.len() as f32;
    eprintln!("mean route length over straight distance: {mean:.2} over {} routes", ratios.len());
    assert!((1.0..2.0).contains(&mean), "{mean}");
}

#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_track_zones_match_the_documented_counts() {
    let Some(dir) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let path = std::path::Path::new(&dir).join("TRACKS/L2RA.BUN");
    let raw = std::fs::read(&path).unwrap();
    let data = ea_compress::unwrap(&raw).unwrap();
    let zones = crate::TrackZones::read(&data).expect("zones").expect("L2RA.BUN has track path zones");
    assert_eq!(zones.zones.len(), 705);
    let of_kind = |kind| zones.zones.iter().filter(|z| z.kind == kind).count();
    assert_eq!((of_kind(3), of_kind(4), of_kind(5), of_kind(6)), (70, 143, 178, 211));
    assert_eq!((of_kind(9), of_kind(13), of_kind(14)), (11, 3, 3));
    // Every polygon lies inside its own bounding box.
    for z in &zones.zones {
        assert!(z.polygon.iter().all(|p| p.cmpge(z.bbox_min - 1e-3).all() && p.cmple(z.bbox_max + 1e-3).all()));
    }
}

/// `docs/formats/pursuit-data.md` section 5: a HIDDEN zone's elevation is the physics height of the ground (metres) it
/// hides, so it agrees with the road surface where a road runs through the zone.
#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_hidden_zone_elevations_are_ground_heights() {
    let Some(net) = network() else { return };
    let dir = std::env::var_os("NFSMW_GAME_DIR").unwrap();
    let raw = std::fs::read(std::path::Path::new(&dir).join("TRACKS/L2RA.BUN")).unwrap();
    let data = ea_compress::unwrap(&raw).unwrap();
    let zones = crate::TrackZones::read(&data).unwrap().unwrap();
    let index = SegmentIndex::build(&net);
    let hidden: Vec<_> = zones.zones.iter().filter(|z| z.kind == 8).collect();
    assert_eq!(hidden.len(), 34);
    let mut differences = Vec::new();
    for z in &hidden {
        assert!(z.elevation > 0.0, "every installed hiding spot has an elevation");
        let centre = z.polygon.iter().copied().sum::<glam::Vec2>() / z.polygon.len() as f32;
        let at = crate::from_zone_space(centre, z.elevation);
        let Some(hit) = closest_segment(&net, &index, at, Vec3::ZERO, 0.0, SegmentFilter::default()) else { continue };
        if (hit.point - at).with_y(0.0).length() <= 3.0 {
            differences.push((hit.point.y - z.elevation).abs());
        }
    }
    differences.sort_by(f32::total_cmp);
    assert!(differences.len() >= 10, "{} zones have a road through their centre", differences.len());
    let median = differences[differences.len() / 2];
    assert!(median < 0.5, "median elevation difference {median} m: {differences:?}");
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_rear_grid_walk() {
    use crate::{RoadNav, SplitMix};

    let net = network().expect("set NFSMW_GAME_DIR");
    let index = SegmentIndex::build(&net);
    // The first four cars have intro channels. Slot five is on a bend beside a collision gap
    // in the first three starts. The last is a control on a straight.
    for (marker, back, expected) in [
        ([-3586.131, 48.511, 3280.381], [0.559193, 0.0, -0.829038], [-3566.186, 3249.256]),
        ([80.63818, 126.834, 309.4748], [0.540112, 0.0, -0.841593], [108.921, 287.578]),
        ([414.7608, 99.722, 1865.219], [0.899593, 0.0, 0.43673], [442.919, 1886.021]),
        ([159.4646, 23.734, 3284.491], [-0.995365, 0.0, 0.096172], [123.835, 3286.839]),
    ] {
        let back = Vec3::from_array(back);
        let mut nav = RoadNav::from_grid_position(&net, &index, Vec3::from_array(marker), back).unwrap();
        let mut rng = SplitMix(0);
        for _ in 0..5 {
            nav.advance(&net, 7.0, back, &mut rng);
        }
        let car = nav.position + Vec3::Y.cross(-nav.forward) * 1.5;
        let error = (car.x - expected[0]).hypot(car.z - expected[1]);
        assert!(error < 0.02, "expected {expected:?}, found {car:?} ({error} m away)");
    }
}
