//! Road distance to the far side of the racer's horizontal look-ahead circle.
//! See `docs/specs/ai-driver-speed-skill.md` section 1.
use glam::{Vec3, Vec3Swizzles};

/// A newly acquired road gets the full look-ahead even when the car slides across it.
pub(super) fn recovery(velocity: Vec3) -> f32 {
    super::look_ahead(velocity.length())
}

pub(super) fn advance(offset: Vec3, tangent: Vec3, radius: f32) -> Option<f32> {
    let dir = tangent.try_normalize()?.xz();
    let delta = offset.xz();
    let a = dir.length_squared();
    let b = delta.dot(dir);
    let c = delta.length_squared() - radius * radius;
    let discriminant = b * b - a * c;
    if 2.0 * a <= 1e-5 || discriminant < 0.0 {
        return None;
    }
    let distance = (discriminant.sqrt() - b) / a;
    (distance > 0.0).then_some(distance)
}

/// Only triggers less than sixty degrees from the car's nose can influence the nitrous decision.
pub(super) fn nearest_trap(traps: &[Vec3], car: Vec3, heading: Vec3, slope: f32) -> Option<f32> {
    if traps.is_empty() {
        return None;
    }
    let forward = heading * (1.0 - slope * slope).max(0.0).sqrt() + Vec3::Y * slope;
    traps
        .iter()
        .filter_map(|&position| {
            let offset = position - car;
            let distance = offset.length();
            (forward.dot(offset) > 0.5 * distance).then_some(distance)
        })
        .min_by(f32::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_uses_speed_in_a_slide_and_in_reverse() {
        for velocity in [Vec3::X * 40.0, -Vec3::Z * 40.0, Vec3::new(24.0, 0.0, 32.0)] {
            assert_eq!(recovery(velocity), 58.0);
        }
    }

    #[test]
    fn only_a_trap_ahead_of_the_car_is_considered() {
        let traps = [Vec3::NEG_Z, Vec3::X, Vec3::Z * 5.0, Vec3::Z * 4.0];
        assert_eq!(nearest_trap(&traps, Vec3::ZERO, Vec3::Z, 0.0), Some(4.0));
        assert_eq!(nearest_trap(&traps[..2], Vec3::ZERO, Vec3::Z, 0.0), None);
        assert_eq!(nearest_trap(&[Vec3::Y], Vec3::ZERO, Vec3::Z, 0.5), None);
        assert_eq!(nearest_trap(&[Vec3::Y], Vec3::ZERO, Vec3::Z, 0.6), Some(1.0));
    }

    #[test]
    fn cursor_waits_beyond_the_circle_then_travels_the_remaining_road_distance() {
        assert_eq!(advance(Vec3::X * 60.0, Vec3::X, 30.0), None);
        assert_eq!(advance(Vec3::X * 30.0, Vec3::X, 30.0), None);
        assert_eq!(advance(Vec3::X * 27.0, Vec3::X, 30.0), Some(3.0));
    }

    #[test]
    fn vertical_displacement_is_ignored_but_the_road_grade_changes_distance() {
        let start = Vec3::new(1.0, 100.0, 3.0);
        let travel = advance(start, Vec3::new(4.0, 3.0, 0.0), 5.0).unwrap();
        assert!((travel - 3.75).abs() < 1e-5);
    }

    #[test]
    fn past_the_cursor_uses_the_far_intersection_and_a_miss_stays_put() {
        assert_eq!(advance(Vec3::NEG_Z * 36.0, Vec3::Z, 30.0), Some(66.0));
        assert_eq!(advance(Vec3::X * 4.0, Vec3::Z, 3.0), None);
        assert_eq!(advance(Vec3::ZERO, Vec3::Y, 20.0), None);
        assert_eq!(advance(Vec3::ZERO, Vec3::ZERO, 20.0), None);
    }
}
