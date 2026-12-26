//! Where the chase puts its next cop: a walk along the cop roads from the player's seek-ahead point, and a disc ahead of the
//! player when that fails. Spec: `docs/specs/ai-pursuit-cops.md` section 3.4, `docs/provenance/ai-pursuit-cop-fleet.md`.
//!
//! The original (`SpawnPursuitIVehicle`) takes the point its target will reach in about 7.8 s along the road (the seek-ahead
//! position), turns the vector from there back to the target by 60 degrees to a random side, and walks that far along the
//! cop roads from the seek-ahead point, steering at junctions by the turned vector. The spot must pass the spawn window
//! from the camera, the no-cop-spawn zones and the 40 m spacing; then the cop reverses the road cursor. When no spot
//! comes of it, a point 200 m ahead of the target along its travel plus a random point of a disc of radius 190 m is snapped
//! to the cop roads along the target's travel direction and checked the same way.

use blackbox_pursuit::spawn_rules::{disc_point, fallback_centre, rotate_in_xz, seek_ahead_distance, side_angle};
use blackbox_roads::{Body, LaneType, NavKind, RandomSource, RoadNav, RoadNetwork, SegmentFilter};
use glam::Vec3;

use super::TrafficWorld;

/// How far ahead of its target a race puts a chase cop, metres along the course: the least spawn distance and 80 m.
const RACE_AHEAD: f32 = 230.0;
/// How far from the course the target may be for the course to place the cop: the reach of a road search.
const COURSE_REACH: f32 = blackbox_roads::SEARCH_RADIUS;

/// Whether cops consider a segment of the road graph (`ShouldCopsConsider`).
fn cops_consider(net: &RoadNetwork, segment: u16) -> bool {
    SegmentFilter { cop: true, ..SegmentFilter::default() }.allows(net.segment(segment))
}

impl TrafficWorld {
    /// The points a chase cop may be put at, best first: the end of the walk from the seek-ahead point (when the roads give
    /// one) and the fallback point. The caller takes the first that passes its checks.
    #[cfg(test)]
    pub(super) fn chase_spawn_points(&mut self, player: &Body) -> Vec<Vec3> {
        self.chase_spawn_placements(player).into_iter().map(|(at, _)| at).collect()
    }

    #[cfg(test)]
    pub(super) fn chase_spawn_placements(&mut self, player: &Body) -> Vec<(Vec3, Vec3)> {
        let mut points = Vec::with_capacity(2);
        points.extend(self.seek_spawn_cursor(player, 0.0).map(|nav| (nav.position, nav.forward)));
        points.push(self.fallback_spawn_point(player));
        points
    }

    fn fallback_spawn_point(&mut self, player: &Body) -> (Vec3, Vec3) {
        let forward = Vec3::new(player.forward.x, 0.0, player.forward.y);
        let centre = fallback_centre(player.position, player.velocity, forward);
        let (angle_roll, radius_roll) = (self.rng.police.next_f32(), self.rng.police.next_f32());
        let velocity = Vec3::new(player.velocity.x, 0.0, player.velocity.z);
        let forward = match velocity.length() < 1.0 {
            true => forward,
            false => velocity.normalize_or_zero(),
        };
        (disc_point(centre, angle_roll, radius_roll), forward)
    }

    /// The fallback is sampled only after the seek cursor or its placement checks failed.
    pub(super) fn fallback_spawn_cursor(&mut self, player: &Body) -> Option<RoadNav> {
        let (point, forward) = self.fallback_spawn_point(player);
        let filter = SegmentFilter { cop: true, ..SegmentFilter::default() };
        let mut nav = RoadNav::new(NavKind::Direction, LaneType::Cop, filter);
        nav.init_at_point(&self.network, &self.index, point, forward, false).then_some(nav)
    }

    /// The spot of a chase cop while a race with a course runs: 230 m ahead of the target along the course, heading the
    /// way the course runs, whichever way the target faces. `None` when the target is not on the course. The cop is
    /// not turned round: the field comes up behind it (`docs/specs/ai-pursuit-cops.md` section 3.5).
    pub(super) fn race_spawn_cursor(&self, target: &Body) -> Option<RoadNav> {
        let course = self.race_course.as_deref()?;
        let here = course.locate(&self.network, target.position, 0..course.legs.len())?;
        if here.gap > COURSE_REACH {
            return None;
        }
        let (at, forward) = course.point_at(&self.network, here.distance + RACE_AHEAD)?;
        let mut nav = RoadNav::new(NavKind::Direction, LaneType::Cop, SegmentFilter::default());
        if !nav.init_at_point(&self.network, &self.index, at, forward, false) {
            return None;
        }
        nav.filter.cop = cops_consider(&self.network, nav.segment);
        Some(nav).filter(|nav| nav.position.is_finite())
    }

    /// What the chase waits for: the cops it wants, its timer, and where the course would put the next one from `at`.
    #[cfg(test)]
    pub(in crate::scenes::world::ai) fn next_cop_diagnostic(&self, at: Vec3) -> String {
        let patrols = format!(
            "patrols {} share {} begin {} spawning {} models {}",
            self.patrols_wanted(),
            self.cop_share,
            self.police.can_begin(),
            self.cops.spawning_enabled(),
            self.cop_models.len()
        );
        let Some(pursuit) = self.pursuit.as_ref() else { return patrols };
        let wanted = pursuit.wanted(self.police.settings(), false);
        let wave: Vec<_> = pursuit.wave().collect();
        let gap = self
            .race_course
            .as_deref()
            .and_then(|course| course.locate(&self.network, at, 0..course.legs.len()))
            .map(|here| here.gap);
        let forward = glam::Vec2::Y;
        let body = Body { position: at, velocity: Vec3::ZERO, forward, half_width: 1.0, half_length: 2.0 };
        let spot = self.race_spawn_cursor(&body).map(|nav| self.cops.window_gap(nav.position, at));
        format!("{patrols} wanted {wanted} of {wave:?}, course {} gap {gap:?} spot {spot:?}", self.race_places_cops())
    }

    /// Whether a race's course places the chase's cops now.
    pub(super) fn race_places_cops(&self) -> bool {
        let context = self.police.pursuit_context();
        let own_rules = context.pursuit_event || context.challenge || context.final_pursuit;
        context.racing && !own_rules && self.race_course.is_some()
    }

    /// The point the player will reach in a few seconds along the cop roads (`GetSeekAheadPosition`).
    pub(super) fn reinforcement_seek(&mut self, player: &Body) -> Option<Vec3> {
        if let Some(road) = self.target_road.observation() {
            return Some(road.seek);
        }
        let forward = Vec3::new(player.forward.x, 0.0, player.forward.y);
        let mut nav = RoadNav::new(NavKind::Direction, LaneType::Cop, SegmentFilter::default());
        if !nav.init_at_point(&self.network, &self.index, player.position, forward, false) {
            return None;
        }
        nav.filter.cop = cops_consider(&self.network, nav.segment);
        let ahead = seek_ahead_distance(player.velocity.length());
        nav.advance(&self.network, ahead, Vec3::ZERO, &mut self.rng.police);
        Some(nav.position)
    }

    /// The end of the walk: from the seek-ahead point, as far as the target is from it and `further` metres more, along the
    /// cop roads in the direction of the vector back to the target turned by 60 degrees to a random side. The original
    /// walks no further; a scaled F8 wave walks on to find room for its next cop **[ours]**.
    pub(super) fn seek_spawn_cursor(&mut self, player: &Body, further: f32) -> Option<RoadNav> {
        let seek = self.reinforcement_seek(player)?;
        let back = player.position - seek;
        let distance = back.length() + further;
        let toward = rotate_in_xz(back, side_angle(self.rng.police.next_f32()));
        let mut nav =
            RoadNav::new(NavKind::Direction, LaneType::Cop, SegmentFilter { cop: true, ..SegmentFilter::default() });
        if !nav.init_at_point(&self.network, &self.index, seek, toward, false) {
            return None;
        }
        nav.filter.cop = cops_consider(&self.network, nav.segment);
        nav.advance(&self.network, distance, toward, &mut self.rng.police);
        nav.reverse(&self.network);
        Some(nav).filter(|nav| nav.position.is_finite())
    }
}
