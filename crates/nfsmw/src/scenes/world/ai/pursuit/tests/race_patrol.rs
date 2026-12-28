//! Patrols while a race runs: the rows of the race's table, and the one patrol a chase keeps while an opponent races
//! (`docs/specs/ai-pursuit-cops.md` section 2, `docs/specs/ai-pursuit-context.md` "Patrols in a race").

use super::free_roam::renderer;
use super::traffic_race_budget::race;
use super::*;
use crate::scenes::world::ai::PatrolPlan;
use crate::settings::TrafficPolicy;

/// A row that wants `patrol_cars` patrols of type `name`.
fn row(name: &str, patrol_cars: u32) -> HeatRow {
    HeatRow { cops: vec![CopRecord { name: name.into(), count: 1, chance: 100 }], patrol_cars, ..wave() }
}

/// Gives the world the cop model `copx` and patrols that follow `rows`.
fn with_patrols(mut world: TrafficWorld, rows: Vec<HeatRow>) -> TrafficWorld {
    world.add_cop_model(cop_model(&mut renderer(), "copx", player()));
    let mut plan = PatrolPlan::new(vec!["copx".into()], 50.0, 71.0);
    plan.levels = rows;
    world.set_patrol(plan);
    world.configure(20, 5);
    world
}

/// Runs the manager long enough for every wanted patrol to be placed, with the spawn band over the floor.
fn manage(world: &mut TrafficWorld) {
    let body = Body { position: -Vec3::Z * 200.0, ..focus().body.unwrap() };
    let focus = Focus { position: [-200.0, 0.0], body: Some(body), ..focus() };
    let (collision, surfaces) = (floor(), SurfaceTable::default());
    for _ in 0..1000 {
        world.manage(0.1, focus, &collision, &surfaces);
    }
}

fn patrols(world: &TrafficWorld) -> usize {
    world.cars.iter().filter(|car| car.is_patrol()).count()
}

#[test]
fn a_chase_in_a_race_with_an_opponent_keeps_one_patrol() {
    let mut world = with_patrols(race(20, TrafficPolicy::default()), vec![row("copx", 3)]);
    assert_eq!(world.patrols_wanted(), 3, "the row's count before the chase");
    world.start_pursuit(1, vec![wave()], player());
    assert_eq!(world.patrols_wanted(), 1);
    manage(&mut world);
    assert_eq!(patrols(&world), 1, "one patrol, whatever the row asks for");
}

#[test]
fn a_chase_with_no_opponent_wants_no_patrol() {
    let mut world = with_patrols(TrafficWorld::new(straight_road(1000.0)), vec![row("copx", 3)]);
    world.start_pursuit(1, vec![wave()], player());
    assert_eq!(world.patrols_wanted(), 0);
    manage(&mut world);
    assert_eq!(patrols(&world), 0);
}

#[test]
fn the_patrols_follow_the_rows_they_are_given() {
    let mut world = with_patrols(TrafficWorld::new(straight_road(1000.0)), vec![row("copx", 1)]);
    manage(&mut world);
    assert_eq!(patrols(&world), 1);
    // The race's table: two patrols at this level.
    world.set_patrol_levels(vec![row("copx", 2)]);
    manage(&mut world);
    assert_eq!(patrols(&world), 2);
    // A row with another car asks for its model and places none of the old type meanwhile.
    world.set_patrol_levels(vec![row("copy", 3)]);
    world.take_model_requests();
    manage(&mut world);
    assert_eq!(patrols(&world), 2);
    assert!(world.take_model_requests().contains(&ModelRequest::Patrol("copy".into())));
}
