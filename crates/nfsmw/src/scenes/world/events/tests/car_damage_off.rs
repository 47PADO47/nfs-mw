use super::*;
use crate::scenes::world::car_damage;

#[test]
fn a_hit_with_the_damage_off_keeps_its_effects_and_leaves_the_car_whole() {
    let mut events = engine();
    car_damage::set(false);
    events.hit(hit());
    assert_eq!(ids(&events.tick(0.0)), [100, 104, 105], "the sparks and sounds of the hit stay");
    events.destroy();
    assert!(events.is_destroyed(), "the car is still wrecked");
    car_damage::set(true);
    assert_eq!(*events.source_levels(), [0; 10], "nothing was added while the option was off");
    assert!((0..10).all(|zone| events.panel(zone) == 0 && !events.cracked(zone)));
}

#[test]
fn turning_the_damage_off_hides_what_is_there_and_on_shows_it_again() {
    let mut events = engine();
    events.destroy();
    let (levels, slots) = (*events.source_levels(), events.revealed_slots());
    assert!(!slots.is_empty());
    car_damage::set(false);
    assert_eq!(*events.source_levels(), [0; 10]);
    assert!(events.revealed_slots().is_empty() && !events.cracked(0) && events.broken_lights() == 0);
    car_damage::set(true);
    assert_eq!((*events.source_levels(), events.revealed_slots()), (levels, slots));
    assert_eq!(events.broken_lights(), u32::MAX);
}
