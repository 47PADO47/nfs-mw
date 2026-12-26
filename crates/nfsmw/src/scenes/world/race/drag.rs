//! The drag race: the player's car steers itself down the strip, and the left and right inputs change lane
//! (`docs/specs/race-mode.md` section 8, `docs/specs/ai-driver-control.md` section 6).

use blackbox_race::{Course, Phase, Race, RaceEvent};
use blackbox_roads::{LaneType, RoadNetwork, RoadProfile, Route, right_of, travel_profile};
use glam::Vec3;
use nfsmw_data::gameplay::RaceType;

use super::RaceSession;
use crate::scenes::world::{WorldScene, space};

#[cfg(test)]
#[path = "drag_crash_tests.rs"]
mod installed;

/// Metres between two lanes of the strip **[unconfirmed]**.
const LANE_WIDTH: f32 = 3.5;
/// How far ahead of the car the assist aims, metres. The original's human drag look-ahead is 8 to 40 m
/// (`docs/specs/ai-driver-speed-skill.md` section 9); the upper end is used so the car does not weave.
const LOOK_AHEAD: f32 = 40.0;
/// A steering input past this changes lane; it must fall back under [`RELEASE`] before it counts again.
const PRESS: f32 = 0.6;
const RELEASE: f32 = 0.3;
/// The outermost lanes either side of the start lane.
const MAX_LANE: i32 = 1;

/// The state of the lane choice: the lane (0 is the start lane, positive to the right) and whether the steering has
/// come back to centre since the last change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::scenes::world) struct Lane {
    pub index: i32,
    armed: bool,
    offset: Option<f32>,
}

impl Default for Lane {
    fn default() -> Self {
        Self { index: 0, armed: true, offset: None }
    }
}

impl Lane {
    /// A firm press asks for one change. The old three-lane index is only for missing road geometry.
    fn update(&mut self, steer: f32) -> i32 {
        if steer.abs() < RELEASE {
            self.armed = true;
        }
        if !self.armed || steer.abs() < PRESS {
            return 0;
        }
        self.armed = false;
        let change = steer.signum() as i32;
        self.index = (self.index + change).clamp(-MAX_LANE, MAX_LANE);
        change
    }

    pub(in crate::scenes::world) fn hash_into(&self, hash: &mut crate::scenes::world::StateHasher) {
        hash.u32(self.index as u32);
        hash.bool(self.armed);
        hash.option_f32(self.offset);
    }

    fn road_aim(
        &mut self,
        net: &RoadNetwork,
        route: &Route,
        leg: usize,
        car: Vec3,
        speed: f32,
        change: i32,
    ) -> Option<Vec3> {
        let hit = route.locate(net, car, leg..leg + 1)?;
        let ahead = 8.0 + 32.0 * (speed / 100.0).clamp(0.0, 1.0);
        let distance = hit.distance + (car - hit.position).dot(hit.forward) + ahead;
        let section = route.legs.get(route.leg_at(distance))?;
        let steps = route.steps.get(section.steps.clone())?;
        let step = steps.get(steps.partition_point(|s| s.start <= distance).saturating_sub(1))?;
        let profile = travel_profile(net, step.segment, step.node_ind, true);
        let current = self.offset.unwrap_or_else(|| (car - hit.position).dot(right_of(hit.forward)));
        let offset = lane_offset(&profile, current, change)?;
        self.offset = Some(offset);
        let (point, forward) = route.point_at(net, distance)?;
        Some(point + forward * (distance - route.length).max(0.0) + right_of(forward) * offset)
    }
}

fn lane_offset(profile: &RoadProfile, current: f32, change: i32) -> Option<f32> {
    let selectable = LaneType::Drag.selectable_mask();
    let mut lane = (0..profile.zones.len()).filter(|&i| profile.zones[i].in_mask(selectable)).min_by(|&a, &b| {
        (profile.signed_offset(a) - current).abs().total_cmp(&(profile.signed_offset(b) - current).abs())
    })?;
    if change != 0 {
        let mut next = lane;
        while let Some(i) = next.checked_add_signed(change.signum() as isize)
            && let Some(zone) = profile.zones.get(i)
            && zone.in_mask(LaneType::Drag.drivable_mask())
        {
            if zone.in_mask(selectable) {
                lane = i;
                break;
            }
            next = i;
        }
    }
    Some(profile.signed_offset(lane))
}

/// The point the car steers at: `LOOK_AHEAD` metres ahead of the car along the strip (the line from the start to the
/// finish, on the ground), shifted sideways to the lane.
pub(super) fn aim_point(start: Vec3, finish: Vec3, car: Vec3, lane: i32) -> Vec3 {
    let along = Vec3::new(finish.x - start.x, 0.0, finish.z - start.z).try_normalize().unwrap_or(Vec3::Z);
    let right = Vec3::Y.cross(along);
    let travelled = (car - start).dot(along);
    start + along * (travelled + LOOK_AHEAD) + right * (lane as f32 * LANE_WIDTH) + Vec3::Y * (car.y - start.y)
}

/// The end of the strip: the finish line, or the last checkpoint.
fn strip_end(course: &Course) -> Option<Vec3> {
    course.finish.as_ref().map(|g| g.centre).or_else(|| course.checkpoints.last().map(|g| g.centre))
}

impl WorldScene {
    /// Check the step's contacts before scoring any gates crossed during the same step.
    pub(super) fn drag_impacts(&mut self, kind: RaceType, engine: &mut Race, events: &mut Vec<RaceEvent>) {
        if kind != RaceType::Drag || engine.phase() != Phase::Racing || self.nis.is_playing() {
            return;
        }
        let drive = self.players.lead().filter(|d| d.waiting_for_road().is_none());
        let sim = drive.and_then(|d| d.sim());
        if let Some((_, shifts)) = sim.and_then(|sim| sim.drag_shifts()) {
            engine.set_perfect_shifts(0, shifts);
        }
        let blown = sim.is_some_and(|sim| sim.drag_blown());
        let player = drive.filter(|_| blown || sim.is_some_and(|sim| sim.drag_crash())).map(|d| d.position());
        let rivals = self.traffic.iter().flat_map(|traffic| traffic.drag_crashes());
        if let Some(position) = settle_impacts(engine, events, rivals, player) {
            if blown {
                self.post_moment("blownengine", None);
            } else {
                self.post_moment("totalled", Some(position));
            }
        }
    }

    /// Each frame of a drag race, once it has started: the lane and the steering aim.
    pub(super) fn drag_assist(&mut self, session: &mut RaceSession) {
        if session.kind != RaceType::Drag {
            return;
        }
        let (Some(engine), Some(drive)) = (session.engine.as_ref(), self.players.lead_mut()) else { return };
        let racing = engine.phase() == Phase::Racing && engine.racers().first().is_some_and(|r| r.racing());
        if !racing || drive.speedbreaker_active() || drive.speed().abs() < 1.0 {
            session.lane.offset = None;
            drive.set_steer_assist(None);
            return;
        }
        let change = session.lane.update(drive.steer_request());
        let Some(end) = strip_end(engine.course()) else { return };
        let car = Vec3::from(space::to_physics(drive.position()));
        let target = session
            .route
            .as_deref()
            .zip(self.traffic.as_ref())
            .and_then(|(route, traffic)| {
                let leg = super::route::leg_of(engine.course(), &engine.racers()[0].progress)?;
                session.lane.road_aim(traffic.road_graph().0, route, leg, car, drive.speed().abs(), change)
            })
            .unwrap_or_else(|| aim_point(engine.course().start, end, car, session.lane.index));
        let nose = drive.ai_body().forward;
        let ahead = (target.x - car.x) * nose.x + (target.z - car.z) * nose.y;
        drive.set_steer_assist((ahead > 0.0).then_some(target));
    }
}

/// A player's new elimination owns the sound cue. Other racers only affect the standings.
fn settle_impacts(
    engine: &mut Race,
    events: &mut Vec<RaceEvent>,
    rivals: impl Iterator<Item = usize>,
    player: Option<Vec3>,
) -> Option<Vec3> {
    for id in rivals {
        events.extend(engine.total_car(id));
    }
    let position = player?;
    let eliminated = engine.total_car(0);
    if eliminated.is_empty() {
        return None;
    }
    events.extend(eliminated);
    Some(position)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_crash_emits_the_player_position_once_only_for_a_new_player_loss() {
        let course = Course::new(Vec3::ZERO, Vec::new(), None, 1);
        let mut race = Race::new(course, Default::default(), &[(true, Vec3::ZERO), (false, Vec3::ZERO)]);
        let mut events = Vec::new();
        let at = Some(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(settle_impacts(&mut race, &mut events, std::iter::empty(), at), None, "grid");
        race.start_now();
        assert_eq!(settle_impacts(&mut race, &mut events, [1].into_iter(), None), None, "opponent");
        assert_eq!(events, [RaceEvent::KnockedOut { racer: 1 }]);
        assert_eq!(settle_impacts(&mut race, &mut events, std::iter::empty(), at), at);
        assert_eq!(settle_impacts(&mut race, &mut events, std::iter::empty(), at), None);
        assert_eq!(events, [RaceEvent::KnockedOut { racer: 1 }, RaceEvent::KnockedOut { racer: 0 }, RaceEvent::Over]);
    }

    #[test]
    fn a_firm_press_changes_one_lane_once() {
        let mut lane = Lane::default();
        lane.update(0.9);
        assert_eq!(lane.index, 1);
        lane.update(0.9);
        assert_eq!(lane.index, 1, "held: no second change");
        lane.update(0.0);
        lane.update(-0.9);
        assert_eq!(lane.index, 0);
    }

    #[test]
    fn a_light_touch_does_nothing_and_the_lanes_are_bounded() {
        let mut lane = Lane::default();
        lane.update(0.4);
        assert_eq!(lane.index, 0);
        for _ in 0..4 {
            lane.update(0.0);
            lane.update(1.0);
        }
        assert_eq!(lane.index, MAX_LANE);
    }

    #[test]
    fn the_aim_is_ahead_of_the_car_along_the_strip_in_its_lane() {
        let start = Vec3::new(0.0, 5.0, 0.0);
        let finish = Vec3::new(0.0, 5.0, 400.0);
        let aim = aim_point(start, finish, Vec3::new(1.0, 5.0, 100.0), 0);
        assert_eq!((aim.x, aim.z), (0.0, 100.0 + LOOK_AHEAD));
        let right = aim_point(start, finish, Vec3::new(1.0, 5.0, 100.0), 1);
        assert!((right.x - LANE_WIDTH).abs() < 1e-4, "right of a strip that runs along +z is +x: {right}");
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;
    use blackbox_roads::{Zone, zone};

    #[test]
    fn drag_lane_changes_use_the_travel_profile_and_its_barriers() {
        let lane = |kind, offset| Zone { kind, width: 4.0, offset };
        let mut road = RoadProfile {
            middle: 2,
            zones: vec![
                lane(zone::TRAFFIC, 6.0),
                lane(zone::TRAFFIC, 2.0),
                lane(zone::CURB_MEDIAN, 0.0),
                lane(zone::TRAFFIC, 3.5),
                lane(zone::TRAFFIC, 7.5),
                lane(zone::TRAFFIC, 11.5),
            ],
        };
        assert_eq!(lane_offset(&road, 8.0, 0), Some(7.5));
        assert_eq!(lane_offset(&road, 7.5, 1), Some(11.5));
        assert_eq!(lane_offset(&road, 11.5, 1), Some(11.5));
        assert_eq!(lane_offset(&road, 3.5, -1), Some(-2.0));
        road.zones[2].kind = zone::BARRIER;
        assert_eq!(lane_offset(&road, 3.5, -1), Some(3.5));
    }
}
