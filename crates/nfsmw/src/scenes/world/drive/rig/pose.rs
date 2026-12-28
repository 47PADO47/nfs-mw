//! Where the car stands in one frame.
use glam::{Mat4, Quat, Vec3};
use nfsmw_data::car::WheelPose;

/// Where the car is and how its wheels sit, in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarPose {
    /// The car model's origin in the world (render space: x forward, y left, z up).
    pub position: Vec3,
    /// The car model's frame in the world.
    pub rotation: Quat,
    /// The wheels in the model's order: front left, front right, rear right, rear left.
    pub wheels: [WheelPose; 4],
}

impl CarPose {
    /// Between two physics steps, `t` of the way from `self` to `next`. A standing car keeps its exact placement, which
    /// interpolation would round differently every frame.
    pub fn lerp(&self, next: &CarPose, t: f32) -> CarPose {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let standing = self.position == next.position && self.rotation == next.rotation;
        let (position, rotation) = match standing {
            true => (next.position, next.rotation),
            false => (self.position.lerp(next.position, t), self.rotation.slerp(next.rotation, t)),
        };
        CarPose {
            position,
            rotation,
            wheels: std::array::from_fn(|i| {
                let (a, b) = (self.wheels[i], next.wheels[i]);
                let spin = super::super::sim::roll_between(a.spin, b.spin, t);
                WheelPose { steer: mix(a.steer, b.steer), spin, travel: mix(a.travel, b.travel) }
            }),
        }
    }

    pub fn transform(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rotation, self.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f32, yaw: f32) -> CarPose {
        CarPose {
            position: Vec3::new(x, 0.0, 0.0),
            rotation: Quat::from_rotation_z(yaw),
            wheels: [WheelPose { steer: x, spin: x * 0.02, travel: 0.0 }; 4],
        }
    }

    #[test]
    fn interpolates_position_rotation_and_wheels() {
        let mid = pose(0.0, 0.0).lerp(&pose(10.0, 1.0), 0.5);
        assert!((mid.position.x - 5.0).abs() < 1e-5);
        assert!((mid.rotation.to_euler(glam::EulerRot::ZYX).0 - 0.5).abs() < 1e-5);
        assert!((mid.wheels[2].steer - 5.0).abs() < 1e-5 && (mid.wheels[3].spin - 0.1).abs() < 1e-5);
    }

    #[test]
    fn transform_moves_the_model() {
        let p = pose(3.0, std::f32::consts::FRAC_PI_2);
        let moved = p.transform().transform_point3(Vec3::X);
        assert!((moved - Vec3::new(3.0, 1.0, 0.0)).length() < 1e-5);
    }

    #[test]
    fn a_standing_car_keeps_the_same_bits_between_steps() {
        let still = CarPose { position: Vec3::new(152.3742, 2779.167, 189.12517), ..pose(0.0, 0.7) };
        for step in 0..100 {
            assert_eq!(still.lerp(&still, step as f32 * 0.01), still);
        }
    }
}
