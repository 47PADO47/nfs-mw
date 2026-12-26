//! Visible physical cars share the player's persistent tyre-mark buffer (actor-tyre-marks.md).
use blackbox_collision::CollisionWorld;
use blackbox_scene::Frustum;
use glam::Vec3;

use super::{TrafficWorld, population::sphere_seen};
use crate::scenes::world::effects::TireEffects;
use crate::viewer::camera::Lens;

const MARK_DISTANCE: f32 = 80.0;

fn visible(eye: Vec3, frustum: &Frustum, at: Vec3, radius: f32) -> bool {
    at.distance_squared(eye) <= MARK_DISTANCE * MARK_DISTANCE && sphere_seen(frustum, at, radius)
}

impl TrafficWorld {
    pub(in crate::scenes::world) fn step_tyre_marks(
        &self,
        lens: &Lens,
        collision: &CollisionWorld,
        effects: &mut TireEffects,
    ) {
        let frustum = Frustum::from_view_proj(&lens.view_proj());
        effects.actor_marks(self.cars.iter().filter_map(|car| {
            if !visible(lens.position, &frustum, car.position(), car.bounding_radius()) {
                return None;
            }
            Some((car.key(), car.skid_contacts(collision)?))
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_stop_outside_the_view_or_beyond_eighty_metres() {
        let eye = Vec3::new(100.0, 5.0, 4.0);
        let view = Frustum::from_view_proj(&Lens::look_at(eye, eye + Vec3::Y, 90.0, 0.1, 1.0).view_proj());
        assert!(visible(eye, &view, eye + 80.0 * Vec3::Y, 2.0));
        assert!(!visible(eye, &view, eye + 80.1 * Vec3::Y, 2.0));
        assert!(!visible(eye, &view, eye - 30.0 * Vec3::Y, 2.0));
    }
}
