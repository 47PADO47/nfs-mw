//! How far a cursor moves over when it comes onto the next road.

use glam::Vec3;

use super::synth::{chain_road, one_lane_profile};
use crate::{RoadNav, RoadNetwork, SplitMix};

/// The shift on the second road for a car that comes from `lane` of the first.
fn shift_from(net: &RoadNetwork, lane: usize) -> f32 {
    let mut nav = RoadNav::traffic();
    nav.place(net, 0, 1, lane, 0.9);
    nav.advance(net, 15.0, Vec3::ZERO, &mut SplitMix(1));
    assert_eq!(nav.segment, 1);
    nav.lane_shift(net)
}

#[test]
fn a_car_whose_lane_ends_moves_over_and_its_neighbour_does_not() {
    let mut net = chain_road();
    net.profiles.push(one_lane_profile());
    net.nodes[2].profile = 1;
    assert_eq!(shift_from(&net, 3), 0.0, "the lane at the centre goes on");
    assert!((shift_from(&net, 4) + 4.0).abs() < 0.1, "one lane to the left: {}", shift_from(&net, 4));
}

#[test]
fn a_bend_is_no_change_of_lane() {
    for side in [-60.0, -20.0, 20.0, 60.0] {
        let mut net = chain_road();
        net.nodes[2].position.x = side;
        for lane in [3, 4] {
            assert!(shift_from(&net, lane).abs() < 1.0, "{side} m aside, lane {lane}: {}", shift_from(&net, lane));
        }
    }
}
