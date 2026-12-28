use super::*;

const STEP: f32 = 1.0 / 60.0;

fn sight(mark: Vec3, seen: bool) -> Sight {
    Sight { pose: Mat4::from_translation(Vec3::new(0.0, 0.0, 30.0)), mark, seen, leaving: false }
}

/// Where the beam meets the ground.
fn pool(light: &LocalLight) -> Vec3 {
    let (at, direction) = (Vec3::from_array(light.position), Vec3::from_array(light.direction));
    at - direction * (at.z / direction.z)
}

/// Runs `seconds` with the mark and sight from `at`, and returns the last light.
fn run(lamp: &mut Searchlight, clock: &mut f32, seconds: f32, at: impl Fn(f32) -> Sight) -> Option<LocalLight> {
    let mut last = None;
    for i in 0..(seconds / STEP) as u32 {
        *clock += STEP;
        last = lamp.update(Some(at(i as f32 * STEP)), *clock, 1.0);
    }
    last
}

#[test]
fn it_swings_onto_the_car_and_stays_on_it_at_speed() {
    let (mut lamp, mut clock) = (Searchlight::default(), 0.0);
    let first = run(&mut lamp, &mut clock, 0.1, |_| sight(Vec3::new(40.0, 0.0, 0.0), true)).unwrap();
    assert!(pool(&first).distance(Vec3::new(40.0, 0.0, 0.0)) > 10.0, "the beam starts short of the car");
    // 80 m/s, with the helicopter keeping up.
    let car = |t: f32| Vec3::new(40.0 + 80.0 * t, 0.0, 0.0);
    let chase =
        |t: f32| Sight { pose: Mat4::from_translation(car(t) + Vec3::new(-30.0, 5.0, 25.0)), ..sight(car(t), true) };
    let light = run(&mut lamp, &mut clock, 4.0, chase).unwrap();
    assert!(light.valid() && light.casts_shadow);
    assert!(pool(&light).distance(car(4.0 - STEP)) < 2.0, "{:?}", pool(&light));
}

#[test]
fn it_searches_around_the_last_known_place_and_never_the_hidden_car() {
    let (mut lamp, mut clock) = (Searchlight::default(), 0.0);
    let last_seen = Vec3::new(30.0, 0.0, 0.0);
    run(&mut lamp, &mut clock, 3.0, |_| sight(last_seen, true));
    let mut furthest = 0.0f32;
    let mut previous = None::<Vec3>;
    for _ in 0..900 {
        clock += STEP;
        let light = lamp.update(Some(sight(last_seen, false)), clock, 1.0).unwrap();
        let at = pool(&light);
        furthest = furthest.max(at.distance(last_seen));
        assert!(previous.is_none_or(|p| p.distance(at) < 1.0), "the pool glides");
        previous = Some(at);
    }
    assert!((8.0..30.0).contains(&furthest), "{furthest}");
}

#[test]
fn day_a_lost_helicopter_and_a_level_beam_give_no_light() {
    let (mut lamp, mut clock) = (Searchlight::default(), 0.0);
    let car = Vec3::new(20.0, 0.0, 0.0);
    assert!(run(&mut lamp, &mut clock, 1.0, |_| sight(car, true)).is_some());
    assert!(lamp.lens().is_some());
    assert!(lamp.update(Some(sight(car, true)), clock, 0.0).is_none(), "by day");
    assert!(lamp.lens().is_none());
    run(&mut lamp, &mut clock, 1.0, |_| sight(car, true));
    assert!(lamp.update(None, clock, 1.0).is_none(), "no helicopter");
    assert!(run(&mut lamp, &mut clock, 3.0, |_| sight(Vec3::new(60.0, 0.0, 40.0), true)).is_none(), "above the lamp");
}

#[test]
fn it_goes_out_when_the_helicopter_leaves_and_stands_still_with_the_clock() {
    let (mut lamp, mut clock) = (Searchlight::default(), 0.0);
    let car = Vec3::new(20.0, 0.0, 0.0);
    let held = run(&mut lamp, &mut clock, 2.0, |_| sight(car, true)).unwrap();
    let paused = lamp.update(Some(sight(car, true)), clock, 1.0).unwrap();
    assert_eq!(held.direction, paused.direction);
    let leaving = |_| Sight { leaving: true, ..sight(car, true) };
    assert!(run(&mut lamp, &mut clock, 0.5, leaving).is_some_and(|l| l.color[0] < held.color[0]));
    assert!(run(&mut lamp, &mut clock, 2.0, leaving).is_none());
}

#[test]
fn the_pool_keeps_its_size_and_brightness_over_the_usual_heights() {
    let lit = |distance: f32| {
        let reach = 1.0 - (distance / RANGE).powi(2);
        power(distance) * reach * reach / (1.0 + 0.04 * distance * distance)
    };
    assert!((lit(20.0) - lit(50.0)).abs() < 0.01);
    assert!(lit(100.0) < lit(50.0));
}

#[test]
fn a_roof_over_the_car_takes_the_light_but_not_the_lens() {
    let (mut lamp, mut clock) = (Searchlight::default(), 0.0);
    let car = Vec3::new(20.0, 0.0, 0.0);
    assert!(run(&mut lamp, &mut clock, 2.0, |_| sight(car, true)).is_some());
    lamp.cover(true);
    assert!(run(&mut lamp, &mut clock, 0.1, |_| sight(car, true)).is_some(), "it fades, it does not snap");
    assert!(run(&mut lamp, &mut clock, 0.3, |_| sight(car, true)).is_none());
    assert!(lamp.lens().is_some());
    lamp.cover(false);
    assert!(run(&mut lamp, &mut clock, 0.5, |_| sight(car, true)).is_some());
}
