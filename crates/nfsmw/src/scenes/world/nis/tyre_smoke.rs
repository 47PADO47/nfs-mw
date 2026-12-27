//! The spline controls the treads during an intro, while the car's physics is parked.

use blackbox_vehicle::SMOKE_RANGE;
use glam::Vec3;

use super::cars::{CarSpot, Target};
use crate::scenes::world::{WorldScene, effects::Contact};

#[derive(Clone, Copy)]
struct Slide {
    driven: [bool; 4],
    locked: (bool, bool),
    burnout: f32,
    velocity: Vec3,
    yaw_rate: f32,
    steer: f32,
}

impl Slide {
    fn contacts(self, spot: CarSpot, treads: [Vec3; 4]) -> [Option<Contact>; 4] {
        let normal = spot.rotation * Vec3::Z;
        let local = spot.rotation.inverse() * self.velocity;
        std::array::from_fn(|i| {
            let angle = if i < 2 { self.steer } else { 0.0 };
            let (sin, cos) = angle.sin_cos();
            let rolling = Vec3::new(cos, sin, 0.0);
            let forward = spot.rotation * rolling;
            let velocity = local + self.yaw_rate * Vec3::Z.cross(treads[i]);
            let locked = if i < 2 { self.locked.0 } else { self.locked.1 };
            let longitudinal = match (locked, self.driven[i]) {
                (true, _) => velocity.dot(rolling),
                (false, true) => self.burnout.abs(),
                _ => 0.0,
            };
            let slip = longitudinal.hypot(velocity.dot(Vec3::Z.cross(rolling)));
            let smoke = ((slip - SMOKE_RANGE.0) / (SMOKE_RANGE.1 - SMOKE_RANGE.0)).clamp(0.0, 1.0);
            (smoke > 0.0).then(|| Contact {
                point: spot.position + spot.rotation * treads[i],
                normal,
                forward,
                section: 0,
                skid: 0.0,
                smoke,
                width: 0.24,
                loose: false,
                slide: 0.0,
            })
        })
    }
}

impl WorldScene {
    /// Use the displayed steering and suspension at the end of the step, with motion from the previous pose.
    pub(super) fn nis_tyre_smoke(
        &mut self,
        slot: usize,
        target: Target,
        spot: CarSpot,
        travel: [f32; 4],
        dt: f32,
        (velocity, yaw_rate): (Vec3, f32),
    ) {
        let Some((motion, _)) = self.nis.car_motion(target) else { return };
        let locked = motion.brake_lock;
        if !motion.attached
            || velocity.length() > 120.0
            || (yaw_rate * dt).abs() > std::f32::consts::FRAC_PI_2
            || self.nis.car_memory().is_some_and(|memory| memory.flights.airborne(target))
        {
            return;
        }
        let Some((treads, scale, _)) = self.target_treads(target) else { return };
        let treads = std::array::from_fn(|i| treads[i] + Vec3::Z * (travel[i] * scale));
        let geometry = match target {
            Target::Player => self.players.lead().and_then(|p| Some((p.sim()?.nis_geometry(), p.render_pose()))),
            Target::Traffic(i) | Target::Spawned(i) => {
                self.traffic.as_ref().and_then(|t| t.nis_geometry(i).zip(t.car_render_pose(i)))
            }
        };
        let Some(((_, _, driven), pose)) = geometry else { return };
        let slide = Slide { driven, locked, burnout: motion.burnout, velocity, yaw_rate, steer: pose.wheels[0].steer };
        if let Some(player) = self.players.lead_mut() {
            player.effects.actor_smoke(slot, slide.contacts(spot, treads), velocity, dt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    #[test]
    fn lateral_slip_depends_on_steering_and_the_velocity_at_each_axle() {
        let spot = CarSpot { position: Vec3::ZERO, rotation: Quat::IDENTITY };
        let treads = [Vec3::X, Vec3::X, -Vec3::X, -Vec3::X];
        let mut slide = Slide {
            driven: [false; 4],
            locked: (false, false),
            burnout: 0.0,
            velocity: Vec3::new(10.0, 5.0, 0.0),
            yaw_rate: 0.0,
            steer: 0.5_f32.atan(),
        };
        assert_eq!(slide.contacts(spot, treads).map(|c| c.is_some()), [false, false, true, true]);
        slide.steer = 0.0;
        slide.yaw_rate = 3.0;
        assert_eq!(slide.contacts(spot, treads).map(|c| c.is_some()), [true, true, false, false]);
    }

    #[test]
    fn burnout_follows_driven_axles_in_either_direction_and_lock_needs_motion() {
        let spot = CarSpot {
            position: Vec3::new(1.0, 2.0, 3.0),
            rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        };
        let treads = [Vec3::X, Vec3::X, -Vec3::X, -Vec3::X];
        let mut slide = Slide {
            driven: [false, false, true, true],
            locked: (false, false),
            burnout: -20.0,
            velocity: Vec3::ZERO,
            yaw_rate: 0.0,
            steer: 0.0,
        };
        let contacts = slide.contacts(spot, treads);
        assert!(contacts[0].is_none() && contacts[1].is_none());
        assert_eq!(contacts[2].unwrap().smoke, 1.0);
        assert!(contacts[3].unwrap().point.abs_diff_eq(spot.position - Vec3::Y, 1e-5));
        slide.driven = [true, true, false, false];
        slide.burnout = 30.0;
        assert_eq!(slide.contacts(spot, treads).map(|c| c.is_some()), [true, true, false, false]);
        slide.burnout = 0.0;
        slide.locked = (false, true);
        assert!(slide.contacts(spot, treads).iter().all(Option::is_none));
        slide.velocity = Vec3::Y * 12.0;
        assert_eq!(slide.contacts(spot, treads).map(|c| c.is_some()), [false, false, true, true]);
    }
}
