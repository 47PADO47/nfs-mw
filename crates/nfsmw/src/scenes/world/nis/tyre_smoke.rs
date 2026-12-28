//! The spline controls the treads during an intro, while the car's physics is parked.

use blackbox_vehicle::{SKID_RANGE, SMOKE_RANGE};
use glam::Vec3;

use super::cars::{CarSpot, Target};
use crate::scenes::world::effects::{Contact, project_slide};
use crate::scenes::world::{WorldScene, space};

/// The first tyre mark id of the scene's cars; the traffic's own keys stay below it.
const MARK_IDS: u32 = 0xFFFF_FF00;

/// The tyre marks of one car in this frame.
pub(super) type Marks = (u32, [Option<Contact>; 4]);

fn ramp(slip: f32, (from, to): (f32, f32)) -> f32 {
    ((slip - from) / (to - from)).clamp(0.0, 1.0)
}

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
            let (skid, smoke) = (ramp(slip, SKID_RANGE), ramp(slip, SMOKE_RANGE));
            (skid > 0.0).then(|| Contact {
                point: spot.position + spot.rotation * treads[i],
                normal,
                forward,
                section: 0,
                skid,
                smoke,
                width: 0.24,
                loose: false,
                slide: 0.0,
            })
        })
    }
}

impl WorldScene {
    /// Use the displayed steering and suspension at the end of the step, with motion from the previous pose. Returns the
    /// marks the tyres leave, for [`WorldScene::nis_tyre_marks`].
    pub(super) fn nis_tyre_smoke(
        &mut self,
        slot: usize,
        target: Target,
        spot: CarSpot,
        travel: [f32; 4],
        dt: f32,
        (velocity, yaw_rate): (Vec3, f32),
    ) -> Option<Marks> {
        let (motion, _) = self.nis.car_motion(target)?;
        let locked = motion.brake_lock;
        if !motion.attached
            || velocity.length() > 120.0
            || (yaw_rate * dt).abs() > std::f32::consts::FRAC_PI_2
            || self.nis.car_memory().is_some_and(|memory| memory.support.flights.airborne(target))
        {
            return None;
        }
        let (treads, scale, _) = self.target_treads(target)?;
        let treads = std::array::from_fn(|i| treads[i] + Vec3::Z * (travel[i] * scale));
        let geometry = match target {
            Target::Player => self.players.lead().and_then(|p| Some((p.sim()?.nis_geometry(), p.render_pose()))),
            Target::Traffic(i) | Target::Spawned(i) => {
                self.traffic.as_ref().and_then(|t| t.nis_geometry(i).zip(t.car_render_pose(i)))
            }
        };
        let ((_, _, driven), pose) = geometry?;
        let slide = Slide { driven, locked, burnout: motion.burnout, velocity, yaw_rate, steer: pose.wheels[0].steer };
        let mut contacts = slide.contacts(spot, treads);
        if let Some(memory) = self.nis.car_memory() {
            for (contact, grounded) in contacts.iter_mut().zip(memory.support.flights.grounded(target)) {
                if !grounded {
                    *contact = None;
                }
            }
        }
        let haze = self.nis.playing_name().is_some_and(|name| name.eq_ignore_ascii_case("IntroNisDD"));
        self.players.lead_mut()?.effects.scene_smoke(slot, contacts, velocity, dt, haze);
        let on_road = contacts.map(|contact| {
            let c = contact?;
            let (at, forward) = (Vec3::from(space::to_physics(c.point)), Vec3::from(space::to_physics(c.forward)));
            project_slide(at, forward, (c.skid, c.smoke), self.residency.collision())
        });
        Some((MARK_IDS + slot as u32, on_road))
    }

    /// Draws the frame's tyre marks of all scene cars together: a car that is left out ends its strips.
    pub(super) fn nis_tyre_marks(&mut self, marks: Vec<Marks>, dt: f32) {
        if dt > 0.0
            && let Some(player) = self.players.lead_mut()
        {
            player.effects.actor_marks(marks.into_iter());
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
