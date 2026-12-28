//! The opponents of a race in the traffic budget, and the traffic left behind by a move to another place, without game
//! data. Spec: `docs/specs/traffic-race-driving.md` sections 1 and 4.

use super::free_roam::{patrol, renderer};
use super::*;
use crate::scenes::world::ai::RacerSpawn;
use crate::scenes::world::road::Spawn;
use crate::settings::TrafficPolicy;

const RACERS: usize = 3;

/// A road with the player and a grid of racers on it.
pub(super) fn race(budget: usize, policy: TrafficPolicy) -> TrafficWorld {
    let mut world = TrafficWorld::new(straight_road(1000.0));
    world.add_model(cop_model(&mut renderer(), "racecar", player()).model);
    world.configure(budget, 0);
    world.set_policy(policy);
    for id in 0..RACERS {
        let spec = RacerSpawn {
            id,
            model: "racecar".into(),
            physics: None,
            spawn: Spawn { position: space::to_render([2.0, 0.0, -150.0 + 20.0 * id as f32]), heading: 0.0 },
            ai: Default::default(),
            player: player(),
            player_nitrous: Default::default(),
            bias: [1.0; 3],
            base_skill: 1.0,
            speed: 0.0,
            held: true,
            person: None,
        };
        assert!(world.spawn_racer(&spec, &floor(), &SurfaceTable::default()));
    }
    world
}

#[test]
fn traffic_race_population_the_opponents_take_places_in_the_original_budget() {
    let world = race(20, TrafficPolicy::default());
    let police = world.population_slots(focus());
    assert_eq!(world.traffic_slots(focus()), police + RACERS);
    assert!(world.other_slots(focus()) >= RACERS, "the types' shares leave them out");
}

#[test]
fn traffic_race_population_a_chosen_number_of_cars_is_not_cut_by_the_opponents() {
    let filled = TrafficPolicy { common_fill: true, common_rate_percent: 150, ..Default::default() };
    for (budget, policy) in [(8, TrafficPolicy::default()), (40, TrafficPolicy::default()), (20, filled)] {
        let world = race(budget, policy);
        assert_eq!(world.traffic_slots(focus()), world.population_slots(focus()), "budget {budget}");
    }
}

#[test]
fn traffic_race_population_a_move_to_another_place_takes_the_traffic_and_leaves_the_police() {
    let mut world = race(20, TrafficPolicy::default());
    patrol(&mut world, &mut renderer(), Vec3::new(2.0, 0.0, 100.0));
    world.instances.park("cara", 1, 20);
    world.leave_area();
    assert_eq!(world.instances.idle(), 0);
    assert_eq!(world.cars.iter().filter(|car| car.is_racer()).count(), RACERS);
    assert!(world.cars.iter().any(|car| car.is_patrol()));
}
