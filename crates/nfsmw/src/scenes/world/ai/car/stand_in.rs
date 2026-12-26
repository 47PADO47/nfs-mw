//! The stand-in of a racer off the loaded world (`docs/specs/ai-simulation-lod.md` section 3): the world's collision
//! streams around every car, but a racer can still outrun it. While the road under it is not loaded the car is not
//! simulated; it is moved along its navigator's path towards its drive target at the speed it would drive at, so it
//! keeps to its route and crosses the gates on the way. Once that road is loaded again it is put on the ground
//! where it is and drives on. A missing collision section must never park a moving racer.

use blackbox_driver::GearRequest;
use blackbox_roads::RandomSource;
use glam::Vec3;

use super::{AiCar, Ctx, RECOVERY_SPEED, Role, shift};
use crate::scenes::world::ai::racer::RACER_THINK_STEPS;
use crate::scenes::world::drive::{WorldGround, drivable_ground_below};
use crate::scenes::world::residency::RaceTerrain;
use crate::scenes::world::road::Spawn;

/// How far above the road a stand-in is carried, metres, so that the search for the ground below it on the way back
/// finds the road it was on and not one that passes underneath.
const CLEARANCE: f32 = 1.0;

/// How far below a car its own road can lie, metres. While something near the car is not loaded, a road further down
/// may be the one under a bridge that is still missing.
const OWN_ROAD_REACH: f32 = 3.0;

/// How a car moves this step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::scenes::world::ai) enum Footing {
    /// Full physics on the loaded world.
    Loaded,
    /// Moved along its path without physics.
    StandIn,
    /// It has no stand-in and waits for its surroundings.
    Waiting,
}

impl Footing {
    fn physical(ready: bool) -> Self {
        if ready { Self::Loaded } else { Self::Waiting }
    }
}

/// Whether a car is on its stand-in, and what it carries between steps.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StandIn {
    pub active: bool,
    /// The stand-in's speed, m/s.
    pub speed: f32,
    /// The direction its last think chose; `None` before the first.
    heading: Option<Vec3>,
}

impl StandIn {
    fn needs_change(self, on_world: bool) -> bool {
        self.active == on_world
    }
}

impl AiCar {
    /// Carry speed across an unloaded edge. A resident section alone is not
    /// enough to leave the stand-in: the wheels must find the road again.
    pub(in crate::scenes::world::ai) fn update_stand_in(
        &mut self,
        ready: bool,
        ground: &WorldGround<'_>,
        terrain: Option<RaceTerrain<'_>>,
    ) -> Footing {
        let eligible = matches!(&self.role, Role::Racer(racer) if racer.human.is_none() && !racer.held);
        if !eligible || self.is_wrecked() {
            return if self.stand_in.active { Footing::StandIn } else { Footing::physical(ready) };
        }
        let on_world = self.road_loaded(ready, ground, terrain);
        if !self.stand_in.needs_change(on_world) {
            return if on_world { Footing::Loaded } else { Footing::StandIn };
        }
        if !self.stand_in.active {
            if let Role::Racer(racer) = &mut self.role {
                racer.reset = Default::default();
            }
            self.stand_in = StandIn { active: true, speed: self.speed().abs(), heading: None };
            log::debug!("race: {} is off the loaded world, on its stand-in", self.name);
            return Footing::StandIn;
        }
        let nose = self.current.rotation * Vec3::X;
        let spawn = Spawn { position: self.current.position, heading: nose.y.atan2(nose.x) };
        if !self.sim.place_traffic_moving(ground, spawn, self.stand_in.speed) {
            return Footing::StandIn;
        }
        self.stand_in = StandIn::default();
        if self.driver.reverse_override_left() > 0.0 {
            shift(&mut self.sim, Some(GearRequest::Reverse));
        }
        let pose = self.sim.pose();
        (self.previous, self.current) = (pose, pose);
        log::debug!("race: {} is back on the loaded world", self.name);
        Footing::Loaded
    }

    /// Whether the road under the car is loaded for the race, whatever else its surroundings still miss.
    fn road_loaded(&self, ready: bool, ground: &WorldGround<'_>, terrain: Option<RaceTerrain<'_>>) -> bool {
        let Some(tiles) = terrain else { return ready };
        let mut at = self.physics_position();
        // Look from the same height in both modes, or a surface close above the car flips it back and forth.
        if self.stand_in.active {
            at.y -= CLEARANCE;
        }
        let road = drivable_ground_below(ground.collision, at.x, at.z, at.y + 2.0, at.y - 16.0);
        // Extra traffic and shadow packs stay loaded beyond the ordinary map: they do not count.
        road_supports(ready, road.map(|hit| (at.y - hit.point[1], tiles.includes(hit.section))))
    }

    /// One step of the stand-in: the think on its turn, then the car moves towards its drive target.
    pub(in crate::scenes::world::ai) fn stand_in_step<R: RandomSource>(
        &mut self,
        ctx: &mut Ctx<'_, R>,
        collision: &blackbox_collision::CollisionWorld,
    ) {
        self.think_elapsed += self.step_delta;
        // A forced reverse runs out here too: until then the race think waits for it. The placement picks the gear.
        let _ = self.driver.run_reverse_override(true, self.step_delta);
        let thinks = (self.steps + self.stagger).is_multiple_of(RACER_THINK_STEPS);
        if thinks {
            self.think(ctx, collision);
        }
        let Role::Racer(racer) = &self.role else { return };
        let body = self.physics_position();
        if thinks || self.stand_in.heading.is_none() {
            let fresh = stand_in_heading(body, self.target);
            self.stand_in.heading = fresh.or(self.stand_in.heading);
        }
        let forward = self.stand_in.heading.unwrap_or(Vec3::Z);
        let reversing = self.driver.reverse_override_left() > 0.0;
        let wanted = if reversing { RECOVERY_SPEED } else { self.speed };
        let speed = racer.stand_in_speed(self.stand_in.speed, wanted, self.step_delta);
        // In reverse it goes back at half the speed, and the next step starts from that half: it barely moves.
        let (speed, travel) = if reversing { (0.5 * speed, -0.5 * speed) } else { (speed, speed) };
        let road = body - Vec3::Y * self.sim.ride_lift();
        let beside = self.nav.trail().and_then(|trail| trail.beside(road)).map(|cookie| cookie.centre.y);
        let height = beside.unwrap_or(self.target.y) + CLEARANCE;
        self.sim.place_kinematic(stand_in_move(road, forward, height, travel * self.step_delta), forward, speed);
        self.stand_in.speed = speed;
        self.previous = self.current;
        self.current = self.sim.pose();
        // Nothing burns on the stand-in: a trail from before it would never end.
        self.tail_trails.step(self.current.transform(), false, speed);
        self.steps += 1;
        self.elapsed += self.step_delta;
    }
}

/// Whether a car can drive on the `road` found below it: how far down it lies and whether the race has it loaded. With
/// no road below (a jump) the whole surroundings decide.
fn road_supports(ready: bool, road: Option<(f32, bool)>) -> bool {
    match road {
        Some((depth, loaded)) => loaded && (ready || depth <= OWN_ROAD_REACH),
        None => ready,
    }
}

/// The direction from the car's `body` to a point above its `target`. It is kept until the next think, so a car that
/// reaches its target drives past it instead of stopping there.
fn stand_in_heading(body: Vec3, target: Vec3) -> Option<Vec3> {
    (target + Vec3::Y * CLEARANCE - body).try_normalize()
}

/// The point `step` metres from `road` along `heading`, at `height`: that of the road beside the car, because the
/// straight line to a target far ahead cuts under a crest and over a dip.
fn stand_in_move(road: Vec3, heading: Vec3, height: f32, step: f32) -> Vec3 {
    let moved = road + heading * step;
    Vec3::new(moved.x, height, moved.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_collision_does_not_leave_a_racer_stationary_while_waiting() {
        let driving = StandIn::default();
        assert!(!driving.needs_change(true));
        assert!(driving.needs_change(false));
        let moving = StandIn { active: true, speed: 60.0, heading: None };
        assert!(!moving.needs_change(false));
        assert!(moving.needs_change(true));
        let position = stand_in_move(Vec3::Y * CLEARANCE, Vec3::Z, CLEARANCE, moving.speed / 60.0);
        assert_eq!(position, Vec3::new(0.0, CLEARANCE, 1.0));
    }

    #[test]
    fn a_racer_keeps_driving_while_its_own_road_is_loaded() {
        assert!(road_supports(false, Some((0.6, true))), "a missing neighbour does not matter");
        assert!(!road_supports(true, Some((0.6, false))), "kept only for traffic or shadows");
        assert!(!road_supports(false, Some((9.0, true))), "the road under a missing bridge");
        assert!(road_supports(true, Some((9.0, true))), "a jump over a loaded road");
        assert!(road_supports(true, None));
        assert!(!road_supports(false, None));
    }

    #[test]
    fn the_stand_in_drives_past_a_target_it_reaches() {
        let body = Vec3::Y * CLEARANCE;
        let heading = stand_in_heading(body, Vec3::Z * 4.0).unwrap();
        assert_eq!(heading, Vec3::Z);
        assert_eq!(stand_in_move(body, heading, CLEARANCE, 10.0), Vec3::new(0.0, CLEARANCE, 10.0));
        assert_eq!(stand_in_heading(body, Vec3::ZERO), None, "on the target there is no direction");
        assert!(stand_in_heading(body, Vec3::new(0.0, 3.0, 40.0)).unwrap().y > 0.0, "its nose climbs with the road");
    }

    #[test]
    fn the_stand_in_stays_on_a_ramp_that_flattens_out_before_its_target() {
        // The road climbs 6 m in 40 m and is level from there; the target is 80 m ahead.
        let height = |z: f32| (z * 0.15).min(6.0);
        let mut road = Vec3::Y * CLEARANCE;
        while road.z < 78.0 {
            let ramp = height(road.z);
            let heading = stand_in_heading(road, Vec3::new(0.0, height(road.z + 80.0), road.z + 80.0)).unwrap();
            let moved = stand_in_move(road, heading, ramp + CLEARANCE, 1.3);
            assert!(moved.y > height(moved.z), "under the road at {moved:?}");
            road = moved;
        }
    }
}
