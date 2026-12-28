//! Ambient traffic in a race: the race's roads, the flush, the attempt order and the idle vehicles, without game data.
//! Spec: `docs/specs/traffic-race-population.md`.

use blackbox_race::Gate;
use blackbox_roads::Goal;

use super::free_roam::{patrol, renderer};
use super::*;
use crate::scenes::world::ai::manager::Rule;
use crate::scenes::world::ai::population_stats::Rejection;
use crate::scenes::world::ai::{Pattern, Patterns};
use crate::settings::TrafficPolicy;

/// Where the two segments of the road meet, z in metres. Cars appear past it, 300 to 400 m ahead of the player.
const JOIN: f32 = 50.0;
const SPAWN_TIME: f32 = 4.0;

/// The straight road of the wave tests, 2 km long, in two segments.
fn two_segments() -> RoadNetwork {
    let mut net = straight_road(1000.0);
    let end = net.nodes[1].position;
    net.nodes[1].position = Vec3::new(0.0, 0.0, JOIN);
    net.nodes[1].segments = vec![0, 1];
    net.nodes.push(RoadNode { position: end, profile: 0, segments: vec![1] });
    net.segments[0].length = 1000.0 + JOIN;
    let second = RoadSegment { nodes: [1, 2], length: 1000.0 - JOIN, ..net.segments[0].clone() };
    net.segments.push(second);
    net
}

fn far_back() -> Focus {
    let body = Body { position: Vec3::new(0.0, 0.0, -200.0), forward: Vec2::Y, ..focus().body.unwrap() };
    Focus { position: [-200.0, 0.0], body: Some(body), ..focus() }
}

/// Two car types that are always ready, with the budget and the policy of the original.
fn world() -> TrafficWorld {
    let mut world = TrafficWorld::new(two_segments());
    let names = ["cara", "carb"];
    for name in names {
        world.add_model(cop_model(&mut renderer(), name, player()).model);
    }
    let rules = names.map(|name| Rule { name: name.into(), rate: 0.01, max_instances: 0, percent: 0 });
    let pattern =
        Pattern { name: "default".into(), cruise: Cruise::default(), spawn_time: SPAWN_TIME, rules: rules.to_vec() };
    world.set_patterns(Patterns::new(vec![pattern], Box::new(|_| None)));
    world.configure(20, 0);
    world
}

fn manage(world: &mut TrafficWorld, seconds: f32) {
    let (collision, surfaces) = (floor(), SurfaceTable::default());
    for _ in 0..(seconds / FRAME) as usize {
        world.manage(FRAME, far_back(), &collision, &surfaces);
    }
}

/// Keeps the traffic on the road of a race that ends at `finish` (z).
fn race_to(world: &mut TrafficWorld, finish: f32) {
    let start = Goal { position: Vec3::new(0.0, 0.0, -900.0), forward: Vec3::Z };
    let gate = Gate::new(Vec3::new(0.0, 0.0, finish), Vec3::Z, Vec3::Y, [2.0, 40.0, 10.0]);
    let route = world.build_race_route(start, &[gate], &[]);
    assert!(!route.steps.is_empty(), "the fixture's race has a road");
    world.set_race_roads(Some(&route), []);
}

fn refused(world: &TrafficWorld, reason: Rejection) -> u64 {
    world.population_stats.rejected[reason as usize]
}

#[test]
fn traffic_race_population_a_race_takes_cars_on_its_own_roads_only() {
    let mut world = world();
    race_to(&mut world, -300.0);
    manage(&mut world, 30.0);
    assert!(world.cars.is_empty(), "the cars would stand on the segment the race does not use");
    assert!(refused(&world, Rejection::Route) > 0);
    world.set_race_roads(None, []);
    manage(&mut world, 10.0);
    assert!(!world.cars.is_empty(), "after the race every road takes cars again");
}

#[test]
fn traffic_race_population_the_road_past_the_finish_belongs_to_the_race() {
    let mut world = world();
    race_to(&mut world, JOIN - 60.0);
    assert!(world.on_race_roads(0) && world.on_race_roads(1), "the next segment begins 60 m past the finish");
    manage(&mut world, 30.0);
    assert!(!world.cars.is_empty());
    race_to(&mut world, JOIN - 140.0);
    assert!(!world.on_race_roads(1), "140 m past it is too far");
}

#[test]
fn traffic_race_population_a_shortcut_belongs_to_the_race_and_a_missing_route_bars_nothing() {
    let mut world = world();
    race_to(&mut world, -300.0);
    assert!(!world.on_race_roads(1));
    let start = Goal { position: Vec3::new(0.0, 0.0, -900.0), forward: Vec3::Z };
    let gate = Gate::new(Vec3::new(0.0, 0.0, -300.0), Vec3::Z, Vec3::Y, [2.0, 40.0, 10.0]);
    let route = world.build_race_route(start, &[gate], &[]);
    let shortcut = blackbox_roads::LegPath { segments: vec![1], from_t: 0.0, goal: (1, 1.0) };
    world.set_race_roads(Some(&route), [&shortcut]);
    assert!(world.on_race_roads(1));
    world.set_race_roads(Some(&Default::default()), []);
    assert!(world.on_race_roads(0) && world.on_race_roads(1), "a route with no road found bars no road");
}

#[test]
fn traffic_race_population_patrols_are_not_bound_to_the_race_roads() {
    let mut world = world();
    world.add_cop_model(cop_model(&mut renderer(), "copx", player()));
    race_to(&mut world, -300.0);
    let found = (0..2000).any(|_| {
        world.find_site(true, far_back(), &floor()).is_some_and(|site| site.position().z > JOIN) // the other segment
    });
    assert!(found);
    assert_eq!(refused(&world, Rejection::Route), 0);
}

#[test]
fn traffic_race_population_a_flush_takes_the_traffic_and_leaves_the_police() {
    let mut world = world();
    manage(&mut world, 20.0);
    assert!(!world.cars.is_empty());
    patrol(&mut world, &mut renderer(), Vec3::new(2.0, 0.0, -100.0));
    world.instances.park("cara", 1, 20);
    world.flush_traffic();
    assert_eq!(world.cars.len(), 1);
    assert!(world.cars[0].is_patrol());
    assert_eq!(world.instances.idle(), 0, "the idle cars go too");
    assert!(world.timers.started(), "the types keep waiting, from a new head start");
}

#[test]
fn traffic_race_population_a_flush_before_the_first_pattern_still_lets_it_start() {
    let mut world = world();
    world.flush_traffic();
    assert!(!world.timers.started());
    manage(&mut world, 10.0);
    assert!(!world.cars.is_empty());
}

#[test]
fn traffic_race_population_makes_one_new_car_every_four_seconds() {
    let mut world = world();
    manage(&mut world, SPAWN_TIME - 0.2);
    assert!(world.cars.is_empty(), "the first one waits too");
    assert!(refused(&world, Rejection::Instance) > 0);
    for second in 5..=24 {
        manage(&mut world, 1.0);
        assert!(world.cars.len() <= second / 4, "{} cars after {second} s", world.cars.len());
    }
    assert!(world.cars.len() >= 2);
}

#[test]
fn traffic_race_population_an_idle_car_returns_without_the_wait() {
    let mut world = world();
    world.instances.park("cara", 1, 20);
    manage(&mut world, 2.0);
    assert_eq!(world.cars.len(), 1);
    assert_eq!(world.cars[0].name, "cara");
    assert_eq!(world.instances.idle(), 0);
}

#[test]
fn traffic_race_population_the_custom_presets_keep_their_own_pace() {
    let filled = TrafficPolicy { common_fill: true, common_rate_percent: 150, ..Default::default() };
    for (budget, policy) in [(20, filled), (40, TrafficPolicy::default())] {
        let mut world = world();
        world.configure(budget, 0);
        world.set_policy(policy);
        manage(&mut world, 2.0);
        assert!(!world.cars.is_empty(), "budget {budget}, {policy:?}");
    }
}

#[test]
fn traffic_race_population_a_failed_probe_does_not_pass_the_turn_to_the_next_type() {
    for attempts in 1..=4 {
        let mut world = world();
        manage(&mut world, 1.0);
        assert!(world.cars.is_empty());
        // A choice was made and refused for want of a vehicle: whose turn it is now must survive failed probes.
        let turn = world.timers.clone();
        race_to(&mut world, -300.0);
        let missed = refused(&world, Rejection::Instance);
        for _ in 0..attempts {
            manage(&mut world, FRAME * 1.5);
        }
        assert_eq!(refused(&world, Rejection::Instance), missed, "no type was chosen");
        assert_eq!(world.timers.cursor(), turn.cursor(), "after {attempts} failed probe(s)");
    }
}

#[test]
fn traffic_race_population_probes_while_no_type_is_ready() {
    let mut world = world();
    let rule = Rule { name: "cara".into(), rate: 0.0, max_instances: 0, percent: 0 };
    let pattern =
        Pattern { name: "default".into(), cruise: Cruise::default(), spawn_time: SPAWN_TIME, rules: vec![rule] };
    world.set_patterns(Patterns::new(vec![pattern], Box::new(|_| None)));
    manage(&mut world, 1.0);
    assert!(world.cars.is_empty());
    assert!(world.population_stats.attempts > 0);
    assert_eq!(refused(&world, Rejection::Instance), 0);
}
