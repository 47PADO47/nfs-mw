use glam::Vec3;

use super::synth::*;
use crate::{SegmentFilter, SegmentIndex, closest_segment};

fn pick(y: f32) -> u16 {
    let net = stacked_roads();
    let index = SegmentIndex::build(&net);
    let point = Vec3::new(1.0, y, 50.0);
    closest_segment(&net, &index, point, Vec3::Z, 1.0, SegmentFilter::default()).expect("a road").segment
}

#[test]
fn a_car_on_the_lower_road_snaps_to_it() {
    assert_eq!(pick(0.5), 0);
}

#[test]
fn a_car_on_the_bridge_snaps_to_it() {
    assert_eq!(pick(10.5), 1);
}

#[test]
fn a_bounce_above_the_lower_road_still_selects_it() {
    // A car bouncing 2.5 m above the lower road is still on it.
    assert_eq!(pick(2.5), 0);
}

#[test]
fn collinear_segments_keep_the_distance_beyond_the_end_of_each_road() {
    let net = chain_road();
    let index = SegmentIndex::build(&net);
    for (z, expected) in [(95.0, 0), (105.0, 1), (125.0, 1)] {
        let point = Vec3::new(1.0, 0.7, z);
        let hit = closest_segment(&net, &index, point, Vec3::Z, 1.0, SegmentFilter::default()).unwrap();
        assert_eq!(hit.segment, expected);
        assert!((hit.point.z - z).abs() < 0.1);
    }
}

#[test]
fn the_wide_shoulder_on_the_left_does_not_extend_the_right_edge() {
    let mut net = stacked_roads();
    net.profiles.push(two_way_profile());
    net.profiles[0].zones.truncate(4);
    for node in &mut net.nodes[2..] {
        node.position.y = 1.0;
        node.profile = 1;
    }
    let index = SegmentIndex::build(&net);
    for (x, expected) in [(-8.0, 0), (8.0, 1)] {
        let hit =
            closest_segment(&net, &index, Vec3::new(x, 0.0, 50.0), Vec3::Z, 1.0, SegmentFilter::default()).unwrap();
        assert_eq!(hit.segment, expected);
    }
}
