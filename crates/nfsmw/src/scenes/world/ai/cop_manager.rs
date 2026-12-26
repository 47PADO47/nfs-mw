//! The cop manager's spawning gate: the lockout timer and the track's no-cop-spawn zones.
//! Spec: `docs/specs/ai-pursuit-cops.md` (sections 1 and 3.2), `docs/formats/pursuit-data.md` section 5.
//!
//! While the lockout runs no cop is spawned and every active one is removed. It is 60 s when a session starts and
//! 120 s (the free-roam `TimeInactiveFor911`) after the player evades or pays a ticket; a race started from a menu
//! uses 60 s for those and for its own start. Starting a chase clears it.

use blackbox_roads::{TrackZone, to_zone_space};
use glam::Vec3;

pub(super) mod requests;
pub(super) mod roam;

/// The lockout when the session starts (`kCopLockoutTime`).
pub(super) const LOCKOUT_START: f32 = 60.0;
/// The lockout after an evade or a restart in free roam (`TimeInactiveFor911` of the `default` pursuit level row).
pub(super) const LOCKOUT_FREE_ROAM: f32 = 120.0;
/// The track zone kind that bars a cop spawn point (`NO_COP_SPAWN`, `docs/formats/pursuit-data.md` section 5).
pub(super) const NO_COP_SPAWN_ZONE: u32 = 13;

/// The track zone kind that starts a chase in free roam (`PURSUIT_START`, `docs/specs/ai-pursuit.md` 1.2).
pub(super) const PURSUIT_START_ZONE: u32 = 14;
const SKIPPED_ZONE_UPDATES: u8 = 10;

/// The lockout timer and the zones that bar a cop spawn point.
#[derive(Default)]
pub(super) struct CopManager {
    lockout: f32,
    /// The fixed manager services pursuit and roadblock requests on alternate
    /// physics ticks. This phase persists when an individual chase ends.
    between_runs: bool,
    /// Player updates to skip between pursuit start zone checks.
    zone_wait: u8,
    /// A race with no police is on: no cop spawns or stays, and no lockout timer or 911 call lifts it.
    barred: bool,
    /// A race script prevents new police while allowing existing vehicles to continue.
    suppress_new: bool,
    no_spawn: Vec<TrackZone>,
    pursuit_start: Vec<TrackZone>,
    /// The free-roam 911 call (`roam.rs`).
    pub roam: roam::Roam911,
    /// The camera eye the spawn window is measured from, physics space (`None` until the world gives it).
    eye: Option<Vec3>,
    /// The cop spawn requests that wait to be placed (`requests.rs`).
    pub requests: requests::Queue,
}

impl CopManager {
    pub(super) fn advance_dispatch(&mut self, pursuing: bool) {
        self.between_runs = !self.between_runs;
        // The player has the same half-rate fixed task as the manager. A chase
        // pauses its zone counter, while a race or lockout only gates the lookup.
        if self.dispatch_due() && !pursuing {
            self.zone_wait = self.zone_wait.checked_sub(1).unwrap_or(SKIPPED_ZONE_UPDATES);
        }
    }

    pub(super) fn zone_wait(&self) -> u8 {
        self.zone_wait
    }

    pub(super) fn dispatch_due(&self) -> bool {
        !self.between_runs
    }

    /// Starts the session's lockout (the game's load path; a bare world used in tests has none).
    pub fn start_session(&mut self) {
        self.lockout = LOCKOUT_START;
    }

    /// Advances the timer by `dt` seconds.
    pub fn tick(&mut self, dt: f32) {
        if dt > 0.0 && dt.is_finite() {
            self.lockout = (self.lockout - dt).max(0.0);
        }
    }

    /// Whether cops may spawn and stay (`VehicleSpawningEnabled`): false during the lockout.
    pub fn spawning_enabled(&self) -> bool {
        !self.suppress_new && self.active_cops_allowed()
    }

    pub(super) fn active_cops_allowed(&self) -> bool {
        !self.barred && self.lockout <= 0.0
    }

    pub(super) fn new_pursuits_suppressed(&self) -> bool {
        self.suppress_new
    }

    pub(super) fn suppress_new(&mut self, suppress: bool) {
        self.suppress_new = suppress;
    }

    /// Keeps the cops out (`true`) for as long as a race with no police runs, or lets the lockout rule again (`false`).
    pub fn bar(&mut self, barred: bool) {
        if self.barred != barred {
            self.roam.restart();
        }
        self.barred = barred;
    }

    /// A race explicitly disallows police; this is independent of a temporary spawn lockout.
    pub fn barred(&self) -> bool {
        self.barred
    }

    /// Locks the cops out after an evade, a paid ticket or a race's police reset (`LockoutCops(true)`): the free-roam
    /// time when `roaming`, 60 s in a race started from a menu.
    pub fn lock_out_in(&mut self, roaming: bool) {
        self.lockout = match roaming {
            true => LOCKOUT_FREE_ROAM,
            false => LOCKOUT_START,
        };
        self.roam.restart();
    }

    /// Locks the cops out for the free-roam time.
    pub fn lock_out(&mut self) {
        self.lock_out_in(true);
    }

    /// Clears the lockout: a chase starts (`LockoutCops(false)`).
    pub fn unlock(&mut self) {
        self.lockout = 0.0;
        self.suppress_new = false;
    }

    /// Gives the camera eye the world's view has this tick (physics space): the spawn window of `CheckSpawnPosition` and
    /// `RespawnAvailable` is measured from the camera (`AISpawnManager::GetBasePosition`), not from the player.
    pub fn set_eye(&mut self, eye: Vec3) {
        self.eye = Some(eye).filter(|eye| eye.is_finite());
    }

    /// The point the spawn window is measured from: the camera eye, or `fallback` (the player) before the world gives one.
    pub fn base(&self, fallback: Vec3) -> Vec3 {
        self.eye.unwrap_or(fallback)
    }

    /// The horizontal distance from the spawn window's base to `at`.
    pub fn window_gap(&self, at: Vec3, fallback: Vec3) -> f32 {
        let base = self.base(fallback);
        (at.x - base.x).hypot(at.z - base.z)
    }

    /// Seconds of lockout left.
    pub fn lockout_left(&self) -> f32 {
        self.lockout
    }

    /// The track's no-cop-spawn zones, read once per track.
    pub fn set_no_spawn_zones(&mut self, zones: Vec<TrackZone>) {
        self.no_spawn = zones;
    }

    /// The track's zones that start a chase, read once per track.
    pub fn set_pursuit_start_zones(&mut self, zones: Vec<TrackZone>) {
        self.pursuit_start = zones;
    }

    /// Whether a car with no chase at a physics-space point brings one on by being there: in one of the zones, once the
    /// cops may come.
    pub fn starts_chase(&self, at: Vec3) -> bool {
        let point = to_zone_space(at);
        self.dispatch_due()
            && self.zone_wait == SKIPPED_ZONE_UPDATES
            && self.spawning_enabled()
            && self.pursuit_start.iter().any(|zone| zone.contains(point))
    }

    /// Whether a physics-space point lies in a zone that bars a cop spawn (`CheckSpawnPosition`). The zones have no
    /// height test: a zone is its outline.
    pub fn bars_spawn(&self, at: Vec3) -> bool {
        let point = to_zone_space(at);
        self.no_spawn.iter().any(|zone| zone.contains(point))
    }
}

/// A square no-cop-spawn zone of half side `half` around the zone-space origin, for the tests that bar a spawn.
#[cfg(test)]
pub(super) fn square_zone(half: f32) -> TrackZone {
    use glam::Vec2;
    TrackZone {
        kind: NO_COP_SPAWN_ZONE,
        position: Vec2::ZERO,
        direction: Vec2::ZERO,
        elevation: 0.0,
        visit_info: 0,
        data: [0; 4],
        bbox_min: Vec2::splat(-half),
        bbox_max: Vec2::splat(half),
        polygon: vec![Vec2::new(-half, -half), Vec2::new(half, -half), Vec2::new(half, half), Vec2::new(-half, half)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_suppression_blocks_new_police_until_reset_or_unlock() {
        let mut cops = CopManager::default();
        cops.suppress_new(true);
        assert!(!cops.spawning_enabled());
        assert!(cops.active_cops_allowed());
        cops.suppress_new(false);
        assert!(cops.spawning_enabled());
        cops.suppress_new(true);
        cops.unlock();
        assert!(cops.spawning_enabled());
    }

    fn square_around_zone_origin() -> TrackZone {
        square_zone(10.0)
    }

    #[test]
    fn a_bare_manager_spawns_and_a_session_starts_locked_out() {
        let mut cops = CopManager::default();
        assert!(cops.spawning_enabled());
        cops.start_session();
        assert!(!cops.spawning_enabled());
        cops.tick(LOCKOUT_START - 0.5);
        assert!(!cops.spawning_enabled(), "not yet");
        cops.tick(0.6);
        assert!(cops.spawning_enabled(), "the 60 s are over");
    }

    #[test]
    fn an_evade_locks_out_for_the_free_roam_time_and_a_chase_clears_it() {
        let mut cops = CopManager::default();
        cops.lock_out();
        cops.tick(119.0);
        assert!(!cops.spawning_enabled());
        cops.tick(1.1);
        assert!(cops.spawning_enabled());
        cops.lock_out();
        cops.unlock();
        assert!(cops.spawning_enabled(), "a chase that starts clears the lockout");
    }

    #[test]
    fn a_race_with_no_police_bars_the_cops_whatever_clears_the_lockout() {
        let mut cops = CopManager::default();
        assert!(cops.spawning_enabled());
        cops.bar(true);
        assert!(!cops.spawning_enabled());
        cops.unlock();
        cops.tick(LOCKOUT_FREE_ROAM);
        assert!(!cops.spawning_enabled(), "a 911 call or a timer does not lift the bar");
        cops.bar(false);
        assert!(cops.spawning_enabled(), "the race is over");
    }

    #[test]
    fn a_bad_step_changes_nothing() {
        let mut cops = CopManager::default();
        cops.lock_out();
        cops.tick(f32::NAN);
        cops.tick(-5.0);
        assert_eq!(cops.lockout_left(), LOCKOUT_FREE_ROAM);
    }

    #[test]
    fn a_no_spawn_zone_bars_the_points_inside_it() {
        let mut cops = CopManager::default();
        assert!(!cops.bars_spawn(Vec3::ZERO), "no zones, no bar");
        cops.set_no_spawn_zones(vec![square_around_zone_origin()]);
        assert!(cops.bars_spawn(Vec3::ZERO));
        assert!(!cops.bars_spawn(Vec3::new(500.0, 0.0, 500.0)));
    }

    #[test]
    fn pursuit_zones_follow_the_player_task_and_pause_during_a_chase() {
        let mut cops = CopManager::default();
        cops.set_pursuit_start_zones(vec![square_around_zone_origin()]);
        let mut hits = Vec::new();
        for step in 1..=90 {
            let pursuing = (25..=32).contains(&step);
            cops.advance_dispatch(pursuing);
            if !pursuing && cops.starts_chase(Vec3::ZERO) {
                hits.push(step);
            }
        }
        assert_eq!(hits, [2, 24, 54, 76]);
    }

    #[test]
    fn a_pursuit_start_zone_starts_a_chase_once_the_lockout_is_over() {
        let mut cops = CopManager::default();
        assert!(!cops.starts_chase(Vec3::ZERO), "no zones, no chase");
        cops.set_pursuit_start_zones(vec![square_around_zone_origin()]);
        cops.start_session();
        assert!(!cops.starts_chase(Vec3::ZERO), "the cops are locked out");
        cops.advance_dispatch(false);
        cops.advance_dispatch(false);
        assert!(!cops.starts_chase(Vec3::ZERO));
        cops.tick(LOCKOUT_START);
        for _ in 0..21 {
            cops.advance_dispatch(false);
            assert!(!cops.starts_chase(Vec3::ZERO));
        }
        cops.advance_dispatch(false);
        assert!(cops.starts_chase(Vec3::ZERO));
        assert!(!cops.starts_chase(Vec3::new(500.0, 0.0, 500.0)));
    }
}
