//! The curvature number the driver limits its speed with.
//! Spec: `docs/specs/ai-road-nav-trail.md` (§6), `docs/provenance/ai-road-nav-curvature.md`.

use glam::{Vec2, Vec3};

use super::{Cookie, Occlusion, cross, xz};

/// Each cookie's curvature is clamped to this (1/m) before averaging.
const CURVATURE_CLAMP: f32 = 0.01;

/// The larger of the road term (absolute signed trapezoidal mean from `from` on) and the
/// apex term (an occluded view of the corridor), in 1/m.
pub fn trail_curvature(
    cookies: &[Cookie],
    from: usize,
    car: Vec3,
    occlusion: &Occlusion,
    cursor: Vec3,
    own_speed_along: f32,
) -> f32 {
    road_term(cookies, from).max(apex_term(cookies, car, occlusion, cursor, own_speed_along))
}

fn road_term(cookies: &[Cookie], from: usize) -> f32 {
    let usable = cookies.get(from..).unwrap_or(&[]);
    if usable.len() < 2 {
        return 0.0;
    }
    let (mut sum, mut length) = (0.0, 0.0);
    for pair in usable.windows(2) {
        let previous = pair[0].curvature.clamp(-CURVATURE_CLAMP, CURVATURE_CLAMP);
        let current = pair[1].curvature.clamp(-CURVATURE_CLAMP, CURVATURE_CLAMP);
        sum += (previous + current) * 0.5 * pair[1].length;
        length += pair[1].length;
    }
    match length > 0.0 {
        true => (sum / length).abs(),
        false => 0.0,
    }
}

fn apex_term(cookies: &[Cookie], car: Vec3, occlusion: &Occlusion, cursor: Vec3, own_speed_along: f32) -> f32 {
    if cookies.len() <= 2 || !occlusion.occluded() || occlusion.from_behind {
        return 0.0;
    }
    let car2 = xz(car);
    let to_target = xz(occlusion.position) - car2;
    let distance = to_target.length();
    if distance <= 1.0 {
        return 0.0;
    }
    let apex = xz(occlusion.apex);
    let Some(index) = super::punch::closest_cookie_ahead(cookies, apex) else {
        return 0.0;
    };
    let width = cookies[index].width().abs().max(distance);
    let (a, b) = (to_target / distance, (xz(cursor) - apex).try_normalize().unwrap_or(Vec2::Y));
    let mut sina = cross(a, b).clamp(-1.0, 1.0).asin().abs();
    if a.dot(b) < 0.0 {
        sina = std::f32::consts::PI - sina;
    }
    let mut value = (sina * sina.min(std::f32::consts::FRAC_PI_2).sin()).clamp(0.0, std::f32::consts::PI) / width;
    if occlusion.avoidable != 0 {
        if own_speed_along <= 1e-6 {
            return 0.0;
        }
        let ratio = ((own_speed_along - occlusion.trail_speed) / own_speed_along).clamp(0.0, 1.0);
        value *= ratio * ratio;
    }
    value
}
