//! The stand-in of a racer off the loaded world (`docs/specs/ai-simulation-lod.md` section 3): the world's collision
//! streams around every car, but a racer can still outrun it. While its surroundings are not loaded the car is not
//! simulated; it is moved along its navigator's path towards its drive target at the speed it would drive at, so it
//! keeps to its route and crosses the gates on the way. Once its surroundings are loaded again it is put on the ground
//! where it is and drives on. A missing collision section must never park a moving racer.

use blackbox_roads::RandomSource;
use glam::Vec3;

use super::{AiCar, Ctx, Role};
use crate::scenes::world::ai::racer::RACER_THINK_STEPS;
use crate::scenes::world::drive::WorldGround;
use crate::scenes::world::road::Spawn;

/// How far above the road a stand-in is carried, metres, so that the search for the ground below it on the way back
/// finds the road it was on and not one that passes underneath.
const CLEARANCE: f32 = 1.0;

/// Whether a car is on its stand-in, and what it carries between steps.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StandIn {
    pub active: bool,
    /// The stand-in's speed, m/s.
    pub speed: f32,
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
        terrain: Option<crate::scenes::world::residency::RaceTerrain<'_>>,
    ) -> bool {
        let eligible = matches!(&self.role, Role::Racer(racer) if racer.human.is_none() && !racer.held);
        if !eligible || self.is_wrecked() {
            return self.stand_in.active;
        }
        // Extra traffic and shadow packs stay loaded beyond the ordinary
        // map. Check the actual road, not every tile touching this grid cell.
        let on_world = ready
            && terrain.is_none_or(|tiles| {
                let at = self.physics_position();
                crate::scenes::world::drive::drivable_ground_below(
                    ground.collision,
                    at.x,
                    at.z,
                    at.y + 2.0,
                    at.y - 16.0,
                )
                .is_none_or(|hit| tiles.includes(hit.section))
            });
        if !self.stand_in.needs_change(on_world) {
            return self.stand_in.active;
        }
        if !self.stand_in.active {
            if let Role::Racer(racer) = &mut self.role {
                racer.reset = Default::default();
            }
            self.stand_in = StandIn { active: true, speed: self.speed().abs() };
            log::debug!("race: {} is off the loaded world, on its stand-in", self.name);
            return true;
        }
        let nose = self.current.rotation * Vec3::X;
        let spawn = Spawn { position: self.current.position, heading: nose.y.atan2(nose.x) };
        if !self.sim.place_traffic_moving(ground, spawn, self.stand_in.speed) {
            return true;
        }
        self.stand_in = StandIn::default();
        let pose = self.sim.pose();
        (self.previous, self.current) = (pose, pose);
        log::debug!("race: {} is back on the loaded world", self.name);
        false
    }

    /// One step of the stand-in: the think on its turn, then the car moves towards its drive target.
    pub(in crate::scenes::world::ai) fn stand_in_step<R: RandomSource>(
        &mut self,
        ctx: &mut Ctx<'_, R>,
        collision: &blackbox_collision::CollisionWorld,
    ) {
        self.think_elapsed += self.step_delta;
        if (self.steps + self.stagger).is_multiple_of(RACER_THINK_STEPS) {
            self.think(ctx, collision);
        }
        let Role::Racer(racer) = &self.role else { return };
        let speed = racer.stand_in_speed(self.stand_in.speed, self.speed, self.step_delta);
        let road = self.physics_position() - Vec3::Y * self.sim.ride_lift();
        let beside = self.nav.trail().and_then(|trail| trail.beside(road)).map(|cookie| cookie.centre.y);
        let (moved, forward) = stand_in_move(road, self.target, beside, speed * self.step_delta);
        self.sim.place_kinematic(moved, forward, speed);
        self.stand_in.speed = speed;
        self.previous = self.current;
        self.current = self.sim.pose();
        // Nothing burns on the stand-in: a trail from before it would never end.
        self.tail_trails.step(self.current.transform(), false, speed);
        self.steps += 1;
        self.elapsed += self.step_delta;
    }
}

/// The point `step` metres from `road` towards `target` (no further than the target), and the direction of travel. The
/// height is that of the road `beside` the car: the straight line to a target far ahead cuts under a crest and over a
/// dip. Without a trail it is the target's.
fn stand_in_move(road: Vec3, target: Vec3, beside: Option<f32>, step: f32) -> (Vec3, Vec3) {
    let height = beside.unwrap_or(target.y) + CLEARANCE;
    let to = target + Vec3::Y * CLEARANCE - road;
    let length = to.length();
    let (moved, forward) = match to.try_normalize() {
        Some(forward) => (road + forward * step.min(length), forward),
        None => (road, Vec3::Z),
    };
    (Vec3::new(moved.x, height, moved.z), forward)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_collision_does_not_leave_a_racer_stationary_while_waiting() {
        let driving = StandIn::default();
        assert!(!driving.needs_change(true));
        assert!(driving.needs_change(false));
        let moving = StandIn { active: true, speed: 60.0 };
        assert!(!moving.needs_change(false));
        assert!(moving.needs_change(true));
        let (position, _) = stand_in_move(Vec3::Y * CLEARANCE, Vec3::Z * 40.0, None, moving.speed / 60.0);
        assert_eq!(position, Vec3::new(0.0, CLEARANCE, 1.0));
    }

    #[test]
    fn the_stand_in_moves_towards_its_target_without_passing_it() {
        let road = Vec3::Y * CLEARANCE;
        let (moved, forward) = stand_in_move(road, Vec3::new(0.0, 0.0, 40.0), None, 10.0);
        assert_eq!((moved.x, moved.z), (0.0, 10.0));
        assert_eq!(forward, Vec3::Z);
        let (moved, _) = stand_in_move(road, Vec3::new(0.0, 0.0, 4.0), None, 10.0);
        assert_eq!(moved.z, 4.0);
        assert_eq!(stand_in_move(road, Vec3::ZERO, None, 5.0), (road, Vec3::Z));
        let (_, forward) = stand_in_move(road, Vec3::new(0.0, 3.0, 40.0), None, 10.0);
        assert!(forward.y > 0.0, "its nose climbs with the road");
    }

    #[test]
    fn the_stand_in_stays_on_a_ramp_that_flattens_out_before_its_target() {
        // The road climbs 6 m in 40 m and is level from there; the target is 80 m ahead.
        let height = |z: f32| (z * 0.15).min(6.0);
        let mut road = Vec3::Y * CLEARANCE;
        while road.z < 78.0 {
            let ramp = height(road.z);
            let (moved, _) = stand_in_move(road, Vec3::new(0.0, height(road.z + 80.0), road.z + 80.0), Some(ramp), 1.3);
            assert!(moved.y > height(moved.z), "under the road at {moved:?}");
            road = moved;
        }
    }
}
