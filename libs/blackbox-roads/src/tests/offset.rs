use glam::Vec3;

use super::synth::{chain_road, straight_road};
use crate::{LaneType, NavKind, RoadNav, SegmentFilter, SplitMix, flags};

fn cop() -> RoadNav {
    RoadNav::new(NavKind::Direction, LaneType::Cop, SegmentFilter::default())
}

#[test]
fn continuous_offset_survives_plain_joins_and_reversal() {
    let net = chain_road();
    let mut nav = cop();
    nav.init_at_segment(&net, 0, 0.5, Vec3::new(3.25, 0.0, 50.0), Vec3::Z, false);
    nav.preserve_offset_at(&net, Vec3::new(3.25, 0.0, 50.0));
    nav.enable_trail(&net);
    assert!((nav.position.x - 3.25).abs() < 1e-4);
    nav.advance(&net, 75.0, Vec3::Z, &mut SplitMix(1));
    assert_eq!(nav.segment, 1);
    assert!((nav.position.x - 3.25).abs() < 1e-4);
    let at = nav.position;
    nav.reverse(&net);
    assert!(nav.position.distance(at) < 1e-4);
    assert!(nav.forward.dot(-Vec3::Z) > 0.99);
    nav.advance(&net, 50.0, -Vec3::Z, &mut SplitMix(1));
    assert_eq!(nav.segment, 0);
    assert!((nav.position.x - 3.25).abs() < 1e-4);
}

#[test]
fn explicit_lane_placement_restores_indexed_geometry() {
    let net = straight_road();
    let mut nav = cop();
    nav.place(&net, 0, 1, 3, 0.5);
    nav.preserve_offset_at(&net, Vec3::new(3.25, 0.0, 50.0));
    nav.place(&net, 0, 1, 3, 0.5);
    assert!((nav.position.x - 2.0).abs() < 1e-4);
}

#[test]
fn heading_initialization_keeps_wrong_way_direction_but_traffic_admission_rejects_it() {
    let mut net = straight_road();
    net.segments[0].flags |= flags::ONE_WAY;
    let mut nav = cop();
    nav.init_at_segment(&net, 0, 0.5, Vec3::Z * 50.0, -Vec3::Z, false);
    assert_eq!(nav.node_ind, 0);
    assert!(!nav.can_traffic_spawn(&net, &mut SplitMix(1)));
    nav.init_in_lane(&net, 0, 2, 0.5);
    assert_eq!(nav.node_ind, 1);
}

#[test]
fn continuous_geometry_is_part_of_deterministic_state() {
    let net = straight_road();
    let mut a = cop();
    a.place(&net, 0, 1, 3, 0.5);
    let mut b = a.clone();
    b.preserve_offset_at(&net, a.position);
    let words = |nav: &RoadNav| {
        let mut words = Vec::new();
        nav.visit_state(&mut |word| words.push(word));
        words
    };
    assert_eq!(a.position, b.position);
    assert_ne!(words(&a), words(&b));
}

#[test]
fn selectable_offset_keeps_within_lane_position_and_existing_trail() {
    let net = chain_road();
    let mut nav = cop();
    nav.place(&net, 0, 1, 3, 0.2);
    nav.enable_trail(&net);
    nav.advance(&net, 20.0, Vec3::Z, &mut SplitMix(1));
    let count = nav.trail().unwrap().cookies().len();
    assert!(count > 2);
    let correction = nav.snap_offset_at(&net, Vec3::new(3.25, 0.0, nav.position.z)).unwrap();
    assert!(correction < 1e-4);
    assert!((nav.position.x - 3.25).abs() < 1e-4);
    assert_eq!(nav.trail().unwrap().cookies().len(), count);
}

#[test]
fn selectable_offset_uses_the_heading_end_profile_on_a_taper() {
    let mut net = straight_road();
    let mut far = net.profiles[0].clone();
    for lane in &mut far.zones {
        lane.offset += 4.0;
    }
    net.profiles.push(far);
    net.nodes[1].profile = 1;
    let mut nav = cop();
    nav.place(&net, 0, 1, 3, 0.1);
    let correction = nav.snap_offset_at(&net, Vec3::new(3.25, 0.0, 10.0)).unwrap();
    assert!((correction - 0.75).abs() < 1e-4);
    assert!((nav.position.x - 4.0).abs() < 1e-4);
}

#[test]
fn a_reset_goes_to_the_middle_of_a_lane_on_its_own_side() {
    let net = straight_road();
    let reset = |x: f32| {
        let mut nav = RoadNav::new(NavKind::Direction, LaneType::Reset, SegmentFilter::default());
        nav.init_at_segment(&net, 0, 0.5, Vec3::new(x, 0.0, 50.0), Vec3::Z, false);
        nav.snap_offset_at(&net, Vec3::new(x, 0.0, 50.0)).unwrap();
        nav.position.x
    };
    let own = reset(3.25);
    assert!((own - 2.0).abs() < 1e-4, "{own}");
    assert_eq!(reset(-9.0), own, "never into the oncoming lane");
}

fn racing() -> RoadNav {
    RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default())
}

#[test]
fn a_racing_cursor_seated_in_a_valid_lane_keeps_the_cars_lateral_position() {
    let net = straight_road();
    let index = crate::SegmentIndex::build(&net);
    // Inside the lane at +2 (and on the wrong side of the road at -0.5, which racers may use): kept as it is.
    for x in [3.25, -0.5] {
        let mut nav = racing();
        assert!(nav.seat_in_valid_lane(&net, &index, Vec3::new(x, 0.0, 50.0), Vec3::Z));
        assert!((nav.position.x - x).abs() < 1e-4, "{x}: {:?}", nav.position);
    }
    // On the shoulder (not selectable): pulled into the nearest lane, at its outer edge.
    let mut nav = racing();
    assert!(nav.seat_in_valid_lane(&net, &index, Vec3::new(9.0, 0.0, 50.0), Vec3::Z));
    assert!((nav.position.x - 8.0).abs() < 1e-4, "{:?}", nav.position);
}

/// `chain_road` whose far end (z = 200) narrows: lanes at +-1.5 and +-4.5, 3 m wide, shoulders at +-7.5.
fn narrowing_chain() -> crate::RoadNetwork {
    let mut net = chain_road();
    let mut narrow = net.profiles[0].clone();
    for (zone, offset) in narrow.zones.iter_mut().zip([7.5, 4.5, 1.5, 1.5, 4.5, 7.5]) {
        zone.offset = offset;
        zone.width = 3.0;
    }
    net.profiles.push(narrow);
    net.nodes[2].profile = 1;
    net
}

#[test]
fn a_seated_racing_offset_is_snapped_again_on_each_new_segment() {
    let net = narrowing_chain();
    let index = crate::SegmentIndex::build(&net);
    let mut nav = racing();
    assert!(nav.seat_in_valid_lane(&net, &index, Vec3::new(8.0, 0.0, 50.0), Vec3::Z));
    nav.enable_trail(&net);
    assert!((nav.position.x - 8.0).abs() < 1e-4);
    nav.advance(&net, 100.0, Vec3::Z, &mut SplitMix(1));
    assert_eq!(nav.segment, 1);
    // The nearest lane of the new segment is the one at 4.5: the offset is kept within 1.5 m of it.
    assert!((nav.position.x - 6.0).abs() < 1e-3, "{:?}", nav.position);
}

#[test]
fn a_preserved_racing_offset_is_carried_unchanged() {
    // The grid walker keeps a raw offset: no lane snap on the next segment.
    let net = narrowing_chain();
    let mut nav = racing();
    nav.place(&net, 0, 1, 4, 0.5);
    nav.preserve_offset_at(&net, Vec3::new(8.0, 0.0, 50.0));
    nav.advance(&net, 100.0, Vec3::Z, &mut SplitMix(1));
    assert_eq!(nav.segment, 1);
    assert!((nav.position.x - 8.0).abs() < 1e-3, "{:?}", nav.position);
}

#[test]
fn traffic_spawn_uses_the_destination_lane_offset_at_both_ends() {
    let mut net = straight_road();
    let mut end = net.profiles[0].clone();
    end.zones[3].offset = 3.5;
    end.zones[4].kind = crate::zone::SHOULDER;
    net.profiles.push(end);
    net.nodes[1].profile = 1;
    let mut nav = RoadNav::traffic();
    nav.place(&net, 0, 1, 4, 0.25);
    // Both draws resolve to the one remaining traffic lane.
    assert_eq!(RoadNav::spawn_lanes(&net, 0, 1), [3, 3]);
    assert!(nav.can_traffic_spawn(&net, &mut SplitMix(1)));
    assert_eq!(nav.lane, 3);
    assert!((nav.position.x - 3.5).abs() < 1e-4);
    assert!((nav.lane_line().start().x - 3.5).abs() < 1e-4);
    assert!((nav.lane_line().end().x - 3.5).abs() < 1e-4);
    assert_eq!(RoadNav::spawn_lanes(&net, 0, 0).len(), 2);
}

#[test]
fn traffic_can_continue_through_a_narrowing_that_rejects_fresh_spawns() {
    let mut net = chain_road();
    let mut end = net.profiles[0].clone();
    end.zones.truncate(4);
    net.profiles.push(end);
    net.nodes[2].profile = 1;
    let mut nav = RoadNav::traffic();
    nav.place(&net, 0, 1, 4, 0.9);
    nav.advance(&net, 30.0, Vec3::ZERO, &mut SplitMix(1));
    assert_eq!((nav.segment, nav.lane), (1, 3));
    let mut rng = SplitMix(42);
    assert!(!nav.can_traffic_spawn(&net, &mut rng));
    assert_eq!(rng.0, 42);
    net.nodes[1].profile = 1;
    assert_eq!(RoadNav::spawn_lanes(&net, 1, 0), [1, 2, 2]);
}

#[test]
fn forward_join_moves_only_the_far_endpoint_into_the_new_lane() {
    let net = narrowing_chain();
    let index = crate::SegmentIndex::build(&net);
    let at = Vec3::new(8.0, 0.0, 50.0);
    let mut nav = RoadNav::from_road_position(&net, &index, at, Vec3::Z).unwrap();
    let end = nav.lane_line().end();
    nav.advance(&net, 100.0, Vec3::ZERO, &mut SplitMix(1));
    assert_eq!(nav.segment, 1);
    assert_eq!(nav.lane_line().start(), end);
    assert!((nav.lane_line().end().x - 6.0).abs() < 1e-4);
    assert!((nav.position.distance(end) - 50.0).abs() < 1e-3);
}

#[test]
fn road_position_bounds_keep_the_packed_horizontal_scale_in_both_directions() {
    let mut net = chain_road();
    let index = crate::SegmentIndex::build(&net);
    let at = Vec3::Z * 50.0;
    let width = |net: &crate::RoadNetwork, heading| {
        let nav = RoadNav::from_road_position(net, &index, at, heading).unwrap();
        let [left, right] = nav.corridor_edges(net);
        assert!((right.x - left.x) * heading.z > 0.0);
        left.distance(right)
    };
    let full = width(&net, Vec3::Z);
    net.segments[0].packed_xz = Some([[0, 120], [0, -120]]);
    for heading in [Vec3::Z, Vec3::NEG_Z] {
        assert!((width(&net, heading) - full * (120.0 / 127.0)).abs() < 1e-4);
    }
    let mut ordinary = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
    ordinary.init_at_segment(&net, 0, 0.5, at, Vec3::Z, false);
    ordinary.enable_trail(&net);
    let [left, right] = ordinary.corridor_edges(&net);
    assert!((left.distance(right) - full).abs() < 1e-4);
}

#[test]
fn road_position_projects_from_the_inclined_line_in_both_directions() {
    let mut net = straight_road();
    net.nodes[1].position = Vec3::new(0.0, 75.0, 100.0);
    net.segments[0].length = 125.0;
    let index = crate::SegmentIndex::build(&net);
    let at = Vec3::new(3.0, 37.5, 50.0);
    for heading in [Vec3::Z, Vec3::NEG_Z] {
        let nav = RoadNav::from_road_position(&net, &index, at, heading).unwrap();
        assert!((nav.continuous_offset().unwrap() - heading.z * 2.4).abs() < 1e-4);
        assert!((nav.position.x - 2.4).abs() < 1e-4);
    }
}
