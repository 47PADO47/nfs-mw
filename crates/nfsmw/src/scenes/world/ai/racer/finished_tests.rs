//! A finished opponent brakes to a stop; a racer without a goal that has not finished cruises on.

use blackbox_roads::{Body, LaneType, NavKind, RoadNav, SegmentFilter, SegmentIndex, SplitMix};
use blackbox_vehicle::performance::{Performance, TABLE_SIZE};
use glam::{Vec2, Vec3};
use nfsmw_data::pursuit::AiVehicle;

use super::{RacerState, RacerThink, TankView};
use crate::scenes::world::ai::car::Ctx;
use crate::scenes::world::ai::traffic::CarState;
use crate::scenes::world::race::test_roads::network;

fn think(finished: bool) -> (RacerThink, RacerState, Vec3) {
    let net = network();
    let index = SegmentIndex::build(&net);
    let limits = Performance { top_speed: 60.0, acceleration: [4.0; TABLE_SIZE], start_grip: 1.0, end_grip: 1.0 };
    let mut state = RacerState::new(1, limits, AiVehicle::default(), limits, [1.0; 3], 0.5, 30.0);
    state.held = false;
    state.nitrous_on = true;
    state.set_goal(None);
    state.set_finished(finished);
    let at = Vec3::new(2.0, 0.0, 40.0);
    let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
    assert!(nav.seat_in_valid_lane(&net, &index, at, Vec3::Z));
    nav.enable_trail(&net);
    let car = CarState {
        body: Body { position: at, velocity: Vec3::Z * 30.0, forward: Vec2::Y, half_width: 1.0, half_length: 2.0 },
        forward_speed: 30.0,
        radius: 2.5,
        mass: 1400.0,
        tractor: false,
    };
    let mut rng = SplitMix(1);
    let mut ctx = Ctx {
        net: &net,
        index: &index,
        rng: &mut rng,
        bodies: &[],
        radii: &[],
        me: 0,
        player: None,
        aims: &[],
        slotted: &[],
        lights: None,
    };
    let none: [Body; 0] = [];
    let decided =
        state.think(&mut ctx, &mut nav, &car, none, false, TankView { tank: 1.0, held: true, ..Default::default() });
    (decided, state, at)
}

#[test]
fn a_finished_opponent_asks_for_a_stop_and_keeps_steering_along_the_road() {
    let (decided, state, at) = think(true);
    assert_eq!(decided.speed, 0.0, "a request of 0: the pedal controller brakes fully");
    assert!(!state.nitrous(), "no nitrous after the finish");
    assert!(decided.target.z > at.z + 20.0, "the steer target runs on ahead along the road: {:?}", decided.target);
}

#[test]
fn a_racer_without_a_goal_that_has_not_finished_still_cruises() {
    let (decided, _, _) = think(false);
    assert!(decided.speed > 0.0, "{}", decided.speed);
}
