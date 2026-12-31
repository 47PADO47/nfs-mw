//! Driving input and the camera view: the car takes the keys and pad each frame, and the view switches between
//! the chase camera and the free camera.

use glam::Vec3;

use super::drive::Strict;
use super::road::Spawn;
use super::{FLOWN_AWAY, View, WorldScene, ground, road};

/// How long the loading around a waiting car may stand still before the car is placed on the nearest road anyway. Loading
/// that still moves is waited for, however long it takes: the first start of a new build compiles its pipelines and reads
/// from a cold disk, and a car given up on then leaves the free camera over an empty map.
const ROAD_STALL: std::time::Duration = std::time::Duration::from_secs(30);
/// The most one update adds to that: a frame that compiled pipelines for half a minute is not half a minute of loading
/// that stood still.
const STALL_STEP: std::time::Duration = std::time::Duration::from_millis(250);
/// The wait in a session, counted in ticks (`SessionRules::lockstep_streaming`): the wall clock would make the
/// moment the car is placed depend on how fast this machine loads (`docs/specs/multiplayer/determinism.md`, D2).
const ROAD_WAIT_TICKS: u32 = 600;

/// How long a car has waited for the road: the wall clock, the updates that passed, and how long the loading stood still.
#[derive(Debug)]
pub(super) struct RoadWait {
    since: std::time::Instant,
    ticks: u32,
    /// `Residency::progress` at the last update, when that was, and the time since the progress last changed.
    progress: u64,
    updated: std::time::Instant,
    stalled: std::time::Duration,
}

impl RoadWait {
    fn new() -> Self {
        let now = std::time::Instant::now();
        Self { since: now, ticks: 0, progress: 0, updated: now, stalled: std::time::Duration::ZERO }
    }

    /// Counts one more update; the time waited so far in seconds, and whether the wait is over. A session counts ticks;
    /// single player waits for as long as the loading's `progress` moves.
    fn tick(&mut self, by_ticks: bool, progress: u64) -> (f32, bool) {
        self.ticks = self.ticks.saturating_add(1);
        let step = std::mem::replace(&mut self.updated, std::time::Instant::now()).elapsed().min(STALL_STEP);
        self.stalled += step;
        if self.progress != progress {
            self.progress = progress;
            self.stalled = std::time::Duration::ZERO;
        }
        match by_ticks {
            true => (self.ticks as f32 / 60.0, self.ticks > ROAD_WAIT_TICKS),
            false => (self.since.elapsed().as_secs_f32(), self.stalled > ROAD_STALL),
        }
    }
}
/// How far above a car reset where it stands the road under it is looked for.
const RESET_ABOVE: f32 = 3.0;
/// A reset's road spot is taken only this close to its trail place, across and in height, metres: the original snaps to
/// the nearest reset lane and keeps it only within 3.5 m of the place's height [ours: the horizontal reach].
const RESET_SNAP_REACH: f32 = 25.0;
const RESET_SNAP_RISE: f32 = 3.5;

/// Whether the road spot `spot` may stand in for the trail place `crumb` (both on the ground, render space z up).
pub(super) fn reset_snap_holds(spot: Vec3, crumb: Vec3) -> bool {
    (spot.x - crumb.x).hypot(spot.y - crumb.y) <= RESET_SNAP_REACH && reset_level_holds(spot, crumb)
}

/// Whether `spot` is on the level of the trail place `crumb`, however far away: enough for a road of the race.
pub(super) fn reset_level_holds(spot: Vec3, crumb: Vec3) -> bool {
    (spot.z - crumb.z).abs() < RESET_SNAP_RISE
}

/// Try a nearby surface at the right level, then the actual recorded place.
pub(super) fn reset_spots(collision: &blackbox_collision::CollisionWorld, raw: Spawn) -> impl Iterator<Item = Spawn> {
    let top = raw.position.z + RESET_ABOVE;
    let near = [raw.position.x, raw.position.y];
    let snapped = road::find(near, |x, y| road::probe(collision, x, y, top))
        .filter(|spot| reset_snap_holds(spot.position, raw.position));
    snapped.into_iter().chain([raw])
}

/// A placement farther than this (metres) is a move to another place. A reset along the car's own trail stays below it
/// [ours: the original knows the kind of move].
const WORLD_MOVE: f32 = 150.0;

fn is_world_move(from: Vec3, to: Vec3) -> bool {
    (to.x - from.x).hypot(to.y - from.y) > WORLD_MOVE
}

impl WorldScene {
    /// Put a waiting car on the road once the area around it has loaded; the physics runs in `update_simulation`. A car that
    /// comes back in another place leaves its old traffic behind (`docs/specs/traffic-race-population.md` section 2).
    pub(super) fn prepare_drive(&mut self) {
        let stood = self.players.lead().filter(|drive| drive.has_sim()).map(|drive| drive.position());
        self.place_waiting_drive();
        let (Some(from), Some(drive)) = (stood, self.players.lead()) else { return };
        if self.race.is_some() || !is_world_move(from, drive.position()) {
            return;
        }
        if let Some(traffic) = self.traffic.as_mut() {
            traffic.leave_area();
        }
    }

    fn place_waiting_drive(&mut self) {
        self.reset_onto_race_route();
        let course_spot = self.road_run_reset_spot();
        let (Some(drive), physics) = (self.players.lead_mut(), &self.physics) else { return };
        drive.set_markers(self.markers_on);
        let Some(request) = drive.waiting_for_road() else {
            self.waiting_since = None;
            return;
        };
        let loaded = self.residency.complete();
        let (waited, timed_out) = self
            .waiting_since
            .get_or_insert_with(RoadWait::new)
            .tick(self.rules.lockstep_streaming, self.residency.progress());
        if !loaded && !timed_out {
            return;
        }
        let collision = self.residency.collision();
        let surfaces = &physics.surfaces;
        // A race start waits for its own ground and is never moved to another road.
        if request.strict
            && let Some(spawn) = request.exact
        {
            let spawn = match self.race.as_mut() {
                Some(race) if loaded => race.loaded_grid(spawn, collision),
                _ => spawn,
            };
            match drive.place_strict(spawn, collision, surfaces) {
                Strict::Waiting => {}
                Strict::Placed => {
                    self.waiting_since = None;
                    log_placed(&drive.car_name, spawn);
                }
                Strict::Lost => log::warn!(
                    "no ground at the start ({:.0}, {:.0}, {:.1}) after {:.0} s; looking for the nearest road",
                    spawn.position.x,
                    spawn.position.y,
                    spawn.position.z,
                    waited
                ),
            }
            return;
        }
        if !loaded {
            log::warn!(
                "the world did not finish loading after {:.0} s; placing the car on the nearest road it can reach",
                waited
            );
        }
        self.waiting_since = None;
        // A reset goes back along the car's own path: onto the road at its trail's oldest place when that is close and on
        // the same level, else onto that place itself (`docs/specs/vehicle-reset.md`).
        if let Some(crumb) = drive.pending_reset() {
            let raw = Spawn { position: crumb.position, heading: crumb.heading };
            let placed = course_spot
                .into_iter()
                .chain(reset_spots(collision, raw))
                .find(|&spot| drive.spawn(spot, collision, surfaces));
            match placed {
                Some(spawn) => {
                    log_placed(&drive.car_name, spawn);
                    self.road_run_reset_placed(spawn.position);
                }
                None => {
                    log::warn!("the reset found no ground at the car's trail; the car stays where it is");
                    drive.cancel_request();
                }
            }
            return;
        }
        let estimate = ground::height_near(self.residency.placed(), request.near[0], request.near[1], 150.0);
        // A car reset where it stands looks for a road from just above itself first, so not on a bridge over it.
        let at = drive.position();
        let own = (drive.has_sim() && (at.x - request.near[0]).hypot(at.y - request.near[1]) < 1.0).then_some(at.z);
        let tops = [own.map(|z| z + RESET_ABOVE), Some(estimate.unwrap_or(0.0) + 40.0)];
        // A saved spot: the ground right there, whatever its surface, facing the saved way.
        let saved = match self.extra.teleport_anywhere {
            true => {
                tops.into_iter().flatten().find_map(|top| road::probe(collision, request.near[0], request.near[1], top))
            }
            false => None,
        }
        .map(|surface| Spawn {
            position: Vec3::new(request.near[0], request.near[1], surface.height),
            heading: self.extra.teleport_heading.unwrap_or_else(|| drive.heading()),
        });
        let found = match request.exact {
            Some(spawn) if drive.spawn(spawn, collision, surfaces) => Some(spawn),
            _ if saved.is_some_and(|spawn| drive.spawn(spawn, collision, surfaces)) => saved,
            _ => tops.into_iter().flatten().find_map(|top| {
                road::find(request.near, |x, y| road::probe(collision, x, y, top))
                    .map(|mut spawn| {
                        if let Some(heading) = self.extra.teleport_heading {
                            spawn.heading = heading;
                        }
                        spawn
                    })
                    .filter(|&spawn| {
                        // `spawn` consumed the request when it failed above; ask again only on success.
                        drive.spawn(spawn, collision, surfaces)
                    })
            }),
        };
        self.extra.teleport_heading = None;
        self.extra.teleport_anywhere = false;
        match found {
            Some(spawn) => log_placed(&drive.car_name, spawn),
            // No road in reach: the last place the car stood on one, if there is any.
            None if drive.last_good().is_some_and(|good| drive.spawn(good, collision, surfaces)) => {
                log::info!(
                    "no road near ({:.0}, {:.0}); the car is back where it last was on a road",
                    request.near[0],
                    request.near[1]
                );
            }
            None => {
                log::warn!(
                    "no road within 400 m of ({:.0}, {:.0}) and none to go back to; switching to the free camera",
                    request.near[0],
                    request.near[1]
                );
                drive.cancel_request();
                self.view = View::Fly;
                self.camera.position = Vec3::new(request.near[0], request.near[1], estimate.unwrap_or(0.0) + 40.0);
            }
        }
    }

    /// Switch between the chase camera and the free camera (the car waits while you fly).
    pub(super) fn toggle_view(&mut self) -> &'static str {
        if self.extra.freecam {
            self.extra.freecam = false;
            self.extra.selected_bookmark = None;
            self.view = View::Chase;
            self.cut.arm();
            return "driving camera (car position preserved)";
        }
        let original = crate::viewer::camera::original::index_of(self.camera_mode)
            .map(|_| self.gameplay_lens(self.physics_aspect));
        let Some(drive) = self.players.lead_mut() else { return "not driving (use the drive command)" };
        self.cut.arm();
        self.original_camera.reset();
        self.original_player_step = None;
        match self.view {
            View::Chase => {
                let camera = drive.camera();
                let look = original
                    .map_or_else(|| (drive.position() - camera.position).normalize_or_zero(), |lens| lens.forward);
                self.camera.position = original.map_or(camera.position, |lens| lens.position);
                self.camera.yaw = look.y.atan2(look.x);
                self.camera.pitch = look.z.clamp(-1.0, 1.0).asin();
                self.view = View::Fly;
                "free camera (the car waits); F or `freecam` to go back"
            }
            View::Fly => {
                // Back in the car: if the camera has been flown away from it, the car joins the
                // street nearest to where the camera is, facing the way the camera looks.
                let cam = self.camera.position;
                let at = drive.position();
                if (cam.x - at.x).hypot(cam.y - at.y) > FLOWN_AWAY {
                    drive.respawn_near([cam.x, cam.y], Some(self.camera.yaw));
                }
                self.view = View::Chase;
                "chase camera"
            }
        }
    }
}

fn log_placed(car: &str, spawn: Spawn) {
    log::info!(
        "{car} on the road at ({:.0}, {:.0}, {:.1}), heading {:.0} degrees",
        spawn.position.x,
        spawn.position.y,
        spawn.position.z,
        spawn.heading.to_degrees()
    );
}

#[cfg(test)]
mod reset_snap_tests {
    use super::*;

    #[test]
    fn only_a_placement_in_another_place_is_a_world_move() {
        let at = Vec3::new(100.0, 200.0, 5.0);
        assert!(!is_world_move(at, at + Vec3::new(60.0, 40.0, 0.0)), "a reset on the car's own trail");
        assert!(!is_world_move(at, at + Vec3::Z * 400.0), "the height is not used");
        assert!(is_world_move(at, at + Vec3::new(0.0, 151.0, 0.0)));
    }

    #[test]
    fn a_slow_load_keeps_the_car_waiting_while_it_moves() {
        let long = ROAD_STALL + std::time::Duration::from_secs(1);
        let mut wait = RoadWait::new();
        (wait.since, wait.stalled) = (wait.since - long, long);
        assert!(!wait.tick(false, 1).1, "a tile arrived: the wait goes on, however long it has taken");
        wait.updated -= long;
        assert!(!wait.tick(false, 1).1, "one long frame is not loading that stands still");
        wait.stalled = long;
        assert!(wait.tick(false, 1).1, "loading that stands still has a bounded fallback");
    }

    #[test]
    fn a_session_counts_its_wait_in_ticks() {
        let mut session = RoadWait::new();
        session.ticks = ROAD_WAIT_TICKS;
        assert!(session.tick(true, 1).1, "progress differs between machines, so lockstep ignores it");
    }

    #[test]
    fn a_reset_takes_the_road_only_near_its_place_and_on_its_level() {
        let crumb = Vec3::new(10.0, 20.0, 5.0);
        assert!(reset_snap_holds(Vec3::new(14.0, 20.0, 5.2), crumb));
        assert!(!reset_snap_holds(Vec3::new(10.0, 20.0, 12.0), crumb), "a bridge over the place");
        assert!(!reset_snap_holds(Vec3::new(60.0, 20.0, 5.0), crumb), "a road far away");
        assert!(reset_level_holds(Vec3::new(60.0, 20.0, 5.2), crumb), "the race's own road far away");
        assert!(!reset_level_holds(Vec3::new(10.0, 20.0, 12.0), crumb));
    }
}
