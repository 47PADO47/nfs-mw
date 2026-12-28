//! Vertical motion of an opening racer after both axles drop clear of a downhill lip.
//! The animation owns the heading and planar position. See docs/specs/nis-handoffs.md.
use blackbox_vehicle::VehicleSpec;
use blackbox_vehicle::math::inch_to_m;
use blackbox_vehicle::rigid_body::box_inertia;
use blackbox_vehicle::suspension::{Side, SpringInput, spring_force};
use glam::{Quat, Vec2, Vec3};

use super::car_world::heading_of;
use super::cars::CarSpot;
use super::flight::{DROOP, FALL};

/// A road sample at each tread, expressed as the height of the model origin
/// that would put that wheel on the road with the body level.
fn surface(spot: CarSpot, travel: [f32; 4], treads: [Vec3; 4], scale: f32) -> [f32; 4] {
    std::array::from_fn(|i| {
        spot.position.z + (spot.rotation * (treads[i] + Vec3::Z * (travel[i] * scale))).z - treads[i].z
    })
}

#[derive(Debug)]
pub(super) struct Landing {
    /// Height and the vertical components of the forward and left axes.
    at: Vec3,
    velocity: Vec3,
    previous: (CarSpot, [f32; 4]),
    compression: [f32; 4],
    settled: f32,
}

impl Landing {
    pub(super) fn new(at: Vec3, velocity: Vec3, road: CarSpot, travel: [f32; 4]) -> Self {
        Self { at, velocity, previous: (road, travel), compression: [0.0; 4], settled: 0.0 }
    }

    pub(super) fn contacts(&self) -> [bool; 4] {
        self.compression.map(|c| c > 0.0)
    }

    /// The contact step is bounded even when the display advances by more than one physics tick.
    /// Return control to the normal road fit once all four corners have taken the weight.
    pub(super) fn step(
        &mut self,
        spot: &mut CarSpot,
        travel: &mut [f32; 4],
        (treads, scale): ([Vec3; 4], f32),
        moved: Vec2,
        dt: f32,
        spec: &VehicleSpec,
    ) -> Option<bool> {
        let start = surface(self.previous.0, self.previous.1, treads, scale);
        let end = surface(*spot, *travel, treads, scale);
        self.previous = (*spot, *travel);
        let yaw = Quat::from_rotation_z(heading_of(spot.rotation));
        let axles = [0, 1].map(|i| spec.chassis.axle(i, 0.0));
        let inertia = box_inertia(spec.mass, spec.dimension) * spec.tensor_scale;
        if !(spec.mass > 0.0 && inertia.min_element() > 0.0 && axles.iter().all(|a| a.spring > 0.0 && a.travel > 0.0)) {
            return None;
        }
        let bias = spec.chassis.front_weight_bias * 0.01;
        let arm = [(1.0 - bias) * spec.chassis.wheel_base, -bias * spec.chassis.wheel_base];
        // Compression at the fitted ride height. Invert the progressive spring law.
        let sag = [0, 1].map(|i| {
            let load = [bias, 1.0 - bias][i] * spec.mass * FALL * 0.5;
            let linear = load / axles[i].spring;
            2.0 * linear / (1.0 + (1.0 + 4.0 * axles[i].progression * linear).sqrt())
        });
        let side_speed = moved.dot((yaw * Vec3::Y).truncate()) / dt.max(f32::EPSILON);
        // A rolling tyre takes up lateral motion over a compression stroke.
        // Shorten that stroke as slip approaches the last family of the tyre
        // force curve (12 degrees), where sliding friction limits the impulse.
        let period = std::f32::consts::TAU * (spec.mass / (2.0 * (axles[0].spring + axles[1].spring))).sqrt();
        let forward = moved.dot((yaw * Vec3::X).truncate()).abs();
        let slip = moved.dot((yaw * Vec3::Y).truncate()).abs().atan2(forward);
        let stroke = 0.25 * period * (1.0 - slip / 12.0_f32.to_radians()).max(0.0);
        let steps = (dt * 120.0).round().clamp(1.0, 12.0) as usize;
        let step = dt / steps as f32;
        for n in 1..=steps {
            if step <= 0.0 {
                break;
            }
            self.at += self.velocity * step;
            self.at.x -= 0.5 * FALL * step * step;
            let old = self.compression;
            let mut force = Vec3::ZERO;
            let mut lift: f32 = 0.0;
            for (i, p) in treads.iter().enumerate() {
                let axle = i / 2;
                let a = &axles[axle];
                let ground = start[i] + (end[i] - start[i]) * (n as f32 / steps as f32);
                let raw = ground + sag[axle] - self.at.dot(Vec3::new(1.0, p.x, p.y));
                let compression = raw.clamp(0.0, a.travel);
                self.compression[i] = compression;
                lift = lift.max(raw - a.travel);
                if compression <= 0.0 {
                    continue;
                }
                // Rear wheel order in the mesh is right, left.
                let [left, right] = [[0, 1], [3, 2]][axle];
                let support = spring_force(
                    a,
                    &SpringInput {
                        c_old: old[i],
                        c_new: compression,
                        c_left_old: old[left],
                        c_right_old: old[right],
                        side: if i == left { Side::Left } else { Side::Right },
                        dt: step,
                        mass: spec.mass,
                        blowout: spec.chassis.shock_blowout,
                    },
                );
                let grip = support * spec.tires.dynamic_grip[axle].max(0.0);
                let lateral = (-side_speed * spec.mass * 0.25 / stroke.max(step)).clamp(-grip, grip);
                force += Vec3::new(
                    support,
                    support * arm[axle],
                    support * p.y + lateral * inch_to_m(spec.chassis.roll_center),
                );
            }
            self.at.x += lift;
            self.velocity += (force / Vec3::new(spec.mass, inertia.x, inertia.z) - Vec3::X * FALL) * step;
            if self.compression.iter().all(|c| *c > 0.0) {
                self.settled += step;
            } else {
                self.settled = 0.0;
            }
        }
        let blend = (self.settled / period).min(1.0);
        if blend >= 1.0 || !self.at.is_finite() || (self.at.x - spot.position.z).abs() > super::flight::DECK {
            return None;
        }
        let pitch = self.at.y.clamp(-0.5, 0.5).asin();
        let roll = (self.at.z / pitch.cos()).clamp(-0.5, 0.5).asin();
        let pose = yaw * Quat::from_rotation_y(-pitch) * Quat::from_rotation_x(roll);
        spot.position.z = self.at.x + (spot.position.z - self.at.x) * blend;
        spot.rotation = pose.slerp(spot.rotation, blend);
        let up = (spot.rotation * Vec3::Z).z;
        for (i, p) in treads.iter().enumerate() {
            let gap = end[i] + p.z - (spot.position.z + (spot.rotation * *p).z);
            travel[i] = (gap / (scale * up)).clamp(-DROOP, 0.25);
        }
        Some(self.compression.iter().all(|c| *c == 0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREADS: [Vec3; 4] = [
        Vec3::new(1.35, 0.8, 0.0),
        Vec3::new(1.35, -0.8, 0.0),
        Vec3::new(-1.35, -0.8, 0.0),
        Vec3::new(-1.35, 0.8, 0.0),
    ];

    fn road() -> CarSpot {
        CarSpot { position: Vec3::ZERO, rotation: Quat::IDENTITY }
    }

    #[test]
    fn slowing_the_channel_midair_cannot_speed_up_the_pitch_or_copy_the_bank_below() {
        let spec = VehicleSpec::example();
        for hz in [30, 60, 120, 144] {
            let dt = 1.0 / hz as f32;
            let mut landing = Landing::new(Vec3::new(1.8, -0.03, 0.0), Vec3::new(-1.0, -0.4, 0.0), road(), [0.0; 4]);
            for i in 1..=hz / 4 {
                let speed = if i < hz / 8 { 50.0 } else { 25.0 };
                let delta = Vec2::X * speed * dt;
                let mut spot = CarSpot { position: Vec3::X * i as f32, rotation: Quat::from_rotation_x(0.06) };
                let mut travel = [0.0; 4];
                assert_eq!(landing.step(&mut spot, &mut travel, (TREADS, 1.0), delta, dt, &spec), Some(true));
                let elapsed = i as f32 * dt;
                assert!(((spot.rotation * Vec3::X).z + 0.03 + 0.4 * elapsed).abs() < 1e-4);
                assert!((spot.rotation * Vec3::Y).z.abs() < 1e-4);
                assert_eq!(spot.position.truncate(), Vec2::X * i as f32);
                assert_eq!(landing.contacts(), [false; 4]);
            }
        }
    }

    #[test]
    fn the_first_loaded_corner_can_roll_the_body_before_the_other_wheels_touch() {
        let spec = VehicleSpec::example();
        let mut landing = Landing::new(Vec3::new(0.21, -0.1, -0.075), Vec3::new(-3.0, 0.0, 0.0), road(), [0.0; 4]);
        let mut spot = road();
        let mut travel = [0.0; 4];
        let dt = 1.0 / 120.0;
        assert_eq!(landing.step(&mut spot, &mut travel, (TREADS, 1.0), Vec2::X * 0.4, dt, &spec), Some(false));
        assert_eq!(landing.contacts(), [true, false, false, false]);
        assert!(landing.velocity.y > 0.0 && landing.velocity.z > 0.0);
        let held = landing.at;
        let mut spot = road();
        landing.step(&mut spot, &mut [0.0; 4], (TREADS, 1.0), Vec2::ZERO, 0.0, &spec);
        assert_eq!(landing.at, held);
        for _ in 0..240 {
            let mut spot = road();
            if landing.step(&mut spot, &mut [0.0; 4], (TREADS, 1.0), Vec2::X * 0.4, dt, &spec).is_none() {
                return;
            }
            assert!(spot.position.is_finite() && spot.rotation.is_finite());
        }
        panic!("the suspension should have returned to ordinary road support");
    }
}
