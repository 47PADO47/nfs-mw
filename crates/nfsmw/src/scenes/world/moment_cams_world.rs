//! The world's side of the game moment cameras: what starts a shot, what the shots ask of the world, and what the world
//! does while one plays. The shots are `moment_cams.rs`; spec `docs/specs/game-moment-camera.md`.

use std::sync::atomic::{AtomicU32, Ordering};

use blackbox_collision::{CollisionWorld, RayOptions};
use glam::Vec3;

use super::ai::TrafficWorld;
use super::moment_cams::{Camera, Car, Facts, MomentCams, Scene, Start, jump, rules};
use super::{WorldScene, space};
use crate::settings::game_moments::MomentKind;
use crate::viewer::camera::Lens;

/// Seconds the last frame took beyond the longest step the world advances by, as `f32` bits.
static STALL: AtomicU32 = AtomicU32::new(0);

/// Told every frame before the world's update. Sound went on through a long frame, so a running shot catches up with it.
pub fn set_stall(secs: f32) {
    STALL.store(secs.to_bits(), Ordering::Relaxed);
}

/// What the world keeps for the shots between steps.
#[derive(Default)]
pub(super) struct MomentShots {
    pub cams: MomentCams,
    /// Moment recordings the world asked for besides the shots' own (`WorldScene::post_moment`).
    posts: Vec<crate::audio::WorldEffectAudio>,
    /// The player's car had a wheel down at the last step (the takeoff is the step it has none).
    grounded: bool,
    pursued: bool,
    /// Seconds a started pursuit has waited for a cop to look at (counted while the screen is not faded) **[ours]**.
    pursuit_wait: Option<f32>,
}

/// How long a started pursuit waits for its first cop before the pursuit shot is dropped (s) **[ours]**: the original
/// places the first cop as the pursuit starts, the rewrite a moment later (after a jump, once its model is in).
const PURSUIT_WAIT: f32 = 3.0;

/// The world's answers to the shots' questions, render space.
struct World<'a> {
    collision: &'a CollisionWorld,
    traffic: Option<&'a TrafficWorld>,
}

/// The original's line test raises both ends half a metre and meets the world's faces and walls.
const SIGHT_LIFT: f32 = 0.5;

impl Scene for World<'_> {
    fn clear(&self, a: Vec3, b: Vec3) -> bool {
        let lift = |p: Vec3| space::to_physics(p + Vec3::Z * SIGHT_LIFT);
        let options = RayOptions { faces: true, barriers: true, exclude: 0, skip_groups: true };
        self.collision.ray_cast(lift(a), lift(b), &options).is_none()
    }

    fn ground(&self, at: Vec3) -> Option<f32> {
        space::ground_below(self.collision, at.x, at.y, at.z + 4.0, at.z - 60.0)
    }

    fn road_ahead(&self, at: Vec3, forward: Vec3, ahead: f32) -> Option<(Vec3, [Vec3; 2])> {
        self.traffic?.road_ahead(at, forward, ahead)
    }
}

impl jump::Ground for World<'_> {
    fn under(&self, at: Vec3) -> Option<(f32, f32)> {
        let [x, _, z] = space::to_physics(at);
        let hit = super::drive::drivable_ground_below(self.collision, x, z, at.z + 4.0, at.z - 60.0)?;
        Some((hit.point[1], hit.normal[1]))
    }

    fn clear(&self, a: Vec3, b: Vec3) -> bool {
        Scene::clear(self, a, b)
    }
}

impl WorldScene {
    /// The console line about the game moment cameras.
    pub(super) fn moment_cams_status(&self) -> String {
        self.moment_shots.cams.status()
    }

    /// A scripted view or a race transition owns the camera, including the time before its first sample.
    pub(super) fn moments_blocked(&self) -> bool {
        self.garage_open
            || self.nis.is_playing()
            || self.story_movie.is_playing()
            || self.photo_shot.is_some()
            || self.traffic.as_ref().is_some_and(TrafficWorld::arrest_active)
            || self.race.as_ref().is_some_and(|race| {
                !matches!(race.stage, super::race::Stage::Running)
                    || race.engine.as_ref().is_none_or(|engine| !matches!(engine.phase(), blackbox_race::Phase::Racing))
            })
    }

    /// A cutscene freezes simulation, so it cannot rely on the next physics step to release the old view.
    pub(super) fn interrupt_moments(&mut self) {
        let blocked = self.moments_blocked();
        if self.moment.hides_hud() && (blocked || !self.moment_allowed(MomentKind::Breakers)) {
            self.interrupt_breaker();
        }
        let cams = &self.moment_shots.cams;
        if cams.totalled() {
            return;
        }
        if blocked || cams.kind().is_some_and(|kind| !self.moment_allowed(kind)) {
            self.moment_shots.pursued = self.traffic.as_ref().is_some_and(TrafficWorld::is_pursuing);
            self.stop_moment_cams();
        }
    }

    fn stop_moment_cams(&mut self) {
        let shots = &mut self.moment_shots;
        shots.pursuit_wait = None;
        shots.grounded = false;
        shots.cams.stop();
        if shots.cams.take_cut() {
            self.cut.arm();
        }
    }

    /// One frame of `real_dt` seconds: starts the shots the rules allow and plays the current one. True when the shot of a
    /// starting pursuit begins, which has a sound of its own beside its recording.
    pub(super) fn step_moment_cams(&mut self, real_dt: f32) -> bool {
        let totalled = self.totalled_drag() && self.extra_options_allowed();
        let pursued = self.traffic.as_ref().is_some_and(TrafficWorld::is_pursuing);
        let started = !std::mem::replace(&mut self.moment_shots.pursued, pursued) && pursued;
        let blocked = self.moment.hides_hud() || (!totalled && self.moments_blocked());
        let Some(drive) = self.players.lead().filter(|_| !blocked) else {
            self.stop_moment_cams();
            return false;
        };
        let pose = drive.physics_pose();
        let view = drive.player_view();
        let car = Car {
            position: pose.position,
            velocity: view.velocity,
            forward: pose.rotation * Vec3::X,
            left: pose.rotation * Vec3::Y,
            up: pose.rotation * Vec3::Z,
        };
        let grounded = drive.sim().is_some_and(|sim| sim.telemetry().wheels_on_ground > 0);
        let takeoff = std::mem::replace(&mut self.moment_shots.grounded, grounded) && !grounded;
        let speedbreaker = drive.speedbreaker_camera_on();
        let world = World { collision: self.residency.collision(), traffic: self.traffic.as_ref() };
        // No shot starts during the speedbreaker or its fade (the original's gate for every moment).
        let open = |kind: MomentKind| !speedbreaker && self.moment_allowed(kind);
        let (open_pursuit, open_jumps, open_crashes) =
            (open(MomentKind::Pursuit), open(MomentKind::Jumps), open(MomentKind::Crashes));
        // A shot runs beside its recording, which plays on through a long frame: only the running shot catches up.
        let stall = match real_dt > 0.0 && (self.moment_shots.cams.playing() || self.moment_shots.cams.wants_camera()) {
            true => f32::from_bits(STALL.load(Ordering::Relaxed)),
            false => 0.0,
        };
        let mut starts = Vec::new();
        let can_spot = pursued && open_pursuit && self.race_allows_pursuit_shot();
        if started || !can_spot {
            self.moment_shots.pursuit_wait = can_spot.then_some(0.0);
        }
        let faded = self.screen_fade_up();
        if let Some(wait) = self.moment_shots.pursuit_wait.as_mut().filter(|_| !faded) {
            *wait += real_dt;
        }
        let waiting = self.moment_shots.pursuit_wait.is_some_and(|wait| wait <= PURSUIT_WAIT);
        if self.moment_shots.pursuit_wait.is_some() && !waiting {
            self.moment_shots.pursuit_wait = None;
        }
        if !totalled && takeoff && open_jumps && !self.moment_shots.cams.car_shot() {
            let zone = self.camera_environment.regions.first_of_kind_at(JUMP_ZONE, car.position.truncate()).is_some();
            let speed = car.velocity.length();
            let flight = drive.sim().and_then(|sim| {
                let (start, gravity) = sim.flight_start(speed);
                let start = space::to_render(start.to_array());
                jump::predict(start, car.velocity, gravity, &world)
            });
            if let Some(flight) = flight.filter(|&flight| rules::jump_worth_a_shot(flight, speed, zone)) {
                starts.push(Start::Jump(rules::jump_secs(flight.airtime)));
            }
        }
        // The destruction cut belongs to the race outcome, even with optional moment cameras off.
        if totalled {
            self.moment_shots.pursuit_wait = None;
            if !self.moment_shots.cams.totalled() {
                starts.push(Start::Totalled);
            }
        } else if open_crashes && self.crash_coming(&car, grounded) {
            starts.push(Start::Crash { roadblock: true });
        }
        // The camera and the cops in its sight matter only to a shot that starts now or is about to look for a cop.
        let looking = !starts.is_empty() || waiting || self.moment_shots.cams.wants_camera();
        let lens = match looking {
            true => self.moment_camera_now(car.position),
            false => Camera { eye: car.position, target: car.position, fov: 0.0 },
        };
        let cops: Vec<Vec3> = match looking {
            true => self.traffic.as_ref().map(TrafficWorld::cops_seeing_player).unwrap_or_default(),
            false => Vec::new(),
        };
        let cops: Vec<Vec3> = cops.into_iter().filter(|&cop| Scene::clear(&world, lens.eye, cop)).collect();
        // The clock starts with the chase. Whether a cop is in sight is asked at the cut.
        let chased = self.traffic.as_ref().is_some_and(|traffic| !traffic.pursuer_positions().is_empty());
        if waiting && !faded && !totalled && chased {
            self.moment_shots.pursuit_wait = None;
            starts.insert(0, Start::Pursuit);
        }
        let facts = Facts { car, pursued, camera: lens, cops: &cops, scene: &world };
        let cams = &mut self.moment_shots.cams;
        let mut pursuit = false;
        for start in starts {
            pursuit |= cams.start(start, &facts) && start == Start::Pursuit;
        }
        cams.update(real_dt + stall, &facts);
        if cams.take_cut() {
            self.cut.arm();
        }
        pursuit
    }

    /// Whether the player's car is about to crash through a roadblock: the pursuit's nearest roadblock car is between
    /// 3 m and a quarter second ahead, and some car stands on the line of travel within that reach.
    fn crash_coming(&self, car: &Car, grounded: bool) -> bool {
        let Some(traffic) = self.traffic.as_ref().filter(|traffic| traffic.is_pursuing()) else { return false };
        let speed = car.velocity.length();
        let near = traffic.nearest_roadblock_car(car.position).is_some_and(|d| d > 3.0 && d < 0.25 * speed);
        near && rules::crash_ahead(car.position, car.forward, speed, grounded, &traffic.live_car_positions())
    }

    /// In a race the pursuit shot plays only after the race's first second, and never in a pursuit race.
    fn race_allows_pursuit_shot(&self) -> bool {
        let Some(race) = self.race.as_ref() else { return true };
        let elapsed = race.engine.as_ref().map_or(0.0, |engine| engine.elapsed());
        !race.origin.race.params.pursuit_race && elapsed >= 1.0
    }

    /// Use the follow camera's eye, pivot and angle when available. Other views supply only a ray.
    fn moment_camera_now(&self, car: Vec3) -> Camera {
        // Preserve the actual aim point. Projecting the car onto the viewing ray changes the pivot of a swing.
        if self.view == super::View::Chase
            && crate::viewer::camera::original::index_of(self.camera_mode).is_some()
            && let Some(body) = self.players.lead().and_then(|drive| drive.original_body(false))
            && let Some(sample) = self.original_camera.sample(body, false)
        {
            return Camera { eye: sample.eye, target: sample.target, fov: sample.fov_bangle };
        }
        let lens = self.simulation_lens(self.physics_aspect);
        let reach = (car - lens.position).dot(lens.forward).max(1.0);
        Camera { eye: lens.position, target: lens.position + lens.forward * reach, fov: fov_bangle(lens.fov_y_degrees) }
    }

    /// The lens of the shot that plays, if one does.
    pub(super) fn moment_cams_lens(&self, aspect: f32) -> Option<Lens> {
        let drive = self.players.lead()?;
        let pose = drive.pose();
        let car = Car {
            position: pose.position,
            velocity: drive.player_view().velocity,
            forward: pose.rotation * Vec3::X,
            left: pose.rotation * Vec3::Y,
            up: pose.rotation * Vec3::Z,
        };
        let (eye, target, fov) = self.moment_shots.cams.view(&car)?;
        let sample = crate::viewer::camera::original::Sample { eye, target, up: Vec3::Z, fov_bangle: fov };
        Some(crate::viewer::camera::original::native_lens(sample, aspect))
    }

    /// The shots' moment sounds, which follow the player's car, and the posted ones.
    pub(super) fn take_moment_cam_sounds(&mut self) -> Vec<crate::audio::WorldEffectAudio> {
        let shots = self.moment_shots.cams.take_sounds().into_iter().map(|key| moment(key, None));
        let posts = std::mem::take(&mut self.moment_shots.posts);
        shots.chain(posts).collect()
    }

    /// Streams moment recording `key` at `place`, or along with the player's car without one.
    pub(super) fn post_moment(&mut self, key: &str, place: Option<Vec3>) {
        self.moment_shots.posts.push(moment(key, place));
    }
}

/// The sound request of moment `key`. A request without a place is sent from the world's origin, which the moment stream
/// reads as "at the player's car" (`docs/specs/scenery-effect-audio.md`).
fn moment(key: &str, place: Option<Vec3>) -> crate::audio::WorldEffectAudio {
    crate::audio::WorldEffectAudio {
        effect: 0,
        zone: nfsmw_data::sound::CollisionZone::Default,
        position: place.unwrap_or(Vec3::ZERO),
        magnitude: 1.0,
        moment: Some(blackbox_attrib::vlt_hash(key)),
    }
}

/// The track zone kind of the jump camera's lower thresholds (`JumpCam`).
const JUMP_ZONE: u32 = 12;

/// The 16-bit lens angle the native optics turn into this vertical field of view (`viewer/camera/original/projection.rs`).
fn fov_bangle(fov_y_degrees: f32) -> f32 {
    let half = (fov_y_degrees.to_radians() * 0.5).tan();
    let vertical = (1.215 * half).atan() / std::f32::consts::TAU * 65536.0;
    vertical / (1.15 * 0.43434)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lens_angle_survives_the_native_optics() {
        for bangle in [3000.0, 8000.0, 12000.0] {
            let sample = crate::viewer::camera::original::Sample {
                eye: Vec3::ZERO,
                target: Vec3::X,
                up: Vec3::Z,
                fov_bangle: bangle,
            };
            let lens = crate::viewer::camera::original::native_lens(sample, 16.0 / 9.0);
            assert!((fov_bangle(lens.fov_y_degrees) - bangle).abs() < 30.0, "{bangle}");
        }
    }
}
