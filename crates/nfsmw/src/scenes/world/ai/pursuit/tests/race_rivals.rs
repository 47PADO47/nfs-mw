use super::free_roam::{patrol, renderer};
use super::traffic_race_budget::race;
use super::*;
use crate::scenes::world::ai::PursuitContext;

fn field(heat: f32) -> TrafficWorld {
    let mut world = race(20, Default::default());
    let mut context = PursuitContext { racing: true, race_heat_active: true, ..Default::default() };
    context.event_heat.force_heat = heat;
    world.police.set_pursuit_context(context);
    world.release_racers();
    world.race_opponents([1, 2].into_iter());
    let at = world.cars[1].physics_position();
    patrol(&mut world, &mut renderer(), at - Vec3::Z * 5.0);
    world.player_position = Some(at + Vec3::Z * 500.0);
    world
}

#[test]
fn only_the_patrol_whose_task_ran_can_request_the_rival() {
    let mut world = field(4.0);
    let at = world.cars[1].physics_position();
    patrol(&mut world, &mut renderer(), at - Vec3::Z * 15.0);
    world.update_sight(0.25, &|_, _| panic!("the shared clock cannot spot an opponent"));
    assert!(world.rival.target().is_none());
    world.cars[4].queue_sight_task();
    world.update_sight(1.0 / 60.0, &|_, _| None);
    assert!(world.cars[3].is_patrol());
    assert!(world.cars[4].rival_unit);
}

#[test]
fn one_visible_opponent_can_be_busted_without_a_player_pursuit() {
    let mut world = field(4.0);
    world.step(focus(), &floor(), &mut Default::default(), &SurfaceTable::default());
    world.update_sight(1.0 / 60.0, &|_, _| None);
    assert!(world.cars[3].rival_unit);
    assert!(!world.is_pursuing());
    assert!(world.nearest_matched_cop_position(world.cars[1].physics_position()).is_none());
    for _ in 0..600 {
        world.update_sight(1.0 / 60.0, &|_, _| None);
    }
    assert!(world.opponent_busted(1));
    assert!(!world.opponent_busted(2));
    assert_eq!(world.cops_destroyed(), 0);
    world.clear_racers();
    assert!(!world.opponent_busted(1));
}

#[test]
fn slow_rival_needs_a_trigger_and_a_seen_speeding_player_has_priority() {
    let mut world = field(1.0);
    world.cars[3].queue_sight_task();
    world.update_sight(0.25, &|_, _| None);
    assert!(world.cars[3].is_patrol());
    world.rival.traffic_hit(1);
    world.player_position = Some(world.cars[1].physics_position());
    world.player_speed = 40.0;
    world.cars[3].queue_sight_task();
    world.update_sight(0.25, &|_, _| None);
    assert!(world.cars[3].is_patrol());
    world.player_speed = 0.0;
    world.cars[3].queue_sight_task();
    world.update_sight(0.25, &|_, _| None);
    assert!(world.cars[3].rival_unit);
}

#[test]
fn rival_cops_do_not_fill_the_player_wave_or_pay_the_player() {
    let mut world = field(5.0);
    world.start_pursuit(1, vec![wave()], player());
    world.cars[3].queue_sight_task();
    world.update_sight(0.25, &|_, _| None);
    assert!(world.cars[3].rival_unit);
    assert_eq!(world.cars.iter().filter(|c| c.is_cop()).count(), 0);
    assert!(world.cars[3].destroy_by_breaker());
    world.step(focus(), &floor(), &mut Default::default(), &SurfaceTable::default());
    assert_eq!(world.cops_destroyed(), 0);
}

#[test]
fn finishing_releases_the_unit_in_place() {
    let mut world = field(4.0);
    world.cars[3].queue_sight_task();
    world.update_sight(0.25, &|_, _| None);
    assert!(world.cars[3].rival_unit);
    let at = world.cars[3].physics_position();
    world.race_opponents(std::iter::empty());
    assert!(world.cars[3].is_patrol());
    assert!(!world.cars[3].emergency_lights());
    assert_eq!(world.cars[3].physics_position(), at);
}

#[test]
fn scripted_bail_dismisses_rival_units_with_or_without_a_player_chase() {
    for player_chased in [false, true] {
        let mut world = field(4.0);
        if player_chased {
            world.start_pursuit(1, vec![wave()], player());
        }
        world.cars[3].queue_sight_task();
        world.update_sight(0.25, &|_, _| None);
        assert!(world.cars[3].rival_unit);
        let at = world.cars[3].physics_position();
        world.bail_pursuit();
        world.suppress_new_cops(true);
        assert!(!world.is_pursuing());
        assert_eq!(world.radio_feed().is_some(), player_chased);
        assert!(world.rival.target().is_none());
        assert!(world.rival.has_opponents());
        assert!(!world.cars[3].rival_unit);
        assert!(world.cars[3].is_fleeing());
        assert_eq!(world.cars[3].physics_position(), at);
        assert!(!world.cars[3].emergency_lights());
        assert!(!world.cars[3].is_pursuing_on_map());
        for _ in 0..360 {
            world.update_sight(1.0 / 60.0, &|_, _| None);
        }
        assert!(!world.opponent_busted(1));
    }
}

#[test]
fn an_opponent_chase_has_a_siren_before_the_player_is_chased() {
    use blackbox_pursuit::siren::State;
    let mut world = field(1.0);
    let sound = |world: &mut TrafficWorld| world.siren_frame(0.1).unwrap().sources[0].state;
    for _ in 0..44 {
        assert_eq!(sound(&mut world), State::Off);
    }
    world.rival.traffic_hit(1);
    world.cars[3].queue_sight_task();
    world.update_sight(0.25, &|_, _| None);
    assert!(world.cars[3].rival_unit && !world.is_pursuing());
    assert_eq!(sound(&mut world), State::Yelp);
    for _ in 0..18 {
        sound(&mut world);
    }
    assert_eq!(sound(&mut world), State::Wail);
    world.bail_pursuit();
    assert_eq!(sound(&mut world), State::Off);
}
