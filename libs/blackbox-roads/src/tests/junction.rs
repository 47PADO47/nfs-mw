//! A traffic car's exit and lane at a junction. Spec: `docs/specs/ai-road-network.md` section 4.3.

use glam::Vec3;

use super::synth::*;
use crate::{RandomSource, RoadNav, RoadNetwork, RoadProfile, flags, rightmost_entrance, zone};

/// The two forward lanes of `two_way_profile` in the travel frame.
const CENTRE: usize = 3;
const CURB: usize = 4;
/// The connectors out of the south arm, in the order the node lists them.
const STRAIGHT: u16 = 4;
const RIGHT: u16 = 5;
const LEFT: u16 = 6;

/// Always draws the same fraction: 0.0 the first of three candidates, 0.4 the second, 0.9 the third.
struct Draw(f32);

impl RandomSource for Draw {
    fn next_f32(&mut self) -> f32 {
        self.0
    }
}

/// A source that must not be asked.
struct NoDraw;

impl RandomSource for NoDraw {
    fn next_f32(&mut self) -> f32 {
        panic!("one candidate needs no draw")
    }
}

/// Drives a car up the south arm in `lane` and over the junction node; the connector and lane it took.
fn cross(net: &RoadNetwork, lane: usize, toward: Vec3, rng: &mut impl RandomSource) -> (u16, usize) {
    let mut nav = RoadNav::traffic();
    nav.place(net, 0, 1, lane, 0.999);
    nav.advance(net, 1.0, toward, rng);
    assert!(!nav.dead_end);
    (nav.segment, nav.lane)
}

fn only_the_right_turn(net: &mut RoadNetwork) {
    for connector in [STRAIGHT, LEFT] {
        net.segments[usize::from(connector)].flags |= flags::NO_TRAFFIC;
    }
}

#[test]
fn the_rightmost_entrance_is_the_connector_of_the_right_turn() {
    let net = crossing();
    assert_eq!(rightmost_entrance(&net, EAST, 2), Some(RIGHT));
    assert_eq!(rightmost_entrance(&net, NORTH, 1), Some(7));
    assert_eq!(rightmost_entrance(&net, WEST, 3), Some(8));
    assert_eq!(rightmost_entrance(&net, SOUTH, 0), Some(LEFT));
    // The answer does not depend on the order the node lists its segments in.
    let mut shuffled = crossing();
    shuffled.nodes[usize::from(EAST)].segments = vec![7, 9, 2, 5];
    assert_eq!(rightmost_entrance(&shuffled, EAST, 2), Some(RIGHT));
    assert_eq!(rightmost_entrance(&chain_road(), 1, 1), None, "two segments are not a junction");
}

#[test]
fn an_entrance_counts_by_the_mirror_flag_of_the_road_entered() {
    // Lanes towards the junction only, at the south arm's junction node.
    let towards_only = RoadProfile {
        middle: 1,
        zones: vec![lane(zone::SHOULDER, 2.0), lane(zone::TRAFFIC, 2.0), lane(zone::SHOULDER, 6.0)],
    };
    let mut net = crossing();
    net.profiles.push(towards_only);
    net.nodes[usize::from(SOUTH)].profile = 2;
    assert_eq!(rightmost_entrance(&net, EAST, 2), Some(RIGHT));
    // The east arm's own start flag turns the south node's profile round: no lane comes from there any more.
    net.segments[2].flags |= flags::START_INVERTED;
    assert_eq!(rightmost_entrance(&net, EAST, 2), Some(9));
}

#[test]
fn the_curb_lane_turns_right_into_the_curb_lane() {
    assert_eq!(cross(&crossing(), CURB, Vec3::ZERO, &mut Draw(0.4)), (RIGHT, CURB));
}

#[test]
fn a_right_turn_out_of_the_centre_lane_gives_way_to_the_next_exit() {
    assert_eq!(cross(&crossing(), CENTRE, Vec3::ZERO, &mut Draw(0.4)), (LEFT, CENTRE));
    assert_eq!(cross(&crossing(), CENTRE, Vec3::ZERO, &mut Draw(0.0)), (STRAIGHT, CENTRE));
}

#[test]
fn the_only_exit_is_taken_without_a_draw_and_keeps_the_place_from_the_curb() {
    let mut net = crossing();
    only_the_right_turn(&mut net);
    assert_eq!(cross(&net, CENTRE, Vec3::ZERO, &mut NoDraw), (RIGHT, CENTRE));
    assert_eq!(cross(&net, CURB, Vec3::ZERO, &mut NoDraw), (RIGHT, CURB));
}

#[test]
fn one_lane_turning_right_onto_two_lands_in_the_centre_lane() {
    let mut net = crossing();
    only_the_right_turn(&mut net);
    for node in [0, SOUTH] {
        net.nodes[usize::from(node)].profile = 1;
    }
    assert_eq!(cross(&net, 2, Vec3::ZERO, &mut NoDraw), (RIGHT, CENTRE));
}

#[test]
fn two_lanes_turning_right_onto_one_both_may_turn() {
    let mut net = crossing();
    for node in [EAST, 5] {
        net.nodes[usize::from(node)].profile = 1;
    }
    assert_eq!(cross(&net, CENTRE, Vec3::ZERO, &mut Draw(0.4)), (RIGHT, 2));
    assert_eq!(cross(&net, CURB, Vec3::ZERO, &mut Draw(0.4)), (RIGHT, 2));
}

#[test]
fn a_target_picks_the_exit_that_points_its_way() {
    let net = crossing();
    assert_eq!(cross(&net, CURB, Vec3::X, &mut NoDraw), (RIGHT, CURB));
    assert_eq!(cross(&net, CENTRE, Vec3::X, &mut NoDraw), (RIGHT, CENTRE));
    assert_eq!(cross(&net, CURB, Vec3::Z, &mut NoDraw), (STRAIGHT, CURB));
    assert_eq!(cross(&net, CENTRE, Vec3::NEG_X, &mut NoDraw), (LEFT, CENTRE));
}

#[test]
fn a_target_does_not_open_a_closed_exit() {
    let mut net = crossing();
    net.segments[2].flags |= flags::NO_TRAFFIC;
    assert_eq!(cross(&net, CURB, Vec3::X, &mut NoDraw).0, STRAIGHT);
}

#[test]
fn of_two_exits_that_point_equally_the_later_one_wins() {
    assert_eq!(cross(&crossing(), CENTRE, Vec3::NEG_Z, &mut NoDraw), (LEFT, CENTRE));
}

#[test]
fn a_plain_road_that_goes_on_is_followed_whatever_its_flags() {
    let mut net = chain_road();
    net.segments[1] = segment([2, 1], 100.0, flags::NO_TRAFFIC | flags::ONE_WAY);
    let mut nav = RoadNav::traffic();
    nav.place(&net, 0, 1, CURB, 0.999);
    nav.advance(&net, 1.0, Vec3::ZERO, &mut NoDraw);
    assert_eq!((nav.segment, nav.node_ind, nav.dead_end), (1, 0, false));
}

#[test]
fn a_plain_road_is_taken_before_any_connector_at_the_same_node() {
    let mut net = crossing();
    net.nodes.push(crate::RoadNode { position: Vec3::new(-60.0, 0.0, -60.0), profile: 0, segments: vec![10] });
    net.segments.push(segment([SOUTH, 8], 70.0, 0));
    net.nodes[usize::from(SOUTH)].segments.push(10);
    assert_eq!(cross(&net, CURB, Vec3::X, &mut NoDraw), (10, CURB));
    assert_eq!(cross(&net, CENTRE, Vec3::ZERO, &mut NoDraw), (10, CENTRE));
}
