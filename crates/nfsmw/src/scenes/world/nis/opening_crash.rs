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
    spin: Vec3,
    released: bool,
    repairs: u32,
    previous: Option<CarPose>,
}

pub(super) type Tick = (f32, [super::car_events::CarMotion; super::cars::CAR_SLOTS]);
pub(super) type Sample = (Target, CarSpot, super::car_events::CarMotion);

#[derive(Debug, Default)]
pub(super) struct OpeningCrash {
    support: super::car_memory::Support,
    scenery_cursor: u32,
    actors: Vec<Actor>,
    clock: FixedClock,
}

/// The steepest road an attached car climbs, as a rise over a run.
const STEEPEST: f32 = 0.6;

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

/// How fast an attached car moved over `delta` in `dt` seconds (physics space). A road carries it up and down; a step no
/// road makes is one between two decks and lends no speed.
fn attached_velocity(delta: Vec3, dt: f32) -> Vec3 {
    let along = delta.with_y(0.0);
    let climb = if delta.y.abs() <= along.length() * STEEPEST { delta.y } else { 0.0 };
    along.with_y(climb) / dt
}

/// A world-space angular velocity, matching the solver's point velocities.
/// Use the short arc even when adjacent samples use opposite quaternion signs.
fn attached_spin(last: Quat, next: Quat, dt: f32, opening: bool) -> Vec3 {
    if opening {
        let turn = (orientation(next) * orientation(last).inverse()).normalize();
        let short = if turn.w < 0.0 { -turn } else { turn };
        return short.to_scaled_axis() / dt;
    }
    let old = physical(last * Vec3::X);
    let new = physical(next * Vec3::X);
    Vec3::Y * (old.cross(new).y.atan2(old.x * new.x + old.z * new.z) / dt)
}

impl Actor {
    /// Carry the last supported pose forward to the release tick. Keep the preceding
    /// pose too so interpolation can continue as physics takes over.
    fn release(&mut self, traffic: &mut TrafficWorld, ground: &WorldGround, ahead: f32) {
        let (last, velocity, spin) = (self.last, self.velocity, self.spin);
        let Some(sim) = self.body.sim(traffic) else { return };
        let mut place = |time: f32| {
            let turn = Quat::from_scaled_axis(spin * time);
            let at = physical(last.position) + velocity * time;
            sim.place_scene_body(at, turn * orientation(last.rotation), velocity);
            sim.body_mut().angular_velocity = spin;
            sim.prepare_scene_wheels(STEP, ground);
            sim.pose()
        };
        self.previous = Some(place(ahead - STEP));
        place(ahead);
    }
}

impl OpeningCrash {
    pub(super) fn mode(&self, target: Target) -> Option<&'static str> {
        let actor = self.actors.iter().find(|a| a.target == target)?;
        Some(if actor.released { "detached_physics" } else { "attached" })
    }
}

impl WorldScene {
    pub(super) fn step_opening_crash(&mut self, spots: &mut [(Target, CarSpot)], travel: &mut [[f32; 4]], dt: f32) {
        let opening = self.nis.playing_name().is_some_and(|s| s.eq_ignore_ascii_case("IntroNisDD"));
        let Some(memory) = self.nis.car_memory() else { return };
        let mut crash = std::mem::take(&mut memory.crash);
        let alpha = if opening {
            let fraction = memory.tick_alpha;
            for snapshot in std::mem::take(&mut memory.ticks) {
                let mut tick = self.nis.collision_sample(snapshot);
                for (target, spot, motion) in &mut tick {
                    self.support_car(&mut crash.support, *target, spot, STEP, true, !motion.attached);
                }
                self.simulate_crash(&mut crash, &tick, STEP, true);
            }
            fraction
        } else {
            let frame: Vec<_> = spots
                .iter()
                .filter_map(|&(target, spot)| Some((target, spot, self.nis.car_motion(target)?.0)))
                .collect();
            self.simulate_crash(&mut crash, &frame, dt, false);
            crash.clock.alpha()
        };
        self.draw_crash(&mut crash, spots, travel, alpha);
        if let Some(memory) = self.nis.car_memory() {
            memory.crash = crash;
        }
    }

    fn simulate_crash(&mut self, crash: &mut OpeningCrash, cars: &[Sample], dt: f32, opening: bool) {
        let camera = self.gameplay_lens(self.physics_aspect).position;
        let Some(traffic) = self.traffic.as_mut() else { return };
        let (collision, props) = self.residency.world_parts();
        let ground = WorldGround { collision, surfaces: &self.physics.surfaces };
        let mut frame = Vec::new();
        let ahead = if opening { STEP } else { (1.0 - crash.clock.alpha()) * STEP };
        for &(target, spot, motion) in cars {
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
                        velocity: Vec3::ZERO,
                        spin: Vec3::ZERO,
                        released: false,
                        repairs: 0,
                        previous: None,
                    });
                    crash.actors.len() - 1
                }
            };
            let actor = &mut crash.actors[at];
            let Some(sim) = actor.body.sim(traffic) else { continue };
            if opening && matches!(target, Target::Spawned(_)) && motion.repairs != actor.repairs {
                actor.repairs = motion.repairs;
                sim.repair();
                if let Some(events) = sim.events.as_mut() {
                    events.reset_scene_damage();
                }
            }
            let delta = physical(spot.position - actor.last.position);
            // A cut relocates the channel, not the car's incoming momentum.
            let continuous = delta.length_squared() <= 25.0 && !actor.released;
            if motion.attached && dt > 0.0 {
                actor.velocity = if continuous { attached_velocity(delta, dt) } else { Vec3::ZERO };
                actor.spin = match continuous {
                    true => attached_spin(actor.last.rotation, spot.rotation, dt, opening),
                    false => Vec3::ZERO,
                };
            }
            if !motion.attached && !actor.released {
                actor.release(traffic, &ground, ahead);
            }
            if motion.attached {
                actor.previous = None;
            }
            actor.released = !motion.attached;
            let start = if continuous { actor.last } else { spot };
            actor.last = spot;
            let racer = target == Target::Player || actor.body.sim(traffic).is_some_and(|sim| sim.collision_racer);
            let mut input = released_input(opening && racer, motion.brake_lock);
            // The later junction crossing needs its own drive command (nis-events-3.md).
            if !opening {
                input.throttle = if motion.burnout != 0.0 { 1.0 } else { 0.5 };
            }
            frame.push((at, start, input));
        }
        // In the opening the cars on their clips knock the street furniture over too, so every tick counts.
        let active = opening || frame.iter().any(|&(at, ..)| crash.actors[at].released);
        if !active {
            self.impact_fx.step(self.physics.database(), [], camera, dt);
        }
        let periods = if opening { vec![STEP] } else { crash.clock.advance_real(dt) };
        let remainder = crash.clock.alpha() * STEP;
        for (step, &delta) in periods.iter().enumerate().filter(|_| active) {
            let lag = remainder + (periods.len() - step - 1) as f32 * STEP;
            let fraction = (1.0 - lag / dt).clamp(0.0, 1.0);
            let mut running = Vec::new();
            // The world's own physics tick is frozen during a scene, so the street furniture moves here.
            if opening {
                props.prepare_scenery(&self.physics, &mut crash.scenery_cursor);
            }
            props.begin_native(delta);
            for &(at, start, input) in &frame {
                let actor = &mut crash.actors[at];
                let Some(sim) = actor.body.sim(traffic) else { continue };
                if actor.released {
                    // Capture before the final step, including when a slow frame ran several.
                    if step + 1 == periods.len() {
                        actor.previous = Some(sim.pose());
                    }
                    let state = sim.begin_step_with_delta(delta, &input, true, Some(props));
                    sim.begin_body(&state);
                    running.push((at, state));
                } else {
                    let pos = start.position.lerp(actor.last.position, fraction);
                    let rot = start.rotation.slerp(actor.last.rotation, fraction);
                    sim.place_scene_body(physical(pos), orientation(rot), actor.velocity);
                    sim.body_mut().angular_velocity = actor.spin;
                    if opening {
                        sim.strike_scene_props(props);
                    }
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
            props.resolve_native_pairs();
            for (at, state) in &running {
                let Some(sim) = crash.actors[*at].body.sim(traffic) else { continue };
                sim.finish_body(state, &ground, Some((collision, props)));
            }
            props.finish_native_world(&ground, delta);
            for (at, state) in running {
                let Some(sim) = crash.actors[at].body.sim(traffic) else { continue };
                sim.integration().run(&state, &ground, Some(collision));
                sim.end_step(&state, &ground, Some((collision, props)));
            }
            let mut contacts = props.take_impact_effects();
            for &(at, ..) in &frame {
                // Both scripted and released vehicles can have pending hits and timed debris.
                if opening && let SceneBody::Owned(index) = crash.actors[at].body {
                    traffic.update_scene_car_events(index, props, &self.physics, camera);
                }
                if let Some(sim) = crash.actors[at].body.sim(traffic) {
                    sim.drain_impact_effects_into(&mut contacts);
                }
            }
            self.impact_fx.set_enabled(self.vehicle_effects[0]);
            if opening {
                self.impact_fx.wall.tuning = self.tuning.spark_tuning;
            }
            self.impact_fx.step(self.physics.database(), contacts, camera, delta);
            if opening {
                self.impact_fx.wall.finish_opening_step(collision);
            }
        }
        if active {
            // The scene's own recording has these crashes. Kept, they would all sound when the player takes over.
            props.take_sound_contacts();
        }
    }

    fn draw_crash(
        &mut self,
        crash: &mut OpeningCrash,
        spots: &mut [(Target, CarSpot)],
        travel: &mut [[f32; 4]],
        alpha: f32,
    ) {
        let player_treads = self.target_treads(Target::Player);
        let Some(traffic) = self.traffic.as_mut() else { return };
        let (collision, props) = self.residency.world_parts();
        props.set_alpha(alpha);
        for (slot, (target, placed)) in spots.iter_mut().enumerate() {
            let Some(actor) = crash.actors.iter_mut().find(|actor| actor.target == *target) else { continue };
            if actor.released
                && let Some(sim) = actor.body.sim(traffic)
            {
                let pose = released_pose(actor.previous.as_ref(), sim.pose(), alpha);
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
                *placed = spot;
            }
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

    #[test]
    fn release_carries_pitch_and_roll_in_world_space_across_the_heading_wrap() {
        let old = Quat::from_rotation_z(std::f32::consts::PI - 0.01);
        let new = -Quat::from_euler(glam::EulerRot::ZYX, -std::f32::consts::PI + 0.01, 0.01, -0.02);
        let spin = attached_spin(old, new, STEP, true);
        assert!(spin.length() < 2.0 && spin.x.abs() > 0.1 && spin.z.abs() > 0.1);
        let carried = Quat::from_scaled_axis(spin * STEP) * orientation(old);
        assert!(carried.dot(orientation(new)).abs() > 0.999999);
        let junction = attached_spin(old, new, STEP, false);
        assert_eq!((junction.x, junction.z), (0.0, 0.0));
        assert!((junction.y.abs() - 0.02 / STEP).abs() < 1e-4);
    }
}
