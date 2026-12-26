//! Release prologue cars into a shared collision step. The racing cars use temporary bodies.
use glam::{Mat3, Quat, Vec3};

use super::cars::{CarSpot, Target};
use crate::scenes::world::drive::{CarPose, DriveInput, FixedClock, STEP, WorldGround};
use crate::scenes::world::{WorldScene, space};

use crate::scenes::world::{ai::TrafficWorld, drive::CarSim};

enum SceneBody {
    Owned(usize),
    Borrowed(Box<CarSim>),
}

impl std::fmt::Debug for SceneBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Owned(index) => f.debug_tuple("Owned").field(index).finish(),
            Self::Borrowed(_) => f.write_str("Borrowed"),
        }
    }
}

impl SceneBody {
    fn sim<'a>(&'a mut self, traffic: &'a mut TrafficWorld) -> Option<&'a mut CarSim> {
        match self {
            Self::Owned(index) => traffic.nis_sim(*index),
            Self::Borrowed(sim) => Some(sim.as_mut()),
        }
    }

    fn collide(&mut self, other: &mut Self, traffic: &mut TrafficWorld) {
        match (self, other) {
            (Self::Owned(a), Self::Owned(b)) => traffic.collide_nis_cars(*a, *b),
            (Self::Borrowed(a), other) => {
                if let Some(b) = other.sim(traffic) {
                    a.collide_with_each(b, |_, _, _| {});
                }
            }
            (other, Self::Borrowed(b)) => {
                if let Some(a) = other.sim(traffic) {
                    a.collide_with_each(b, |_, _, _| {});
                }
            }
        }
    }
}

#[derive(Debug)]
struct Actor {
    target: Target,
    body: SceneBody,
    last: CarSpot,
    velocity: Vec3,
    yaw_rate: f32,
    released: bool,
    previous: Option<CarPose>,
    ground: Option<f32>,
}

#[derive(Debug, Default)]
pub(super) struct OpeningCrash {
    actors: Vec<Actor>,
    clock: FixedClock,
}

fn physical(v: Vec3) -> Vec3 {
    Vec3::from(space::to_physics(v))
}

fn orientation(q: Quat) -> Quat {
    Quat::from_mat3(&Mat3::from_cols(physical(q * Vec3::NEG_Y), physical(q * Vec3::Z), physical(q * Vec3::X)))
}

/// Between ticks the render override bypasses the normal driving interpolator. Use the scene
/// clock here because the driving clock is frozen. A newly released body has no history yet.
fn released_pose(previous: Option<&CarPose>, current: CarPose, alpha: f32) -> CarPose {
    previous.map_or(current, |pose| pose.lerp(&current, alpha))
}

/// The attached spline's half throttle does not carry into the free chassis.
fn released_input(braking_racer: bool, (front, rear): (bool, bool)) -> DriveInput {
    DriveInput {
        brake: f32::from(braking_racer || front && rear),
        handbrake: !braking_racer && rear && !front,
        ..Default::default()
    }
}

impl OpeningCrash {
    pub(super) fn mode(&self, target: Target) -> Option<&'static str> {
        let actor = self.actors.iter().find(|a| a.target == target)?;
        Some(if actor.released { "detached_physics" } else { "attached" })
    }
}

impl WorldScene {
    pub(super) fn step_opening_crash(
        &mut self,
        channels: &[(Target, CarSpot)],
        spots: &mut [(Target, CarSpot)],
        travel: &mut [[f32; 4]],
        dt: f32,
    ) {
        let camera = self.gameplay_lens(self.physics_aspect).position;
        let opening = self.nis.playing_name().is_some_and(|s| s.eq_ignore_ascii_case("IntroNisDD"));
        let player_treads = self.target_treads(Target::Player);
        let Some(traffic) = self.traffic.as_mut() else { return };
        let mut crash = self.nis.car_memory().map(|m| std::mem::take(&mut m.crash)).unwrap_or_default();
        let (collision, props) = self.residency.world_parts();
        let ground = WorldGround { collision, surfaces: &self.physics.surfaces };
        let mut frame = Vec::new();
        for (slot, &(target, spot)) in channels.iter().enumerate() {
            let Some((motion, _)) = self.nis.car_motion(target) else { continue };
            let at = match crash.actors.iter().position(|a| a.target == target) {
                Some(at) => at,
                None => {
                    let body = match target {
                        Target::Spawned(i) => SceneBody::Owned(i),
                        Target::Player => {
                            let Some(sim) = self.players.lead().and_then(|d| d.sim()) else { continue };
                            SceneBody::Borrowed(Box::new(sim.scene_copy()))
                        }
                        Target::Traffic(i) => {
                            let Some(sim) = traffic.nis_sim(i) else { continue };
                            SceneBody::Borrowed(Box::new(sim.scene_copy()))
                        }
                    };
                    crash.actors.push(Actor {
                        target,
                        body,
                        last: spot,
                        ground: None,
                        velocity: Vec3::ZERO,
                        yaw_rate: 0.0,
                        released: false,
                        previous: None,
                    });
                    crash.actors.len() - 1
                }
            };
            let actor = &mut crash.actors[at];
            let Some(sim) = actor.body.sim(traffic) else { continue };
            // The collision rig has its own pivot, tyre clearance and animation frame.
            // Moving its box to fit the drawn wheels changes collision impulses at release.
            let p = spot.position;
            actor.ground = super::car_memory::first_ground_below(
                |from, to| space::ground_below(collision, p.x, p.y, from, to),
                p.z,
                actor.ground,
            );
            let spot =
                super::cars::lifted(spot, actor.ground, super::car_world::clearance(Some(sim.nis_ground_lift())));
            let delta = physical(spot.position - actor.last.position);
            // A cut relocates the channel, not the car's incoming momentum.
            let continuous = delta.length_squared() <= 25.0 && !actor.released;
            if motion.attached && dt > 0.0 {
                actor.velocity = if continuous { Vec3::new(delta.x, 0.0, delta.z) / dt } else { Vec3::ZERO };
                let old = physical(actor.last.rotation * Vec3::X);
                let new = physical(spot.rotation * Vec3::X);
                actor.yaw_rate =
                    if continuous { old.cross(new).y.atan2(old.x * new.x + old.z * new.z) / dt } else { 0.0 };
            }
            if !motion.attached && !actor.released {
                sim.place_scene_body(physical(actor.last.position), orientation(actor.last.rotation), actor.velocity);
                sim.body_mut().angular_velocity.y = actor.yaw_rate;
                sim.prepare_scene_wheels(STEP, &ground);
            }
            if motion.attached {
                actor.previous = None;
            }
            actor.released = !motion.attached;
            let start = if continuous { actor.last } else { spot };
            actor.last = spot;
            let racer = target == Target::Player || sim.collision_racer;
            let mut input = released_input(opening && racer, motion.brake_lock);
            // The later junction crossing needs its own drive command (nis-events-3.md).
            if !opening {
                input.throttle = if motion.burnout != 0.0 { 1.0 } else { 0.5 };
            }
            frame.push((at, slot, start, input));
        }
        let active = frame.iter().any(|&(at, ..)| crash.actors[at].released);
        if !active {
            self.impact_fx.step(self.physics.database(), [], camera, dt);
        }
        let periods = crash.clock.advance_real(dt);
        let remainder = crash.clock.alpha() * STEP;
        for (step, &delta) in periods.iter().enumerate().filter(|_| active) {
            let lag = remainder + (periods.len() - step - 1) as f32 * STEP;
            let fraction = (1.0 - lag / dt).clamp(0.0, 1.0);
            let mut running = Vec::new();
            for &(at, _, start, input) in &frame {
                let actor = &mut crash.actors[at];
                let Some(sim) = actor.body.sim(traffic) else { continue };
                if actor.released {
                    // Capture before the final step, including when a slow frame ran several.
                    if step + 1 == periods.len() {
                        actor.previous = Some(sim.pose());
                    }
                    let state = sim.begin_step_with_delta(delta, &input, true, Some(props));
                    sim.begin_body(&state, Some(collision));
                    running.push((at, state));
                } else {
                    let pos = start.position.lerp(actor.last.position, fraction);
                    let rot = start.rotation.slerp(actor.last.rotation, fraction);
                    sim.place_scene_body(physical(pos), orientation(rot), actor.velocity);
                    sim.body_mut().angular_velocity.y = actor.yaw_rate;
                }
            }
            for (n, &(at, ..)) in frame.iter().enumerate() {
                for &(other, ..) in &frame[n + 1..] {
                    if let Ok([a, b]) = crash.actors.get_disjoint_mut([at, other])
                        && (a.released || b.released)
                    {
                        a.body.collide(&mut b.body, traffic);
                    }
                }
            }
            for (at, state) in &running {
                let Some(sim) = crash.actors[*at].body.sim(traffic) else { continue };
                sim.finish_body(state, &ground, Some((collision, props)));
            }
            for (at, state) in running {
                let Some(sim) = crash.actors[at].body.sim(traffic) else { continue };
                sim.integration().run(&state, &ground, Some(collision));
                sim.end_step(&state, &ground, Some((collision, props)));
            }
            let mut contacts = props.take_impact_effects();
            for &(at, ..) in &frame {
                if let Some(sim) = crash.actors[at].body.sim(traffic) {
                    sim.drain_impact_effects_into(&mut contacts);
                }
            }
            self.impact_fx.set_enabled(self.vehicle_effects[0]);
            self.impact_fx.step(self.physics.database(), contacts, camera, delta);
        }
        for (at, slot, ..) in frame {
            let actor = &mut crash.actors[at];
            if actor.released
                && let Some(sim) = actor.body.sim(traffic)
            {
                let pose = released_pose(actor.previous.as_ref(), sim.pose(), crash.clock.alpha());
                travel[slot] = pose.wheels.map(|w| w.travel);
                let mut spot = CarSpot { position: pose.position, rotation: pose.rotation };
                let footprint = match actor.target {
                    Target::Player => player_treads,
                    Target::Spawned(i) | Target::Traffic(i) => {
                        traffic.car_pose(i).and_then(|base| traffic.scene_treads(i, base))
                    }
                };
                if let Some((treads, scale, true)) = footprint {
                    super::road_pose::released(&mut spot, &mut travel[slot], treads, scale, |p| {
                        space::ground_below(collision, p.x, p.y, p.z + 0.65, p.z - 0.5)
                    });
                }
                spots[slot].1 = spot;
            }
        }
        if let Some(memory) = self.nis.car_memory() {
            memory.crash = crash;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn released_cars_move_between_steps_at_normal_and_slow_scene_speeds() {
        use nfsmw_data::car::WheelPose;
        let pose = |time: f32| CarPose {
            position: Vec3::X * (48.0 * time),
            rotation: Quat::from_rotation_z(time),
            wheels: [WheelPose { travel: 0.1 * time, steer: 0.0, spin: 0.0 }; 4],
        };
        for fps in [30, 60, 110, 116] {
            for rate in [1.0, 0.7, 0.3] {
                let mut clock = FixedClock::default();
                let mut previous = None;
                let mut time = 0.0;
                let dt = rate / fps as f32;
                for frame in 1..=fps {
                    for step in clock.advance_real(dt) {
                        previous = Some(pose(time));
                        time += step;
                    }
                    let drawn = released_pose(previous.as_ref(), pose(time), clock.alpha());
                    let expected = pose((frame as f32 * dt - STEP).max(0.0));
                    assert!(drawn.position.distance(expected.position) < 0.0001, "{fps}, {rate}, {frame}");
                    assert!(drawn.rotation.abs_diff_eq(expected.rotation, 1e-5));
                    assert!((drawn.wheels[0].travel - expected.wheels[0].travel).abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn release_restores_driver_pedals_instead_of_spline_throttle() {
        let racer = released_input(true, (false, true));
        assert_eq!((racer.throttle, racer.brake, racer.handbrake), (0.0, 1.0, false));
        let rolling = released_input(false, (false, false));
        assert_eq!((rolling.throttle, rolling.brake, rolling.handbrake), (0.0, 0.0, false));
        assert!(released_input(false, (false, true)).handbrake);
        assert_eq!(released_input(false, (true, true)).brake, 1.0);
    }

    #[test]
    fn opening_crash_preserves_model_forward_and_up_in_physics() {
        let model = Quat::from_euler(glam::EulerRot::ZYX, 0.8, -0.3, 0.15);
        let body = orientation(model);
        assert!((body * Vec3::Z).abs_diff_eq(physical(model * Vec3::X), 1e-5));
        assert!((body * Vec3::Y).abs_diff_eq(physical(model * Vec3::Z), 1e-5));
    }
}
