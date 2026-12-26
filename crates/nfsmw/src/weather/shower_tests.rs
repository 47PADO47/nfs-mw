use super::*;
use glam::Vec2;

const PIXEL: f32 = 0.0007;
const STEP: f32 = 1.0 / 60.0;

fn streaks(shower: &Shower, camera: Vec3, shelters: &[&TrackZone]) -> Vec<Streak> {
    let mut out = Vec::new();
    shower.streaks(camera, PIXEL, shelters, |streak| out.push(streak));
    out
}

fn drops(shower: &Shower, camera: Vec3) -> Vec<Streak> {
    let mut all = streaks(shower, camera, &[]);
    all.retain(|streak| matches!(streak.kind, Kind::Drop(_)));
    all
}

/// From its lower end to its upper one.
fn axis(streak: &Streak) -> Vec3 {
    streak.corners[3] - streak.corners[0]
}

/// The rain after `seconds` at `speed`.
fn driven(speed: Vec3, wind: Vec3, seconds: f32) -> Shower {
    let mut shower = Shower::default();
    for _ in 0..(seconds / STEP) as usize {
        shower.update(STEP, speed * STEP, 1.0, wind);
    }
    shower
}

/// How far the average streak leans from upright, degrees.
fn lean(shower: &Shower) -> f32 {
    let all = drops(shower, Vec3::ZERO);
    let sum: Vec3 = all.iter().map(|streak| axis(streak).normalize()).sum();
    sum.angle_between(Vec3::Z).to_degrees()
}

#[test]
fn light_rain_is_many_fine_drops_and_a_storm_far_more_and_longer_ones() {
    let mut shower = Shower::default();
    let mut of = |amount| {
        shower.update(STEP, Vec3::ZERO, amount, Vec3::ZERO);
        let all = drops(&shower, Vec3::ZERO);
        let length = all.iter().map(|streak| axis(streak).length()).sum::<f32>() / all.len().max(1) as f32;
        (all.len(), length)
    };
    assert_eq!(of(0.0).0, 0);
    let (light, storm) = (of(0.3), of(1.0));
    assert!(light.0 > 2000 && storm.0 > light.0 * 3 / 2, "{light:?} {storm:?}");
    assert!(storm.1 > light.1 * 1.3, "{light:?} {storm:?}");
}

#[test]
fn rain_falls_upright_leans_with_speed_and_never_lies_down() {
    let ahead = |speed| lean(&driven(Vec3::X * speed, Vec3::ZERO, 3.0));
    let [still, slow, fast, fastest] = [0.0, 8.0, 28.0, 100.0].map(ahead);
    assert!(
        still < 1.0 && slow > still + 20.0 && fast > slow + 8.0 && fastest > fast,
        "{still} {slow} {fast} {fastest}"
    );
    assert!(fastest < 68.0, "{fastest}");
    let blown = driven(Vec3::ZERO, Vec3::Y * 6.0, 1.0);
    assert!(drops(&blown, Vec3::ZERO).iter().all(|streak| axis(streak).y < 0.0 && axis(streak).z > 0.0));
}

#[test]
fn a_streak_points_the_way_its_drop_goes_across_the_picture() {
    let (speed, wind) = (Vec3::X * 50.0, Vec3::Y * 3.0);
    let mut shower = driven(speed, wind, 3.0);
    let camera = Vec3::new(-4356.0, 1440.0, 62.0);
    let before = drops(&shower, camera);
    shower.update(STEP, speed * STEP, 1.0, wind);
    let after = drops(&shower, camera + speed * STEP);
    let mut same = 0;
    for a in before.iter().step_by(7) {
        let Some(b) = after.iter().find(|b| a.kind == b.kind) else { continue };
        let went = (b.middle - speed * STEP) - a.middle;
        if went.length() < 1.0 {
            assert!(went.normalize().dot(-axis(a).normalize()) > 0.99, "{went} {}", axis(a));
            same += 1;
        }
    }
    assert!(same > 500, "{same}");
}

#[test]
fn every_streak_is_a_long_line_in_the_picture_and_none_a_dash_or_a_dot() {
    // The width of a pixel at half of 4K, where an upscaler would draw them.
    const COARSE: f32 = 0.00125;
    for (speed, amount) in [(0.0, 0.2), (0.0, 1.0), (16.0, 1.0), (55.0, 1.0)] {
        let mut shower = driven(Vec3::X * speed, Vec3::ZERO, 3.0);
        shower.update(STEP, Vec3::X * speed * STEP, amount, Vec3::ZERO);
        let mut seen = 0;
        shower.streaks(Vec3::ZERO, COARSE, &[], |streak| {
            if streak.opacity < 0.05 || !matches!(streak.kind, Kind::Drop(_)) {
                return;
            }
            let across = axis(&streak).cross(streak.middle.normalize()).length();
            let width = streak.corners[0].distance(streak.corners[1]);
            assert!(across > width * 3.0, "{speed} m/s, {} m away: {across} by {width}", streak.middle.length());
            assert!(across / streak.middle.length() > COARSE * 6.0);
            seen += 1;
        });
        assert!(seen > 200, "{speed} {amount}: {seen}");
    }
}

#[test]
fn a_turn_leaves_only_the_streaks_that_its_blur_cannot_make_flakes_of() {
    let shortest = |shower: &Shower| {
        let all = drops(shower, Vec3::ZERO).into_iter().filter(|streak| streak.opacity > 0.05);
        all.map(|streak| axis(&streak).length() / streak.middle.length()).fold(f32::MAX, f32::min)
    };
    let mut shower = driven(Vec3::ZERO, Vec3::ZERO, 0.1);
    let still = shortest(&shower);
    for _ in 0..60 {
        shower.turn(STEP, 0.6 * STEP);
    }
    let turning = shortest(&shower);
    assert!(turning > still * 2.0 && turning < 1.0, "{still} {turning}");
}

#[test]
fn a_cut_or_a_look_back_does_not_disturb_the_rain() {
    let mut shower = driven(Vec3::X * 40.0, Vec3::ZERO, 3.0);
    let before = lean(&shower);
    for jump in [Vec3::X * -11.0, Vec3::new(900.0, -400.0, 30.0)] {
        shower.update(STEP, jump, 1.0, Vec3::ZERO);
        assert!((lean(&shower) - before).abs() < 2.0);
    }
    let longest = drops(&shower, Vec3::ZERO).iter().map(|s| axis(s).length()).fold(0.0, f32::max);
    assert!(longest < 1.6, "{longest}");
}

#[test]
fn sheets_stand_in_the_distance_and_thicken_in_a_storm() {
    let mut shower = Shower::default();
    let mut of = |amount| {
        shower.update(STEP, Vec3::ZERO, amount, Vec3::ZERO);
        let mut all = streaks(&shower, Vec3::ZERO, &[]);
        all.retain(|streak| matches!(streak.kind, Kind::Sheet { .. }));
        assert!(all.iter().all(|sheet| sheet.middle.truncate().length() > 14.0));
        all.iter().map(|sheet| sheet.opacity).sum::<f32>()
    };
    let (light, storm) = (of(0.3), of(1.0));
    assert!(light > 0.5 && storm > light * 2.5, "{light} {storm}");
}

#[test]
fn no_rain_falls_under_a_roof_but_it_does_above_and_beside_it() {
    let zone = TrackZone {
        kind: 3,
        position: Vec2::ZERO,
        direction: Vec2::X,
        elevation: 3.0,
        visit_info: 0,
        data: [0; 4],
        bbox_min: Vec2::splat(-10.0),
        bbox_max: Vec2::splat(10.0),
        polygon: vec![Vec2::splat(-10.0), Vec2::new(10.0, -10.0), Vec2::splat(10.0), Vec2::new(-10.0, 10.0)],
    };
    let shower = driven(Vec3::ZERO, Vec3::ZERO, 0.1);
    let all = streaks(&shower, Vec3::ZERO, &[&zone]);
    let inside = |s: &&Streak| s.middle.truncate().abs().max_element() < 10.0;
    assert!(all.iter().filter(inside).all(|s| s.middle.z > 3.0));
    assert!(all.iter().filter(inside).count() > 10 && all.iter().any(|s| !inside(&s)));
}

#[test]
fn a_sheet_blurs_beside_a_fast_car_and_in_a_turn_but_not_before_a_standing_one() {
    let blur = |shower: &Shower| {
        let all = streaks(shower, Vec3::ZERO, &[]);
        let blurs = all.iter().filter_map(|streak| match streak.kind {
            Kind::Sheet { blur, .. } => Some(blur),
            Kind::Drop(_) => None,
        });
        blurs.fold([1.0_f32, 0.0_f32], |[low, high], blur| [low.min(blur), high.max(blur)])
    };
    let mut shower = driven(Vec3::ZERO, Vec3::ZERO, 0.1);
    assert_eq!(blur(&shower), [0.0; 2]);
    let [ahead, beside] = blur(&driven(Vec3::X * 50.0, Vec3::ZERO, 3.0));
    assert!(ahead < 0.3 && beside == 1.0, "{ahead} {beside}");
    for _ in 0..60 {
        shower.turn(STEP, 0.6 * STEP);
    }
    assert!(blur(&shower)[0] > 0.9);
    let before = shower.turn;
    shower.turn(STEP, std::f32::consts::PI);
    assert!(shower.turn < before, "a look back does not turn the view");
}
