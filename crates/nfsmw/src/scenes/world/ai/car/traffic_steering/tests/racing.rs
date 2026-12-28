//! Driving feedback must use the body from this step, between action updates.
use super::*;
use crate::scenes::world::ai::racer::RacerState;
use blackbox_driver::{ControllerKind, DriveFlags, DriveRequest, Driver};
use blackbox_vehicle::performance::{Performance, TABLE_SIZE};

fn history(driver: &Driver) -> Vec<u32> {
    let mut words = Vec::new();
    driver.visit_state(&mut |value| words.push(value));
    words
}

#[test]
fn the_racer_controller_reads_the_advanced_body() {
    let (mut car, net, collision, surfaces) = fixture(false, 20.0);
    let limits = Performance { top_speed: 60.0, acceleration: [4.0; TABLE_SIZE], start_grip: 1.0, end_grip: 1.0 };
    let mut racer = RacerState::new(1, limits, Default::default(), limits, [1.0; 3], 0.5, 20.0);
    racer.held = false;
    car.role = Role::Racer(Box::new(racer));
    car.driver = Driver::new(ControllerKind::Pid, false);
    car.sim.configure_racer();
    check_feedback(car, net, collision, surfaces, DriveFlags::FULL);
}

#[test]
fn an_opponent_answers_hits_with_its_racer_goal_and_a_person_on_its_car_does_not() {
    let (mut car, _, _, _) = fixture(false, 20.0);
    assert_eq!(car.collision_goal(), None, "traffic keeps the default profile");
    let limits = Performance { top_speed: 60.0, acceleration: [4.0; TABLE_SIZE], start_grip: 1.0, end_grip: 1.0 };
    car.role = Role::Racer(Box::new(RacerState::new(1, limits, Default::default(), limits, [1.0; 3], 0.5, 20.0)));
    assert_eq!(car.collision_goal(), Some(blackbox_attrib::vlt_hash("AIGoalRacer")));
    let Role::Racer(racer) = &mut car.role else { unreachable!() };
    racer.human = Some(Default::default());
    assert_eq!(car.collision_goal(), None);
}

#[test]
fn the_patrol_controller_reads_the_advanced_body() {
    let (car, net, collision, surfaces) = fixture(true, 20.0);
    check_feedback(car, net, collision, surfaces, DriveFlags::SIMPLE);
}

#[test]
fn a_promoted_cop_reads_the_advanced_body() {
    use crate::scenes::world::ai::cop::CopCar;
    let (mut car, net, collision, surfaces) = fixture(true, 20.0);
    let performance = Performance { top_speed: 60.0, acceleration: [4.0; TABLE_SIZE], start_grip: 1.0, end_grip: 1.0 };
    let cop = CopCar { performance, ai: Default::default() };
    assert!(car.join_pursuit(cop, performance, &net, &SegmentIndex::build(&net)));
    check_feedback(car, net, collision, surfaces, DriveFlags::FULL);
}

fn check_feedback(
    mut car: AiCar,
    net: RoadNetwork,
    collision: CollisionWorld,
    surfaces: SurfaceTable,
    flags: DriveFlags,
) {
    let index = SegmentIndex::build(&net);
    let mut props = PropWorld::default();
    let mut rng = SplitMix(1);
    let mut changed = false;
    for _ in 0..5 {
        // Keep the action's goal fixed. Only feedback is under test here.
        car.steps = 1;
        car.target = car.body().position + Vec3::new(1.0, 0.0, 32.0);
        car.speed = 20.1;
        let bodies = [(car.body(), false)];
        let mut ctx = Ctx {
            net: &net,
            index: &index,
            rng: &mut rng,
            bodies: &bodies,
            radii: &[],
            me: 0,
            player: None,
            aims: &[],
            slotted: &[],
            lights: None,
        };
        let request = DriveRequest { target: car.target, speed: car.speed, flags };
        let clock = car.elapsed;
        let mut before = car.driver.clone();
        let mut expected = car.driver.clone();
        let prior = car.sim.driver_view();
        before.step(&prior, &request, STEP, clock);
        let start = car.begin_step(&mut ctx, &mut props, &collision).unwrap();
        let now = car.sim.driver_view();
        expected.step(&now, &request, STEP, clock);
        assert_eq!(history(&car.driver), history(&expected));
        changed |= (now.forward_speed - prior.forward_speed).abs() > 1e-4 && history(&before) != history(&expected);
        car.finish_body(&start, &collision, &mut props, &surfaces);
        car.sim.integration().run(
            &start.car,
            &WorldGround { collision: &collision, surfaces: &surfaces },
            Some(&collision),
        );
        car.finish_step(&start, (&net, &index, &[]), &collision, &mut props, &surfaces, false);
    }
    assert!(changed, "the fixture must distinguish the two readings");
}

#[test]
fn the_race_think_pauses_while_a_stuck_racer_backs_up_and_restarts_after() {
    let (mut car, net, collision, _) = fixture(false, 8.0);
    let limits = Performance { top_speed: 60.0, acceleration: [4.0; TABLE_SIZE], start_grip: 1.0, end_grip: 1.0 };
    let mut racer = RacerState::new(1, limits, Default::default(), limits, [1.0; 3], 0.5, 8.0);
    racer.held = false;
    racer.set_goal(Some(Vec3::new(2.0, 0.0, 250.0)));
    racer.begin_unstuck();
    car.role = Role::Racer(Box::new(racer));
    car.driver = Driver::new(ControllerKind::Pid, false);
    car.sim.configure_racer();
    car.driver.start_reverse_override(2.0, false);
    let index = SegmentIndex::build(&net);
    let mut rng = SplitMix(1);
    let frozen = (Vec3::new(9.0, 0.0, 9.0), 33.0);
    (car.target, car.speed) = frozen;
    let cursor = car.nav.position;
    let bodies = [(car.body(), false)];
    let mut ctx = Ctx {
        net: &net,
        index: &index,
        rng: &mut rng,
        bodies: &bodies,
        radii: &[],
        me: 0,
        player: None,
        aims: &[],
        slotted: &[],
        lights: None,
    };
    car.think(&mut ctx, &collision);
    assert_eq!((car.target, car.speed), frozen, "the last race target and request stay during the manoeuvre");
    assert_eq!(car.nav.position, cursor, "the cursor does not advance");
    assert!(car.racer_mut().unwrap().unstucking());
    car.driver.reset();
    car.think(&mut ctx, &collision);
    assert!(!car.racer_mut().unwrap().unstucking(), "the race action restarted");
    assert_ne!(car.target, frozen.0);
    assert!(car.speed < 20.0, "the request starts again from the car's speed: {}", car.speed);
}

#[test]
fn a_racer_that_leaves_the_loaded_world_while_backing_up_drives_on_after() {
    let (mut car, net, collision, _) = fixture(false, 8.0);
    let limits = Performance { top_speed: 60.0, acceleration: [4.0; TABLE_SIZE], start_grip: 1.0, end_grip: 1.0 };
    let mut racer = RacerState::new(1, limits, Default::default(), limits, [1.0; 3], 0.5, 8.0);
    racer.held = false;
    racer.set_goal(Some(Vec3::new(2.0, 0.0, 250.0)));
    racer.begin_unstuck();
    car.role = Role::Racer(Box::new(racer));
    car.driver = Driver::new(ControllerKind::Pid, false);
    car.sim.configure_racer();
    car.driver.start_reverse_override(2.0, false);
    let index = SegmentIndex::build(&net);
    let mut rng = SplitMix(1);
    let bodies = [(car.body(), false)];
    let mut ctx = Ctx {
        net: &net,
        index: &index,
        rng: &mut rng,
        bodies: &bodies,
        radii: &[],
        me: 0,
        player: None,
        aims: &[],
        slotted: &[],
        lights: None,
    };
    car.stand_in.active = true;
    let start = car.physics_position();
    for _ in 0..115 {
        car.stand_in_step(&mut ctx, &collision);
    }
    assert!(car.racer_mut().unwrap().unstucking(), "still backing up");
    assert!((car.physics_position() - start).length() < 3.0, "in reverse it barely moves");
    for _ in 0..180 {
        car.stand_in_step(&mut ctx, &collision);
    }
    assert!(!car.racer_mut().unwrap().unstucking());
    assert!(car.physics_position().z > start.z + 10.0, "it drives on: {:?}", car.physics_position());
}

#[test]
fn an_overturned_opponent_returns_to_its_oldest_road_point_after_four_seconds() {
    use crate::scenes::world::drive::reset_trail::Crumb;
    let (mut car, _, collision, surfaces) = fixture(false, 20.0);
    let net = crate::scenes::world::race::test_roads::network();
    let index = SegmentIndex::build(&net);
    let ground = WorldGround { collision: &collision, surfaces: &surfaces };
    let limits = Performance { top_speed: 60.0, acceleration: [4.0; TABLE_SIZE], start_grip: 1.0, end_grip: 1.0 };
    let mut racer = RacerState::new(1, limits, Default::default(), limits, [1.0; 3], 0.5, 20.0);
    racer.held = false;
    car.role = Role::Racer(Box::new(racer));
    car.driver = Driver::new(ControllerKind::Pid, false);
    car.sim.configure_racer();
    car.sim.body_mut().set_orientation(glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
    car.step_delta = 0.125;
    assert!(car.sim.telemetry().wheels_on_ground < 4);
    for _ in 0..33 {
        car.check_racer_reset((&net, &index, &[]), &ground);
    }
    assert!(!car.sim.reset_collision_active(), "no trail yet");
    let racer = car.racer_mut().unwrap();
    racer.reset.flip.clear();
    let first = Crumb { position: Vec3::new(5.0, 0.0, 0.0), heading: 0.0 };
    racer.reset.trail.record(first);
    racer.reset.trail.record(Crumb { position: Vec3::new(9.0, 0.0, 0.0), heading: 0.0 });
    for _ in 0..32 {
        car.check_racer_reset((&net, &index, &[]), &ground);
    }
    assert!(!car.sim.reset_collision_active(), "exactly four seconds");
    car.driver.start_reverse_override(2.0, false);
    car.check_racer_reset((&net, &index, &[]), &ground);
    assert!(car.sim.reset_collision_active());
    assert_eq!(car.driver.reverse_override_left(), 0.0);
    assert!(car.sim.up().y > 0.99);
    assert!(car.sim.velocity().length() < 0.001);
    let reset = &car.racer_mut().unwrap().reset;
    assert_eq!(reset.trail.oldest(), Some(first));
    assert_eq!(reset.trail.len(), 1);
    assert_eq!(reset.flip.elapsed(), 0.0);
}

#[test]
fn an_overturned_opponent_in_a_race_lands_on_the_race_road_facing_along_it() {
    let (landed, nose) = race_rollover(0.0, &[]);
    assert!(landed.x.abs() < 8.0 && (landed.z - 20.0).abs() < 1.0, "on the road beside it: {landed}");
    assert!(nose.z > 0.99, "facing along the race: {nose}");
}

#[test]
fn an_overturned_opponent_keeps_its_breadcrumb_when_the_road_is_on_another_deck() {
    let (landed, nose) = race_rollover(-7.0, &[]);
    assert!((landed.x - 12.0).abs() < 1.0 && (landed.z - 20.0).abs() < 1.0, "keeps the breadcrumb: {landed}");
    assert!(nose.z < -0.99, "keeps the recorded heading: {nose}");
}

#[test]
fn a_race_reset_cannot_cross_an_active_barrier_even_at_its_end() {
    use blackbox_roads::ActiveBarrier;
    use glam::Vec2;
    let wall = ActiveBarrier { a: Vec2::new(10.0, -9.0), b: Vec2::new(30.0, -9.0), drive_through: true };
    for line in [wall, ActiveBarrier { b: Vec2::new(20.0, -9.0), drive_through: false, ..wall }] {
        let (landed, nose) = race_rollover(0.0, &[line]);
        assert!((landed.x - 12.0).abs() < 1.0 && nose.z < -0.99, "crossing: {landed}");
    }
    let parallel = ActiveBarrier { a: Vec2::new(20.0, -10.0), b: Vec2::new(20.0, -5.0), ..wall };
    let (landed, nose) = race_rollover(0.0, &[parallel]);
    assert!(landed.x.abs() < 8.0 && nose.z > 0.99, "parallel: {landed}");
}

fn race_rollover(deck: f32, lines: &[blackbox_roads::ActiveBarrier]) -> (Vec3, Vec3) {
    use crate::scenes::world::drive::reset_trail::Crumb;
    use crate::scenes::world::race::test_roads;
    let (mut car, _, collision, surfaces) = fixture(false, 20.0);
    let ground = WorldGround { collision: &collision, surfaces: &surfaces };
    let mut net = test_roads::network();
    for node in &mut net.nodes {
        node.position.y = deck;
    }
    let index = SegmentIndex::build(&net);
    let route = test_roads::route(&net, &index);
    let limits = Performance { top_speed: 60.0, acceleration: [4.0; TABLE_SIZE], start_grip: 1.0, end_grip: 1.0 };
    let mut racer = RacerState::new(1, limits, Default::default(), limits, [1.0; 3], 0.5, 20.0);
    racer.held = false;
    racer.route = Some(route.into());
    racer.set_leg(Some(0));
    // It slid off the road's left side backwards: 20 m along the road, 12 m beside it (render space: x is the road).
    let at = space::to_render([12.0, 0.0, 20.0]);
    racer.reset.trail.record(Crumb { position: at, heading: std::f32::consts::PI });
    car.role = Role::Racer(Box::new(racer));
    car.driver = Driver::new(ControllerKind::Pid, false);
    car.sim.configure_racer();
    car.sim.body_mut().set_orientation(glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
    car.step_delta = 0.125;
    for _ in 0..33 {
        car.check_racer_reset((&net, &index, lines), &ground);
    }
    let landed = Vec3::from(space::to_physics(car.current.position));
    let nose = Vec3::from(space::to_physics(car.current.rotation * Vec3::X));
    (landed, nose)
}
