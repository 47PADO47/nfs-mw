use super::state::WetRoad;
use crate::settings::RoadReflections;

fn run(road: &mut WetRoad, fps: u32, seconds: u32, raining: bool) {
    for _ in 0..fps * seconds {
        road.step(1.0 / fps as f32, raining);
    }
}

#[test]
fn a_wet_road_variant_soaks_dries_and_scales_the_levels_and_the_games_own_changes_nothing() {
    use blackbox_modding::content::WetRoadProfile;
    use std::sync::Arc;
    let mut own = WetRoad::default();
    run(&mut own, 60, 4, true);
    let mut same = WetRoad::default();
    same.set_profile(Some(Arc::new(WetRoadProfile::default())));
    run(&mut same, 60, 4, true);
    assert_eq!((own.amount(), own.water()), (same.amount(), same.water()), "factors of 1 are the game's own road");
    let mut quick = WetRoad::default();
    quick.set_profile(Some(Arc::new(WetRoadProfile { soak: 2.0, ..Default::default() })));
    run(&mut quick, 60, 4, true);
    assert!(quick.amount() > own.amount(), "a faster soak wets it more in the same time");
    let mut film = WetRoad::default();
    film.set_profile(Some(Arc::new(WetRoadProfile { film: 2.0, pooling: 3.0, ..Default::default() })));
    run(&mut film, 60, 4, true);
    assert!(film.amount() > own.amount() && film.amount() <= 1.0, "the film level is scaled and kept to 0..1");
    assert!(film.water().pooling >= own.water().pooling && film.water().pooling <= 1.0);
    let (mut slow, mut dries) = (own, WetRoad::default());
    slow.set_profile(Some(Arc::new(WetRoadProfile { dry: 0.25, ..Default::default() })));
    run(&mut dries, 60, 4, true);
    run(&mut slow, 60, 4, false);
    run(&mut dries, 60, 4, false);
    assert!(slow.amount() > dries.amount(), "a slower drying keeps more of the wet");
}

#[test]
fn wet_and_dry_history_matches_elapsed_time_at_high_fps() {
    let mut reference = WetRoad::default();
    run(&mut reference, 60, 10, true);
    let expected_wet = reference.amount();
    run(&mut reference, 60, 4, false);
    let expected_damp = reference.amount();
    for fps in [30, 60, 144, 360] {
        let mut road = WetRoad::default();
        run(&mut road, fps, 10, true);
        assert!((road.amount() - expected_wet).abs() < 0.0001, "{fps} FPS onset");
        run(&mut road, fps, 4, false);
        assert!((road.amount() - expected_damp).abs() < 0.0001, "{fps} FPS drying");
        assert!(road.eligible(), "dry weather can retain dampness");
        run(&mut road, fps, 12, false);
        assert_eq!(road.amount(), 0.0);
        assert!(!road.eligible());
    }
}

#[test]
fn wetness_override_and_quality_never_replace_rain_history() {
    let mut road = WetRoad::default();
    run(&mut road, 60, 2, true);
    let history = road.wetness;
    for dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        road.step(dt, false);
    }
    assert_eq!(road.wetness, history);
    road.override_amount = Some(1.0);
    road.quality = RoadReflections::Off;
    assert!(!road.eligible());
    assert_eq!(road.contribution(), 0.0);
    road.quality = RoadReflections::Vehicles;
    assert!(road.eligible());
    assert_eq!(road.contribution(), 1.0);
    assert_eq!(road.wetness, history);
    road.override_amount = None;
    assert_eq!(road.amount(), history);
}

#[test]
fn pooled_water_drains_before_dampness_and_pause_holds_both() {
    let mut road = WetRoad::default();
    run(&mut road, 60, 60, true);
    let wet = road.water();
    assert!(wet.pooling > 0.9);
    road.step(0.0, false);
    assert_eq!(wet, road.water());
    run(&mut road, 60, 4, false);
    let after = road.water();
    assert!(after.pooling > 0.1 && after.pooling < wet.pooling);
    assert!(after.dampness > 0.1);
    assert!(after.pooling < after.dampness);
    assert_eq!(after.rain, 0.0);
    let mut fast = WetRoad::default();
    run(&mut fast, 360, 60, true);
    run(&mut fast, 360, 4, false);
    assert!((after.pooling - fast.water().pooling).abs() < 0.002);
    road.override_amount = Some(0.0);
    assert_eq!(road.water().pooling, 0.0);
    road.override_amount = Some(1.0);
    assert_eq!(road.water().pooling, 1.0);
    road.override_amount = None;
    assert_eq!(road.water(), after);
}

#[test]
fn drainage_leaves_pools_after_rain_then_clears_them() {
    let mut wet = WetRoad::default();
    wet.drainage = true;
    wet.override_amount = None;
    run(&mut wet, 60, 80, true);
    run(&mut wet, 60, 15, false);
    let surface = wet.water();
    assert!(surface.pooling > 0.55 && surface.dampness < surface.pooling);
    assert_eq!(surface.rain, 0.0);
    run(&mut wet, 60, 210, false);
    assert_eq!((wet.amount(), wet.water().pooling), (0.0, 0.0));
}
