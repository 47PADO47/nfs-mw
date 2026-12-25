//! A chase that a race script calls off (`docs/specs/story-flow.md` section 2.4).

use blackbox_pursuit::EndReason;

use super::*;
use crate::audio::WorldEvent;
use crate::scenes::world::props::PropWorld;

fn chase() -> TrafficWorld {
    let mut world = TrafficWorld::new(straight_road(180.0));
    let mut renderer = free_roam::renderer();
    for index in 0..2 {
        free_roam::patrol(&mut world, &mut renderer, Vec3::new(2.0, 0.0, -10.0 - index as f32 * 20.0));
    }
    world.player_position = Some(Vec3::ZERO);
    start_with_patrols(&mut world, 1, vec![wave()], player());
    world
}

#[test]
fn a_called_off_chase_ends_and_its_cops_drive_away() {
    let mut world = chase();
    assert!(world.is_pursuing());
    let cops = world.cars.iter().filter(|car| car.is_cop()).count();
    world.bail_pursuit();
    assert!(!world.is_pursuing());
    assert_eq!(world.end_reason(), EndReason::None, "neither busted nor escaped");
    assert_eq!(world.cars.iter().filter(|car| car.is_cop()).count(), cops, "the cars stay on the road");
    assert!(world.cars.iter().filter(|car| car.is_cop()).all(AiCar::is_fleeing));
}

#[test]
fn the_radio_hears_of_a_called_off_chase_for_one_frame() {
    let mut world = chase();
    world.bail_pursuit();
    assert!(world.pursuit_feed().is_none());
    let feed = world.radio_feed().expect("the radio still reads the chase");
    assert!(feed.speech.events.all().any(|event| *event == WorldEvent::ForcedBailout));
    world.step(focus(), &floor(), &mut PropWorld::default(), &SurfaceTable::default());
    assert!(world.radio_feed().is_none());
}

#[test]
fn nothing_happens_without_a_chase() {
    let mut world = TrafficWorld::new(straight_road(180.0));
    world.bail_pursuit();
    assert!(world.radio_feed().is_none());
}
