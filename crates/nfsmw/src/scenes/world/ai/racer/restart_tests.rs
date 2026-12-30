//! The race action's restart after a reverse manoeuvre (`racer/restart.rs`).

use blackbox_roads::{Body, LaneType, NavKind, RoadNav, SegmentFilter, SegmentIndex, SplitMix};
use blackbox_vehicle::performance::{Performance, TABLE_SIZE};
use glam::{Vec2, Vec3};
use nfsmw_data::pursuit::AiVehicle;

use super::RacerState;
use crate::scenes::world::ai::traffic::CarState;
use crate::scenes::world::race::test_roads::{network, route};

fn racer() -> RacerState {
    let limits = Performance { top_speed: 60.0, acceleration: [4.0; TABLE_SIZE], start_grip: 1.0, end_grip: 1.0 };
    let mut racer = RacerState::new(1, limits, AiVehicle::default(), limits, [1.0; 3], 0.5, 40.0);
    racer.held = false;
    racer
}

fn car(position: Vec3, speed: f32) -> CarState {
    CarState {
        body: Body { position, velocity: Vec3::Z * speed, forward: Vec2::Y, half_width: 1.0, half_length: 2.0 },
        forward_speed: speed,
        radius: 2.5,
        mass: 1400.0,
        tractor: false,
    }
}

#[test]
fn the_race_action_restarts_from_the_car_after_backing_up() {
    let net = network();
    let index = SegmentIndex::build(&net);
    let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
    nav.init_at_segment(&net, 0, 0.1, Vec3::new(1.0, 0.0, 10.0), Vec3::Z, false);
    nav.enable_trail(&net);
    nav.advance(&net, 120.0, Vec3::Z, &mut SplitMix(1));
    assert!(nav.position.z > 100.0, "the cursor ran far ahead during the manoeuvre");
    let mut state = racer();
    state.governor.speed_limit = 55.0;
    state.nitrous_timer.seconds = -12.0;
    state.nitrous_on = true;
    state.repath = 0.7;
    state.last_speed = Some(30.0);
    state.begin_unstuck();
    assert!(state.unstucking());

    // Backing out at 1.5 m/s: the signed speed is negative, the speed limit starts at 0.
    // A metre right of the centre of the lane at +2 m.
    let backing = car(Vec3::new(3.0, 0.0, 40.0), -1.5);
    state.begin_action(&net, &index, &mut nav, &backing);
    assert!(!state.unstucking());
    assert_eq!(state.governor.speed_limit, 0.0);
    assert_eq!(state.last_speed, Some(-1.5));
    assert_eq!(state.nitrous_timer.seconds, 0.0, "the nitrous timer starts again from zero");
    assert!(!state.nitrous_on);
    assert_eq!(state.repath, 0.0, "a new search of the road ahead is due at once");
    assert!((nav.position.z - 40.0).abs() < 1.0, "the cursor is seated again at the car: {:?}", nav.position);
    assert!((nav.position.x - 3.0).abs() < 1e-3, "in a valid lane, keeping the car's side: {:?}", nav.position);
    assert!(nav.trail().is_some(), "with a fresh trail");

    // Rolling forwards at 6 m/s: the speed limit starts at that speed.
    state.begin_unstuck();
    state.begin_action(&net, &index, &mut nav, &car(Vec3::new(3.0, 0.0, 40.0), 6.0));
    assert_eq!(state.governor.speed_limit, 6.0);
}

#[test]
fn both_recovery_placements_keep_the_race_road_under_an_overpass() {
    let mut net = network();
    let course = route(&net, &SegmentIndex::build(&net));
    // A second road runs directly above the course. Only the lower deck is in the race.
    let mut bridge = net.segments[0].clone();
    for node in &mut bridge.nodes {
        let mut upper = net.nodes[*node as usize].clone();
        upper.position.y += 10.0;
        upper.segments = vec![3];
        *node = net.nodes.len() as u16;
        net.nodes.push(upper);
    }
    net.segments.push(bridge);
    let index = SegmentIndex::build(&net);
    let mut state = racer();
    state.route = Some(course.into());
    state.set_leg(Some(0));
    let body = car(Vec3::new(3.0, 10.0, 40.0), 0.0);
    let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
    assert!(nav.init_at_point(&net, &index, body.body.position, Vec3::Z, false));
    assert_eq!(nav.segment, 3);
    nav.follow(&net, vec![3], Some((3, 0.9)), blackbox_roads::PathType::Racer);
    state.reset_cursor(&net, &index, &mut nav, &body, true);
    assert_eq!((nav.segment, nav.node_ind), (0, 1));
    assert!(nav.path.is_empty() && nav.goal.is_none());
    assert_eq!(nav.kind, NavKind::Direction);
    state.begin_action(&net, &index, &mut nav, &body);
    assert_eq!((nav.segment, nav.node_ind), (0, 1));
    assert!((nav.position.x - 3.0).abs() < 1e-3);
    assert!(nav.position.y.abs() < 1e-3);
}

#[test]
fn restarting_in_a_junction_uses_a_regular_race_road() {
    let mut net = network();
    let index = SegmentIndex::build(&net);
    let mut state = racer();
    state.route = Some(route(&net, &index).into());
    state.set_leg(Some(0));
    net.segments[0].flags |= blackbox_roads::flags::DECISION;
    let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
    state.begin_action(&net, &index, &mut nav, &car(Vec3::new(1.0, 0.0, 95.0), 0.0));
    assert_eq!((nav.segment, nav.node_ind), (1, 1));
}

#[test]
fn restarting_facing_backwards_on_the_final_segment_uses_the_race_direction() {
    let net = network();
    let index = SegmentIndex::build(&net);
    let mut state = racer();
    state.route = Some(route(&net, &index).into());
    state.set_leg(Some(1));
    let mut body = car(Vec3::new(2.0, 0.0, 160.0), 0.0);
    body.body.forward = Vec2::NEG_Y;
    let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
    state.begin_action(&net, &index, &mut nav, &body);
    assert_eq!((nav.segment, nav.node_ind), (1, 1));
    state.repath_to(&net, &index, &mut nav, &body, Vec3::Z * 230.0);
    nav.advance(&net, 20.0, Vec3::Z, &mut SplitMix(0));
    assert!(nav.position.z > 175.0, "the only remaining road has no successor to infer direction from");
}

#[test]
fn a_rollover_reset_ends_a_reverse_manoeuvre() {
    let mut state = racer();
    state.begin_unstuck();
    state.after_reset();
    assert!(!state.unstucking());
}
