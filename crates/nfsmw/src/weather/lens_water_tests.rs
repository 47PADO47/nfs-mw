use super::*;

const STEP: f32 = 1.0 / 60.0;

fn air(rain: f32) -> LensAir {
    LensAir { rain, ..Default::default() }
}

fn after(water: &mut LensWater, seconds: f32, air: LensAir) {
    for _ in 0..(seconds / STEP) as usize {
        water.step(STEP, air);
    }
}

/// The share of the picture under water.
fn covered(water: &LensWater, only: impl Fn(&LensDrop) -> bool) -> f32 {
    let area = |drop: &LensDrop| std::f32::consts::PI * drop.radius().powi(2);
    water.drops().iter().filter(|drop| only(drop)).map(area).sum::<f32>() / water.aspect()
}

#[test]
fn a_storm_wets_the_lens_more_than_light_rain_and_neither_hides_the_road() {
    let mean = |rain: f32| {
        let mut water = LensWater::default();
        after(&mut water, 10.0, air(rain));
        let (mut count, mut all, mut middle) = (0, 0.0, 0.0f32);
        for _ in 0..40 {
            after(&mut water, 1.0, air(rain));
            count += water.drops().len();
            all += covered(&water, |_| true);
            middle = middle
                .max(covered(&water, |d| (d.at.x / water.aspect() - 0.5).abs() < 0.2 && (d.at.y - 0.55).abs() < 0.25));
        }
        (count / 40, all / 40.0, middle)
    };
    let (light, storm) = (mean(0.3), mean(1.0));
    assert!((8..45).contains(&light.0) && storm.0 > light.0 * 2 && storm.0 < MOST, "{light:?} {storm:?}");
    assert!(storm.1 < 0.01 && storm.2 < 0.002, "{storm:?}");
}

#[test]
fn large_drops_run_down_and_leave_a_trail_of_beads() {
    let mut water = LensWater::default();
    water.add(Vec2::new(0.4, 0.2), HOLD * 1.4, 1.0);
    after(&mut water, 1.5, air(0.0));
    let lowest = water.drops().iter().map(|d| d.at.y).fold(0.0, f32::max);
    assert!(lowest > 0.25 && water.drops().len() > 2, "{lowest} {}", water.drops().len());
    let mut small = LensWater::default();
    small.add(Vec2::new(0.4, 0.2), HOLD * 0.5, 1.0);
    after(&mut small, 0.5, air(0.0));
    assert_eq!(small.drops()[0].at, Vec2::new(0.4, 0.2));
}

#[test]
fn speed_blows_water_outwards_and_a_turn_aside() {
    let run = |x: f32, air: LensAir| {
        let mut water = LensWater::default();
        water.add(Vec2::new(x, 0.3), HOLD * 1.4, 1.0);
        after(&mut water, 0.8, air);
        water.drops()[0].at.x - x
    };
    let fast = LensAir { speed: 65.0, ..Default::default() };
    assert!(run(0.3, fast) < -0.03 && run(1.5, fast) > 0.03);
    let turn = LensAir { aside: 10.0, ..Default::default() };
    assert!(run(0.3, turn) > run(0.3, LensAir::default()) + 0.02);
}

#[test]
fn drops_that_touch_become_one() {
    let mut water = LensWater::default();
    water.add(Vec2::new(0.4, 0.2), HOLD * 1.2, 1.0);
    water.add(Vec2::new(0.4, 0.2 + HOLD), HOLD * 0.5, 1.0);
    water.step(STEP, air(0.0));
    water.step(STEP, air(0.0));
    assert_eq!(water.drops().len(), 1);
    assert!(water.drops()[0].radius > HOLD * 1.2);
}

#[test]
fn the_lens_dries_within_seconds_without_rain() {
    let mut water = LensWater::default();
    water.soak(air(1.0));
    assert!(water.drops().len() > 25, "wet at once: {}", water.drops().len());
    after(&mut water, 4.5, air(0.0));
    assert!(water.drops().is_empty(), "{}", water.drops().len());
}

#[test]
fn the_same_rain_makes_the_same_drops() {
    let run = || {
        let mut water = LensWater::default();
        after(&mut water, 12.0, LensAir { rain: 1.0, spray: 0.5, speed: 50.0, aside: 3.0 });
        water.drops
    };
    assert_eq!(run(), run());
}
