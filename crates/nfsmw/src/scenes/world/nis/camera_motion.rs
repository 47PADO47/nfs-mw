//! Camera key constraints and car response. See nis-events-3.md §4.
use crate::scenes::world::space;
use blackbox_chunk::ice::CameraSample;
use blackbox_collision::CollisionWorld;
use glam::Vec3;

#[derive(Default, Debug)]
pub(super) struct Motion {
    last: Option<(Vec3, f32)>,
    velocity: Option<Vec3>,
    acceleration: Vec3,
    slope: Vec3,
    pub offset: Vec3,
    correction: Vec3,
    wall: f32,
}

impl Motion {
    pub fn eye_offset(&self) -> Vec3 {
        self.offset + self.correction
    }

    pub fn follow(&mut self, at: Vec3, time: f32, enabled: bool) {
        let Some((before, previous)) = self.last.replace((at, time)) else { return };
        let dt = time - previous;
        if dt == 0.0 {
            return;
        }
        let travel = at - before;
        if dt < 0.0 || travel.length_squared() > 25.0 {
            *self = Self { last: Some((at, time)), ..Default::default() };
            return;
        }
        let velocity = travel / dt;
        let old = self.velocity.replace(velocity);
        if !enabled {
            self.acceleration = Vec3::ZERO;
            self.slope = Vec3::ZERO;
            self.offset = Vec3::ZERO;
            return;
        }
        let Some(old) = old else { return };
        // Re-target a one-second Hermite segment, keeping its current slope.
        let u = dt.min(1.0);
        let change = (velocity - old) / dt - self.acceleration;
        self.acceleration += change * (u * u * (3.0 - 2.0 * u)) + self.slope * (u * (1.0 - u).powi(2));
        self.slope = change * (6.0 * u * (1.0 - u)) + self.slope * ((1.0 - u) * (1.0 - 3.0 * u));
        let shift = self.acceleration * Vec3::new(0.05, 0.05, 0.02);
        self.offset = -shift.clamp(Vec3::new(-1.0, -1.0, -0.2), Vec3::ONE);
    }

    pub fn constrain(&mut self, world: &CollisionWorld, eye: Vec3, target: Vec3, sample: &CameraSample) {
        self.correction = Vec3::ZERO;
        if !sample.constrain_world {
            self.wall = 0.0;
            return;
        }
        let at = eye + self.offset;
        let from = target + self.offset;
        let ray = at - from;
        let forward = ray.normalize_or_zero();
        let width = (f32::from(sample.fov) * 360.0 / 65536.0 / 70.0).clamp(1.0, 1.5);
        let spread = Vec3::Z.cross(ray) * (0.44 * width);
        let mut push = 0.0_f32;
        for side in [-spread, spread] {
            let to = at + (ray + side).normalize_or_zero() * 0.9;
            if let Some(hit) = world.camera_ray_cast(space::to_physics(from), space::to_physics(to), |_| false) {
                let point = space::to_render(hit.point);
                let normal = space::to_render(hit.normal);
                let scale = 1.0 + 0.6 * (1.0 - normal.dot(forward).abs());
                push = push.max((to.distance(from) - point.distance(from)) * scale);
            }
        }
        self.wall = (push + self.wall) * 0.5;
        let mut adjusted = at - forward * self.wall.min(ray.length());
        let top = adjusted.z.max(from.z + 0.5);
        if let Some(z) = space::ground_below(world, adjusted.x, adjusted.y, top, top - 20.0) {
            adjusted.z = adjusted.z.max(z + 0.25);
        }
        self.correction = adjusted - at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_lagged_shot_moves_against_acceleration() {
        let mut m = Motion::default();
        for n in 0..40 {
            let t = n as f32 / 60.0;
            m.follow(Vec3::X * (5.0 * t * t), t, n >= 3);
        }
        assert!((-0.6..-0.1).contains(&m.offset.x));
        let offset = m.offset;
        m.follow(m.last.unwrap().0, m.last.unwrap().1, true);
        assert_eq!(m.offset, offset);
        m.follow(Vec3::Y * 200.0, 1.0, true);
        assert_eq!(m.eye_offset(), Vec3::ZERO);
        m.follow(Vec3::Y * 201.0, 1.02, false);
        assert_eq!(m.eye_offset(), Vec3::ZERO);
    }
}
