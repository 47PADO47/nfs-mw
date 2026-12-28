//! The race action's restart after a reverse manoeuvre (`racer/restart.rs`).

use blackbox_roads::{Body, LaneType, NavKind, RoadNav, SegmentFilter, SegmentIndex, SplitMix};
use blackbox_vehicle::performance::{Performance, TABLE_SIZE};
use glam::{Vec2, Vec3};
use nfsmw_data::pursuit::AiVehicle;

use super::RacerState;
use crate::scenes::world::ai::traffic::CarState;
use crate::scenes::world::race::test_roads::network;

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
fn a_rollover_reset_ends_a_reverse_manoeuvre() {
    let mut state = racer();
    state.begin_unstuck();
    state.after_reset();
    assert!(!state.unstucking());
}
