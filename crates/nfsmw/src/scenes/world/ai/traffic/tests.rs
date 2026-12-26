use blackbox_roads::{Road, RoadNode, RoadProfile, RoadSegment, SplitMix, Zone};
use glam::Vec2;

use super::*;

fn straight_net() -> RoadNetwork {
    let lane = |offset| Zone { kind: zone::TRAFFIC, width: 4.0, offset };
    let node = |z: f32| RoadNode { position: Vec3::new(0.0, 0.0, z), profile: 0, segments: vec![0] };
    RoadNetwork {
        nodes: vec![node(0.0), node(400.0)],
        segments: vec![RoadSegment {
            packed_xz: None,
            nodes: [0, 1],
            length: 400.0,
            road: Some(0),
            flags: 0,
            start_handle: Vec3::ZERO,
            end_handle: Vec3::ZERO,
        }],
        profiles: vec![RoadProfile { middle: 1, zones: vec![lane(2.0), lane(2.0)] }],
        roads: vec![Road { scale: 1.0, speech_id: 0 }],
    }
}

fn car_at(z: f32, speed: f32) -> CarState {
    let body = Body {
        position: Vec3::new(2.0, 0.0, z),
        velocity: Vec3::new(0.0, 0.0, speed),
        forward: Vec2::Y,
        half_width: 0.9,
        half_length: 2.2,
    };
    CarState { body, forward_speed: speed, radius: 2.6, mass: 1680.0, tractor: false }
}

fn lane_nav(net: &RoadNetwork, z_t: f32) -> RoadNav {
    let mut nav = RoadNav::traffic();
    nav.init_in_lane(net, 0, 1, z_t);
    nav.enable_trail(net);
    nav
}

#[test]
fn a_tractor_uses_the_longer_following_distance_without_changing_its_physical_mass() {
    use crate::scenes::world::drive::CarSim;
    use blackbox_vehicle::VehicleSpec;
    use nfsmw_data::car::physics::{CarBounds, CarPhysics, WallSpec};

    let net = straight_net();
    let spec = VehicleSpec { mass: 10_000.0, ..VehicleSpec::example() };
    let bounds = CarBounds { half_dimensions: spec.dimension, pivot: Vec3::ZERO };
    let mut sim = CarSim::new(
        CarPhysics {
            effect_source: 0,
            tire_integration: Default::default(),
            jump_config: Default::default(),
            spec,
            bounds,
            walls: WallSpec::default(),
            geometry: None,
            events: None,
            reactions: None,
            bike: None,
        },
        [0.2; 4],
    );
    sim.configure_ai();
    let physical_mass = sim.body().mass();
    assert_eq!(physical_mass, 10_000.0);
    let street = CarState { mass: physical_mass, ..car_at(40.0, 10.0) };
    let tractor = CarState { tractor: true, ..street };
    assert_eq!(stopping_distance(street.forward_speed, following_mass(&street)), 32.375);
    assert_eq!(stopping_distance(tractor.forward_speed, following_mass(&tractor)), 50.0);
    for car in [street, tractor] {
        let mut nav = lane_nav(&net, 0.1);
        for _ in 0..3 {
            think(&net, &mut nav, &car, [], false, &mut SplitMix(1), &Cruise::default());
        }
        assert_eq!(car.mass, 10_000.0);
        assert_eq!(sim.body().mass(), physical_mass);
    }
}

#[test]
fn the_look_ahead_grows_with_speed() {
    let radius = 2.5;
    assert!((look_ahead(0.0, THINK_PERIOD, radius) - 12.5).abs() < 1e-4);
    // Fast: 30 m, plus a think of travel, plus the radius.
    assert!((look_ahead(25.0, THINK_PERIOD, radius) - (30.0 + 25.0 * THINK_PERIOD + radius)).abs() < 1e-3);
    assert!(look_ahead(12.5, THINK_PERIOD, radius) > look_ahead(5.0, THINK_PERIOD, radius));
}

#[test]
fn traffic_parity_following_table_matches_the_isolated_original_lookup() {
    let vectors = [
        (-10.0, 3.0),
        (0.0, 3.0),
        (1.0, 3.5875),
        (10.0, 8.875),
        (15.0, 11.8125),
        (20.0, 14.75),
        (40.0, 26.5),
        (79.0, 49.412502),
        (80.0, 50.0),
        (100.0, 50.0),
    ];
    for (input, original) in vectors {
        assert!((stopping_distance(input, 1680.0) - original).abs() < 0.00001, "original table at {input}");
    }
}

#[test]
fn a_free_road_means_the_posted_speed_and_the_cursor() {
    let net = straight_net();
    let mut nav = lane_nav(&net, 0.1);
    let car = car_at(40.0, STREET_SPEED);
    let t = think(&net, &mut nav, &car, [], false, &mut SplitMix(1), &Cruise::default());
    assert_eq!(posted_speed(&net, &nav, &Cruise::default()), STREET_SPEED);
    assert_eq!(t.speed, STREET_SPEED);
    assert!(!t.blocked);
    // The cursor was brought up to the look-ahead distance and the car steers at it.
    let ahead = cursor_ahead(&nav, car.body.position);
    assert!(ahead >= look_ahead(STREET_SPEED, THINK_PERIOD, 2.6) - 0.5, "{ahead}");
    assert!(t.target.distance(nav.position) < 1e-3);
}

#[test]
fn a_segment_with_four_traffic_lanes_at_either_end_is_posted_as_a_highway() {
    let mut net = straight_net();
    let lane = |offset| Zone { kind: zone::TRAFFIC, width: 4.0, offset };
    net.profiles.push(RoadProfile { middle: 2, zones: vec![lane(6.0), lane(2.0), lane(2.0), lane(6.0)] });
    let nav = lane_nav(&net, 0.1);
    for (wide, narrow) in [(0, 1), (1, 0)] {
        net.nodes[wide].profile = 1;
        net.nodes[narrow].profile = 0;
        assert_eq!(posted_speed(&net, &nav, &Cruise::default()), HIGHWAY_SPEED, "wide end {wide}");
    }
    net.nodes[1].profile = 0;
    assert_eq!(posted_speed(&net, &nav, &Cruise::default()), STREET_SPEED);
}

#[test]
fn shared_tick_delta_scales_acceleration_cap() {
    let net = straight_net();
    let car = car_at(40.0, 10.0);
    for dt in [THINK_PERIOD, THINK_PERIOD * 0.25, 10.0 / 144.0] {
        let mut nav = lane_nav(&net, 0.1);
        let think =
            think_with_delta(dt, &net, &mut nav, &car, [] as [Body; 0], false, &mut SplitMix(1), &Cruise::default());
        assert!((think.speed - (10.0 + ACCELERATION_CAP * dt)).abs() < 1e-5);
    }
}

#[test]
fn traffic_parity_decisions_use_full_body_speed_instead_of_forward_projection() {
    let net = straight_net();
    // These speed results were also checked by isolated native getter execution.
    for (velocity, native_speed) in [
        (Vec3::new(0.0, 0.0, -10.0), 10.0),
        (Vec3::new(3.0, 4.0, 0.0), 5.0),
        (Vec3::new(12.0, 0.0, 5.0), 13.0),
        (Vec3::new(0.0, 12.0, 5.0), 13.0),
    ] {
        let mut car = car_at(40.0, velocity.z);
        car.body.velocity = velocity;
        let mut nav = lane_nav(&net, 0.1);
        let result = think(&net, &mut nav, &car, [], false, &mut SplitMix(1), &Cruise::default());
        assert!((result.speed - (native_speed + 2.0 * THINK_PERIOD)).abs() < 1e-5, "{velocity:?}");
        let expected_radius = look_ahead(native_speed, THINK_PERIOD, car.radius);
        assert!((result.avoidable_radius - expected_radius).abs() < 1e-5, "{velocity:?}");
        assert!(cursor_ahead(&nav, car.body.position) >= expected_radius - 0.5, "{velocity:?}");
    }
}

#[test]
fn a_standing_car_may_only_ask_for_a_little_more() {
    let net = straight_net();
    let mut nav = lane_nav(&net, 0.1);
    let t = think(&net, &mut nav, &car_at(40.0, 10.0), [], false, &mut SplitMix(1), &Cruise::default());
    assert!((t.speed - (10.0 + ACCELERATION_CAP * THINK_PERIOD)).abs() < 1e-5, "{}", t.speed);
}

#[test]
fn a_stopped_car_stays_stopped_on_a_free_road() {
    // Recorded in the original: a stopped car asks for 0.33 m/s and holds the brake until it is removed.
    let net = straight_net();
    let mut nav = lane_nav(&net, 0.1);
    let t = think(&net, &mut nav, &car_at(40.0, 0.0), [], false, &mut SplitMix(1), &Cruise::default());
    assert!((t.speed - ACCELERATION_CAP * THINK_PERIOD).abs() < 1e-5, "{}", t.speed);
    assert!(t.speed < 0.5, "the pedals brake below 0.5 m/s");
}

#[test]
fn a_dead_end_means_stop() {
    let net = straight_net();
    let mut nav = lane_nav(&net, 0.1);
    nav.advance(&net, 1000.0, Vec3::ZERO, &mut SplitMix(1));
    assert!(nav.dead_end);
    let t = think(&net, &mut nav, &car_at(399.0, 10.0), [], false, &mut SplitMix(1), &Cruise::default());
    assert_eq!(t.speed, 0.0);
}

#[test]
fn a_stopped_car_ahead_slows_the_car_down() {
    let net = straight_net();
    let mut nav = lane_nav(&net, 0.1);
    let me = car_at(40.0, STREET_SPEED);
    let stopped = Body {
        position: Vec3::new(2.0, 0.0, 56.0),
        velocity: Vec3::ZERO,
        forward: Vec2::Y,
        half_width: 0.9,
        half_length: 2.2,
    };
    let mut speeds = Vec::new();
    for _ in 0..3 {
        let t = think(&net, &mut nav, &me, [stopped], false, &mut SplitMix(1), &Cruise::default());
        speeds.push((t.speed, t.blocked));
    }
    let (speed, blocked) = speeds[2];
    assert!(blocked, "{speeds:?}");
    assert!(speed < STREET_SPEED - 5.0, "{speeds:?}");
}

#[test]
fn traffic_parity_patrol_looks_ahead_by_body_speed_during_a_slide() {
    let net = straight_net();
    let mut car = car_at(40.0, 12.0);
    car.body.velocity.x = 9.0;
    let cruise = Cruise::patrol(22.0, 32.0);
    let mut nav = lane_nav(&net, 0.1);
    let result = think(&net, &mut nav, &car, [], false, &mut SplitMix(1), &cruise);
    assert_eq!(result.avoidable_radius, look_ahead(15.0, THINK_PERIOD, car.radius));
}

#[test]
fn a_patrol_cop_cruises_at_its_own_speeds_and_takes_no_acceleration_limit() {
    let net = straight_net();
    let mut nav = lane_nav(&net, 0.1);
    let cruise = Cruise::patrol(22.0, 32.0);
    assert_eq!(posted_speed(&net, &nav, &cruise), 22.0);
    let t = think(&net, &mut nav, &car_at(40.0, 10.0), [], false, &mut SplitMix(1), &cruise);
    assert_eq!(t.speed, 22.0, "no cap of speed plus 2 m/s per second");
    assert!(cruise.lateral_g > Cruise::default().lateral_g, "cops take bends harder");
}

#[test]
fn a_car_that_was_parked_sets_off_and_gets_up_to_speed() {
    let net = straight_net();
    let run = |cruise: Cruise| {
        let mut nav = lane_nav(&net, 0.1);
        let (mut z, mut speed) = (40.0, 0.0);
        for _ in 0..30 {
            speed = think(&net, &mut nav, &car_at(z, speed), [], false, &mut SplitMix(1), &cruise).speed;
            // The pedals read less than this as a stop.
            speed = if speed < 0.5 { 0.0 } else { speed };
            z += speed * THINK_PERIOD;
        }
        speed
    };
    assert_eq!(run(Cruise::default()), 0.0, "ordinary traffic stays where it stopped");
    let parked = run(Cruise { sets_off: true, ..Cruise::default() });
    assert!(parked > 5.0, "{parked}");
}
