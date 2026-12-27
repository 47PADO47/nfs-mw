//! The police helicopter in the chase: when it is allowed, how it is thought each frame and when it leaves. The model and
//! its rules are in `blackbox_pursuit::helicopter`; its tuning per heat and race level is in `settings::helicopter`. The
//! cop manager's side (the helicopter's turn among the wave's cop types and its spawn point) is `ai/air.rs`. Child of
//! `police`, so it reads the chase's state directly. Spec: `docs/specs/ai-helicopter.md` section 2.

use blackbox_pursuit::CooldownStatus;
use blackbox_pursuit::helicopter::control::{Flat, Heights};
use blackbox_pursuit::helicopter::{Helicopter, Mode, SearchInput, Target};
use glam::{Quat, Vec3};

use super::super::cop::{THINK_STEPS, think_delta};
use super::helpers::{horizontal, to_body};
use super::{PlayerView, Police, Sensed};

/// `SearchModeHeliSpawnChance` by heat level 1 to 10, percent: the chance, when the cool-down meter first shows, that the
/// helicopter is forced as the next cop (spec section 2.1, [verified] in the install; zero elsewhere).
pub(in crate::scenes::world::ai) const SEARCH_SPAWN_CHANCE: [f32; 10] =
    [0.0, 0.0, 0.0, 2.0, 4.0, 5.0, 0.0, 0.0, 0.0, 0.0];
/// How high above the player it spawns when no cop road is found.
const SPAWN_HEIGHT: f32 = 20.0;

/// Where the helicopter appears: physics space, the way it faces in radians in the x-z plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spawn {
    pub position: Vec3,
    pub heading: f32,
}

/// What the cop manager is told when it asks for the helicopter at a spawn opportunity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Not now: it is not allowed yet, one is flying, or one is on its way.
    No,
    /// It may take its turn among the wave's types.
    Allowed,
    /// The search-mode roll forced it as the next cop.
    Forced,
}

/// The helicopter's spawn plan (`mDoTestForHeliSearch`, `mForceHeliSpawnNext`).
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Plan {
    previous: Option<(Vec3, Quat)>,
    alpha: f32,
    /// The search-mode roll is still to be made (the cool-down meter appeared).
    search_armed: bool,
    /// The next cop is the helicopter whatever the wave says.
    forced: bool,
    /// A spawn the cop manager asked for; the next step places the helicopter there.
    queued: Option<Spawn>,
    /// The cool-down was running at the last step, to catch the meter appearing and going away.
    cooling: bool,
    /// The search-mode roll forced the helicopter, until it has left again.
    quadrant: bool,
    /// The pursuit's last known place of the player (physics space), which the search circles.
    last_known: Option<Vec3>,
    /// The game camera's place at the last step, for its velocity.
    camera_last: Option<Vec3>,
    /// The lowest heat level of the chase since the helicopter came (its level when it spawned, then any lower one).
    level: u32,
}

/// A camera faster than this between two steps has cut to a new view: its velocity is taken as zero.
const CAMERA_CUT_SPEED: f32 = 200.0;

/// What the helicopter is doing, as the speech and the HUD tell it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeliMode {
    Following,
    SkidHit,
    Searching,
    Leaving,
}

/// The helicopter's state for the speech and the HUD: whether it has the player in sight, its fuel and its health.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeliStatus {
    /// The last sight test saw the player (including the grace after a lost line).
    pub in_sight: bool,
    /// Seconds of fuel left; at zero it leaves.
    pub fuel_secs: f32,
    /// Fuel left as a fraction of the level's tank.
    pub fuel_fraction: f32,
    pub mode: HeliMode,
    /// 1 while it flies: the helicopter has no hit points (`HIT_POINTS` 0) and only a breaker zone destroys it.
    pub health: f32,
}

impl Police {
    /// Whether a helicopter is in the chase, flying or leaving.
    pub fn helicopter_present(&self) -> bool {
        self.heli.is_some()
    }

    /// Replaces the helicopter tuning (read from the file when the track opens).
    pub fn set_heli_settings(&mut self, settings: crate::settings::helicopter::HeliSettings) {
        self.heli_settings = settings;
    }

    /// The metres behind the player at which the helicopter appears at `level` (the mod's `SpawnDistance`).
    pub fn heli_spawn_distance(&self, level: u32) -> f32 {
        self.heli_runtime_tuning(level).spawn_distance
    }

    /// The helicopter's state for the speech and the HUD, while it flies.
    pub fn helicopter_status(&self) -> Option<HeliStatus> {
        let heli = self.heli.as_ref()?;
        let mode = match heli.mode {
            Mode::Follow => HeliMode::Following,
            Mode::SkidApproach { .. } | Mode::SkidStrike { .. } => HeliMode::SkidHit,
            Mode::Search { .. } => HeliMode::Searching,
            Mode::Exit(_) => HeliMode::Leaving,
        };
        let tank = heli.tuning.fuel_time.max(f32::EPSILON);
        Some(HeliStatus {
            in_sight: self.helicopter_sees(),
            fuel_secs: heli.fuel.max(0.0),
            fuel_fraction: (heli.fuel / tank).clamp(0.0, 1.0),
            mode,
            health: 1.0,
        })
    }

    /// The pursuit's last known place of the player, set by the world each frame; the search circles it.
    pub fn set_last_known(&mut self, at: Option<Vec3>) {
        self.heli_plan.last_known = at;
    }

    /// The place the search circles, physics space.
    pub(in crate::scenes::world::ai) fn heli_last_known(&self) -> Option<Vec3> {
        self.heli_plan.last_known
    }

    /// The helicopter's pose for the rotor sound: position, nose direction and velocity, physics space.
    pub fn helicopter_motion(&self) -> Option<(Vec3, Vec3, Vec3)> {
        let heli = self.heli.as_ref()?;
        Some((heli.body.position, heli.body.forward(), heli.body.velocity))
    }

    pub(super) fn helicopter_pose(&self) -> Option<(Vec3, Quat)> {
        let heli = self.heli.as_ref()?;
        let (previous, rotation) = self.heli_plan.previous.unwrap_or((heli.body.position, heli.body.orientation));
        let alpha = self.heli_plan.alpha.clamp(0.0, 1.0);
        Some((previous.lerp(heli.body.position, alpha), rotation.slerp(heli.body.orientation, alpha)))
    }

    pub(in crate::scenes::world::ai) fn set_heli_alpha(&mut self, alpha: f32) {
        self.heli_plan.alpha = alpha;
    }

    /// A pursuit breaker destroyed the helicopter: it is gone at once, and the next one waits the level's time
    /// (`UpdatePursuits` resets the helicopter timer when the vehicle leaves the pursuit, destroyed or not). It leaves
    /// the chase destroyed, so it counts as a takedown like a cop car (`docs/specs/ai-pursuit-heat.md` section 5.1).
    pub fn helicopter_destroyed(&mut self) {
        if self.heli.take().is_none() {
            return;
        }
        self.record_wreck(nfsmw_data::pursuit::HELICOPTER);
        self.heli_wait = self.heli_respawn_seconds(self.level().unwrap_or(1));
        self.heli_plan.quadrant = false;
    }

    /// The search-mode roll forced the helicopter and it has not left yet: this is the quadrant-search call's moment (the
    /// speech edge-detects it). Clears when the helicopter is gone.
    pub fn heli_search_call(&self) -> bool {
        self.heli_plan.quadrant
    }

    /// The cop request for the helicopter (`CopRequest`): it must be allowed (its timer spent: 10 s at the start of the chase,
    /// then the level's wait after one left; the support row's minimum delay passed; none flying or coming; the model
    /// loaded; the player not busted). The first time the question is asked after the cool-down meter appeared, the
    /// search-mode roll may force it: `roll` is uniform in `0..=1` and the chance is the level's percent.
    pub fn heli_ask(&mut self, level: u32, roll: f32) -> Ask {
        if self.heli_blocker(level).is_some() {
            return Ask::No;
        }
        if self.heli_plan.search_armed {
            self.heli_plan.search_armed = false;
            let chance = self
                .level_tuning(level)
                .map_or(SEARCH_SPAWN_CHANCE[(level as usize).clamp(1, 10) - 1], |row| row.search_heli_chance);
            if chance > 0.0 && !self.is_perp_in_sight() && roll * 100.0 <= chance {
                self.heli_plan.forced = true;
                self.heli_plan.quadrant = true;
            }
        }
        match self.heli_plan.forced {
            true => Ask::Forced,
            false => Ask::Allowed,
        }
    }

    pub(in crate::scenes::world::ai) fn heli_blocker(&self, level: u32) -> Option<&'static str> {
        if !self.heli_available {
            return Some("model unavailable");
        }
        if self.heli.is_some() {
            return Some("already flying");
        }
        if self.heli_plan.queued.is_some() {
            return Some("spawn queued");
        }
        let timer_ready = self.heli_wait <= 0.0;
        if !timer_ready {
            return Some("heli timer");
        }
        if self.is_busted() {
            return Some("player busted");
        }
        let support_ready = self.support_minimum_delay(level) < self.pursuit_time;
        if !support_ready {
            return Some("minimum support delay");
        }
        None
    }

    /// The cop manager picked the helicopter: it appears at `spawn` on the next step.
    pub fn queue_helicopter(&mut self, spawn: Spawn) {
        self.heli_plan.queued = Some(spawn);
    }

    /// Catches the cool-down meter appearing (arms the search-mode roll) and the chase coming back (disarms it).
    pub(super) fn note_heli_cooldown(&mut self) {
        let cooling = self.cooldown.status() == CooldownStatus::CoolDown;
        match (self.heli_plan.cooling, cooling) {
            (false, true) => self.heli_plan.search_armed = true,
            (true, false) => self.heli_plan.search_armed = false,
            _ => {}
        }
        self.heli_plan.cooling = cooling;
    }

    pub(super) fn think_helicopter(
        &mut self,
        dt: f32,
        pursuing: bool,
        player: &PlayerView,
        sensed: Sensed,
        clear: &dyn Fn(Vec3, Vec3) -> bool,
        heli_section: &dyn Fn([f32; 2]) -> Option<u32>,
    ) {
        if self.heli.is_none() && pursuing && self.heli_plan.queued.is_some() {
            self.try_join(player);
        }
        let Some(mut heli) = self.heli.take() else { return };
        if let Some(level) = self.level() {
            let current = self.heli_runtime_tuning(level);
            heli.tuning.line_of_sight = current.line_of_sight;
            heli.tuning.search_radius = current.search_radius;
            heli.tuning.skid_hit = current.skid_hit;
            // [ours] Only the testing heat keys lower a running chase's heat: a helicopter then keeps no more fuel than
            // the lower level's tank, so one that came at heat 10 does not hover for minutes at heat 1. The original's
            // heat only climbs during a chase, where this changes nothing.
            if level < self.heli_plan.level {
                self.heli_plan.level = level;
                heli.tuning.fuel_time = current.fuel_time;
                heli.fuel = heli.fuel.min(current.fuel_time);
            }
        }
        self.heli_plan.previous = Some((heli.body.position, heli.body.orientation));
        heli.camera = self.camera_with_velocity(dt);
        let from = heli.body.position;
        let line = |to: Vec3| clear(from, to + Vec3::Y);
        let body = to_body(player);
        let flat = Flat(body.position.y - 2.0);
        let terrain = super::helpers::FlightTerrain { floor: &self.heli_floor, heli_section };
        let heights: &dyn Heights = match self.heli_settings.heli_sheet && self.heli_floor.is_known() {
            true => &terrain,
            false => &flat,
        };
        let target = Target { hidden: sensed.hidden_from_heli, in_tunnel: sensed.in_tunnel };
        // A ground report can arrive between pursuit decisions. The shared
        // seven-second sight grace alone cannot extend the flight.
        let ground_contact = pursuing
            && self.enhanced_police_limits()
            && self.observation.ground_sight_age.is_some_and(|age| age <= 0.0);
        let mut gone = false;
        if self.heli_ticks == 0 {
            self.heli_ticks = THINK_STEPS;
            let search = SearchInput {
                perp_in_sight: ground_contact || self.is_perp_in_sight(),
                last_known: self.heli_plan.last_known.unwrap_or(body.position),
                unit_random: sensed.unit_random,
            };
            gone = heli.decide(think_delta(dt), &body, target, &line, heights, search);
        }
        self.heli_ticks -= 1;
        heli.integrate(dt, heights);
        gone |= heli.exit_finished(&body);
        if gone {
            self.heli_wait = self.heli_respawn_seconds(self.level().unwrap_or(1));
            self.heli_plan.quadrant = false;
            return;
        }
        // Keep the recycle latch current even when ground contact prevents removal.
        let keep_assigned = ground_contact && !matches!(heli.mode, Mode::Exit(_));
        if heli.out_of_play(&body) && !keep_assigned {
            log::info!(
                "pursuit: helicopter out of play at {:.1}s, mode {:?}, fuel {:.1}s, gap {:.0}m, speed {:.1}m/s, player {:.1}m/s, ground sight age {:?}",
                heli.age,
                heli.mode,
                heli.fuel,
                heli.body.position.distance(body.position),
                heli.body.velocity.length(),
                body.velocity.length(),
                self.observation.ground_sight_age,
            );
            self.heli_wait = self.heli_respawn_seconds(self.level().unwrap_or(1));
            self.heli_plan.quadrant = false;
            return;
        }
        self.heli = Some(heli);
    }

    /// The game camera with its velocity over the last step (zero after a cut or on the first step), for `AvoidCamera`.
    fn camera_with_velocity(&mut self, dt: f32) -> Option<blackbox_pursuit::helicopter::camera::Camera> {
        let mut camera = self.heli_camera?;
        let last = self.heli_plan.camera_last.replace(camera.position);
        let velocity = last.filter(|_| dt > 0.0).map_or(Vec3::ZERO, |last| (camera.position - last) / dt);
        camera.velocity = match velocity.length() < CAMERA_CUT_SPEED {
            true => velocity,
            false => Vec3::ZERO,
        };
        Some(camera)
    }

    /// Puts the helicopter in the chase: where the cop manager queued it, or straight behind the player when no spawn was
    /// queued. It spawns `spawn_distance` metres behind the player on the road (`SpawnPursuitHelicopter`).
    pub(super) fn try_join(&mut self, player: &PlayerView) {
        let Some(level) = self.level() else { return };
        if !self.heli_available || self.heli.is_some() {
            return;
        }
        let tuning = self.heli_runtime_tuning(level);
        let body = to_body(player);
        let (position, heading) = match self.heli_plan.queued.take() {
            Some(spawn) => (spawn.position, spawn.heading),
            None => (
                body.position - horizontal(body.forward).normalize_or_zero() * tuning.spawn_distance
                    + Vec3::new(0.0, SPAWN_HEIGHT, 0.0),
                body.forward.z.atan2(body.forward.x),
            ),
        };
        self.heli_floor.clear_probes();
        self.heli = Some(Helicopter::spawn(position, heading, tuning));
        self.heli_plan.level = level;
        self.heli_plan.previous = None;
        self.heli_ticks = 0;
        self.heli_plan.forced = false;
        self.on_helicopter();
    }
}

#[cfg(test)]
mod tests;
