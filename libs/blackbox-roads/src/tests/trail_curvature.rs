//! Trail speed curvature: mirrored apex angles and signed, length-weighted road bends.

use glam::{Vec2, Vec3};

use crate::{Cookie, Occlusion, trail_curvature};

fn cookie(z: f32, curvature: f32, length: f32) -> Cookie {
    let mut cookie = Cookie::new(Vec3::Z * z, Vec2::new(-2.0, z), Vec2::new(2.0, z), curvature, 0);
    cookie.length = length;
    cookie
}

fn view(current: Cookie) -> Occlusion {
    Occlusion {
        current,
        current_index: 0,
        out_of_bounds: 0.0,
        road: 0,
        avoidable: 0,
        from_behind: false,
        apex: Vec3::Z * 40.0,
        apex_width: 4.0,
        position: Vec3::Z * 50.0,
        trail_speed: 0.0,
        closing_speed: 0.0,
    }
}

#[test]
fn trail_curvature_mirrored_obtuse_apex_angles_have_the_same_speed_limit() {
    let cookies = [cookie(0.0, 0.0, 0.0), cookie(30.0, 0.0, 30.0), cookie(60.0, 0.0, 30.0)];
    let mut occlusion = view(cookies[0]);
    occlusion.road = 1;
    let angle = 140.0_f32.to_radians();
    let expected = angle / 50.0;
    for side in [-1.0, 1.0] {
        let direction = Vec3::new(side * angle.sin(), 0.0, angle.cos());
        let cursor = occlusion.apex + direction * 100.0;
        let actual = trail_curvature(&cookies, 0, Vec3::ZERO, &occlusion, cursor, 30.0);
        assert!(
            (actual - expected).abs() < 1e-6,
            "mirrored side {side}: expected unsigned obtuse curvature {expected}, got {actual}"
        );
    }
}

#[test]
fn trail_curvature_s_bends_average_adjacent_signed_samples_before_taking_absolute_value() {
    let cookies = [cookie(0.0, 0.02, 0.0), cookie(10.0, -0.02, 10.0), cookie(40.0, 0.004, 30.0)];
    let occlusion = view(cookies[0]);
    // Clamp to [0.01, -0.01, 0.004], then use adjacent signed averages and the later sample's length.
    // The first pair cancels; the second contributes -0.003 * 30 m. Take abs after dividing by 40 m.
    let expected = 0.00225;
    let actual = trail_curvature(&cookies, 0, Vec3::ZERO, &occlusion, Vec3::Z * 60.0, 30.0);
    assert!(
        (actual - expected).abs() < 1e-7,
        "signed trapezoidal curvature must preserve cancellation and length weights: {actual}"
    );
}

#[test]
fn a_moving_blocker_uses_the_uncut_road_width_and_velocity_toward_the_aim() {
    let mut cookies = [cookie(0.0, 0.0, 0.0), cookie(2.0, 0.0, 2.0), cookie(6.0, 0.0, 4.0)];
    cookies[2].set_offsets(-5.0, 5.0);
    let mut o = view(cookies[0]);
    o.avoidable = 1;
    o.apex = Vec3::Z * 3.0;
    o.apex_width = 1.0;
    o.position = Vec3::Z * 4.0;
    o.trail_speed = 10.0;
    let cursor = o.apex + Vec3::X * 8.0;
    let value = |o: &Occlusion, speed| trail_curvature(&cookies, 0, Vec3::ZERO, o, cursor, speed);
    assert!((value(&o, 20.0) - std::f32::consts::FRAC_PI_2 / 10.0 * 0.25).abs() < 1e-6);
    assert_eq!(value(&o, -12.0), 0.0);
    assert_eq!(value(&o, 8.0), 0.0);
    o.apex = Vec3::Z * 7.0;
    assert_eq!(value(&o, 20.0), 0.0, "an apex outside the recorded road has no forward crossing");
}
