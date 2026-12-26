//! The turn a traffic cursor is going to make, looked up before the junction.

use glam::Vec3;

use super::signal::junction;
use super::synth::{SOUTH, crossing};
use crate::{RandomSource, RoadNav, SplitMix, TurnSide, flags};

/// A cursor on the west arm of the four-way junction, driving east; the arm is 100 m long.
fn on_west_arm(t: f32) -> (crate::RoadNetwork, RoadNav) {
    let net = junction(4);
    let mut nav = RoadNav::traffic();
    nav.place(&net, 0, 1, 3, t);
    (net, nav)
}

struct Never;

impl RandomSource for Never {
    fn next_f32(&mut self) -> f32 {
        panic!("the exit was already chosen")
    }
}

#[test]
fn a_junction_out_of_reach_is_not_looked_at() {
    let (net, mut nav) = on_west_arm(0.1);
    assert_eq!(nav.turn_ahead(&net, 50.0, &mut Never), None);
}

#[test]
fn the_cursor_takes_the_exit_that_was_announced() {
    for seed in 0..32 {
        let (net, mut nav) = on_west_arm(0.5);
        let turn = nav.turn_ahead(&net, 80.0, &mut SplitMix(seed)).expect("the junction is 50 m ahead");
        assert_eq!((turn.segment, turn.node), (0, 0));
        assert_eq!(nav.turn_ahead(&net, 80.0, &mut Never).as_ref(), Some(&turn), "asking again changes nothing");
        nav.advance(&net, 55.0, Vec3::ZERO, &mut Never);
        assert_eq!(nav.segment, turn.connector);
        assert_eq!(nav.turn_taken(&net), Some(turn.clone()), "the same turn is seen from inside");
        nav.advance(&net, 30.0, Vec3::ZERO, &mut Never);
        assert!(nav.forward.dot(turn.heading_out) > 0.99, "seed {seed}");
    }
}

#[test]
fn turns_are_signalled_to_their_side_and_straight_on_is_not() {
    let mut seen = Vec::new();
    for seed in 0..64 {
        // The right turn is made from the outer lane, the left one from the inner lane.
        let (net, mut nav) = on_west_arm(0.5);
        nav.place(&net, 0, 1, 3 + (seed % 2) as usize, 0.5);
        let turn = nav.turn_ahead(&net, 80.0, &mut SplitMix(seed)).unwrap();
        assert!(turn.heading_in.distance(Vec3::X) < 1e-3);
        // Driving east (+x) with y up and z to the left: south (-z) is on the right.
        let expected = match turn.heading_out {
            out if out.dot(Vec3::NEG_Z) > 0.9 => Some(TurnSide::Right),
            out if out.dot(Vec3::Z) > 0.9 => Some(TurnSide::Left),
            _ => None,
        };
        assert_eq!(turn.side, expected, "{turn:?}");
        assert!(turn.path.len() > turn.exit_from);
        seen.push(turn.side);
    }
    for side in [None, Some(TurnSide::Left), Some(TurnSide::Right)] {
        assert!(seen.contains(&side), "{side:?} never came up");
    }
}

#[test]
fn a_car_in_the_outer_lane_hardly_ever_turns_left_across_the_inner_one() {
    let left = |lane| {
        let turns = (0..200).filter(|&seed| {
            let (net, mut nav) = on_west_arm(0.5);
            nav.place(&net, 0, 1, lane, 0.5);
            nav.turn_ahead(&net, 80.0, &mut SplitMix(seed)).unwrap().side == Some(TurnSide::Left)
        });
        turns.count()
    };
    assert!(left(3) > 50 && left(4) < 10, "{} {}", left(3), left(4));
}

#[test]
fn looking_ahead_does_not_change_how_often_an_exit_is_taken() {
    let (mut early, mut late) = ([0; 8], [0; 8]);
    let index = |net: &crate::RoadNetwork, nav: &RoadNav| net.segment(nav.segment).nodes[nav.node_ind] as usize;
    for seed in 0..400 {
        let (net, mut nav) = on_west_arm(0.5);
        nav.advance(&net, 55.0, Vec3::ZERO, &mut SplitMix(seed));
        late[index(&net, &nav)] += 1;
        let (net, mut nav) = on_west_arm(0.5);
        nav.turn_ahead(&net, 80.0, &mut SplitMix(seed));
        nav.advance(&net, 55.0, Vec3::ZERO, &mut Never);
        early[index(&net, &nav)] += 1;
    }
    assert_eq!(early, late, "the same draw gives the same exit, early or late");
}

/// The side signalled at the south arm of the crossing by a car that turns right, after `change` to the network.
fn right_turn_side(change: impl Fn(&mut crate::RoadNetwork)) -> Option<TurnSide> {
    let mut net = crossing();
    change(&mut net);
    (0..64)
        .find_map(|seed| {
            let mut nav = RoadNav::traffic();
            // The lane at the kerb, from which cars turn right.
            nav.place(&net, 0, 1, 4, 0.5);
            nav.turn_ahead(&net, 80.0, &mut SplitMix(seed)).filter(|turn| turn.connector == 5)
        })
        .expect("some car turns right")
        .side
}

#[test]
fn a_corner_without_another_way_is_a_bend_of_the_road() {
    assert_eq!(right_turn_side(|_| ()), Some(TurnSide::Right));
    assert_eq!(right_turn_side(|net| net.nodes[SOUTH as usize].segments = vec![0, 5]), None);
}

#[test]
fn a_way_that_traffic_may_not_take_still_makes_it_a_turn_but_a_shortcut_does_not() {
    let others = |net: &mut crate::RoadNetwork, flag: u16| {
        for connector in [4, 6] {
            net.segments[connector].flags |= flag;
        }
    };
    assert_eq!(right_turn_side(|net| others(net, flags::NO_TRAFFIC)), Some(TurnSide::Right));
    assert_eq!(right_turn_side(|net| others(net, flags::NO_TRAFFIC | flags::SHORTCUT)), None);
}
