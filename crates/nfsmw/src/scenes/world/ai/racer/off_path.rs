//! Non-pursuit off-path recovery: `docs/specs/ai-driver-speed-skill.md`, section 1.

use blackbox_roads::{
    Body, LegPath, NavKind, NodeInd, RoadNav, RoadNetwork, Route, SegmentIndex, Trail, centre_line,
    closest_segment_among, update_occluded_position,
};
use glam::Vec3;

use super::RacerState;

/// How far outside the corridor of its road a car must be, metres, before another road is looked for.
const OUT_OF_BOUNDS: f32 = 2.0;

/// The roads of a race, for the racer on leg `leg` of `route`: its route and every way through the forks.
#[derive(Clone, Copy)]
pub(super) struct RaceRoads<'a> {
    pub route: &'a Route,
    pub leg: usize,
    pub alternatives: &'a [(usize, LegPath)],
}

impl<'a> RaceRoads<'a> {
    /// Even across a missing leg the rest of the race still constrains recovery.
    pub fn of(route: Option<&'a Route>, leg: Option<usize>, alternatives: &'a [(usize, LegPath)]) -> Option<Self> {
        let (route, leg) = (route?, leg?);
        route.legs.get(leg)?;
        Some(Self { route, leg, alternatives })
    }

    /// The way the race runs along `segment`, on the leg nearest the racer's; `None` off the race's roads.
    fn heading(&self, net: &RoadNetwork, segment: u16) -> Option<NodeInd> {
        let steps =
            self.route.steps.iter().filter(|step| step.segment == segment).map(|step| (step.leg, step.node_ind));
        let ways = self.alternatives.iter().filter(|(_, path)| path.segments.contains(&segment));
        let branches = ways.flat_map(|(leg, path)| path.headings(net).map(move |(s, node)| (*leg, s, node)));
        let branches = branches.filter(|&(_, s, _)| s == segment).map(|(leg, _, node)| (leg, node));
        steps.chain(branches).min_by_key(|(leg, _)| leg.abs_diff(self.leg)).map(|(_, node)| node)
    }
}

impl RacerState {
    /// Look up the road near the recorded point across the whole race, including branches.
    /// Use the old heading to break nearby-road ties and the race's direction for placement.
    pub fn race_spot(
        &self,
        net: &RoadNetwork,
        index: &SegmentIndex,
        near: Vec3,
        heading: Vec3,
    ) -> Option<(Vec3, Vec3)> {
        let race = RaceRoads::of(self.route.as_deref(), self.leg, &self.alternatives)?;
        race.reset_lane(net, index, near, heading)
    }
}

impl RaceRoads<'_> {
    fn reset_lane(&self, net: &RoadNetwork, index: &SegmentIndex, near: Vec3, heading: Vec3) -> Option<(Vec3, Vec3)> {
        let filter = blackbox_roads::SegmentFilter { no_decision: true, ..Default::default() };
        let mut nav = RoadNav::new(NavKind::Direction, blackbox_roads::LaneType::Reset, filter);
        self.place(net, index, &mut nav, near, heading, false)?;
        let _ = nav.snap_offset_at(net, near);
        ((nav.position.y - near.y).abs() <= 6.0).then_some((nav.position, nav.forward))
    }

    /// The car's nose helps choose the road. The race sets the direction on that road.
    pub(super) fn place(
        &self,
        net: &RoadNetwork,
        index: &SegmentIndex,
        nav: &mut RoadNav,
        near: Vec3,
        heading: Vec3,
        centre: bool,
    ) -> Option<()> {
        let road = closest_segment_among(net, index, near, heading, 1.0, |s| {
            nav.filter.allows(net.segment(s)) && self.heading(net, s).is_some()
        })?;
        let tangent = centre_line(net, road.segment, 1).tangent(road.t);
        let forward = if self.heading(net, road.segment)? == 1 { tangent } else { -tangent };
        nav.init_at_segment(net, road.segment, road.t, near, forward, centre);
        Some(())
    }
}

/// A cursor on the nearest road to the car when it has left its own road and is nearer to being on that one. In a race
/// only the race's roads count (`race`), driven the way the race runs; without one, any road.
pub(super) fn candidate(
    net: &RoadNetwork,
    index: &SegmentIndex,
    nav: &RoadNav,
    car: &Body,
    race: Option<RaceRoads<'_>>,
) -> Option<RoadNav> {
    let trail = nav.trail()?;
    let (current, out_of_bounds) = corridor(trail, nav, car)?;
    if out_of_bounds <= OUT_OF_BOUNDS {
        return None;
    }
    let heading = Vec3::new(car.forward.x, 0.0, car.forward.y);
    let near = closest_segment_among(net, index, car.position, heading, 1.0, |segment| {
        nav.filter.allows(net.segment(segment)) && race.is_none_or(|race| race.heading(net, segment).is_some())
    })?;
    let known = nav.path.contains(&near.segment)
        || trail.cookies().iter().skip(current).any(|cookie| cookie.segment == near.segment);
    if known || net.segment(near.segment).is_decision() {
        return None;
    }
    let heading = match race.and_then(|race| race.heading(net, near.segment)) {
        Some(1) => centre_line(net, near.segment, 1).tangent(near.t),
        Some(_) => -centre_line(net, near.segment, 1).tangent(near.t),
        None => heading,
    };
    let mut fresh = RoadNav::new(NavKind::Direction, nav.lane_type, nav.filter);
    fresh.half_width = nav.half_width;
    fresh.init_at_segment(net, near.segment, near.t, car.position, heading, false);
    // The accepted cursor is seated in a valid lane, keeping the car's lateral position (`ai-road-network.md` §3).
    let _ = fresh.snap_offset_at(net, car.position);
    fresh.enable_trail(net);
    let (_, fresh_out_of_bounds) = corridor(fresh.trail()?, &fresh, car)?;
    (fresh_out_of_bounds < out_of_bounds).then_some(fresh)
}

/// The piece of `trail` the car is on, and how far outside its corridor the car is.
fn corridor(trail: &Trail, nav: &RoadNav, car: &Body) -> Option<(usize, f32)> {
    let none = [] as [Body; 0];
    let place = update_occluded_position(trail, car, nav.position, nav.forward, none, false, nav.half_width)?;
    Some((place.current_index, place.out_of_bounds))
}

#[cfg(test)]
mod tests {
    use blackbox_roads::{LaneType, PathType, SegmentFilter, SplitMix};
    use glam::Vec2;

    use super::*;
    use crate::scenes::world::race::test_roads::{network, route};

    fn car(position: Vec3) -> Body {
        Body { position, velocity: Vec3::Z * 10.0, forward: Vec2::Y, half_width: 1.0, half_length: 2.0 }
    }

    fn road(net: &RoadNetwork) -> RoadNav {
        let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
        nav.init_at_segment(net, 0, 0.5, Vec3::new(1.0, 0.0, 50.0), Vec3::Z, false);
        nav.enable_trail(net);
        nav.follow(net, vec![0, 1], None, PathType::RaceRoute);
        nav.advance(net, 20.0, Vec3::Z, &mut SplitMix(1));
        nav
    }

    #[test]
    fn outside_a_race_a_car_on_the_side_street_reacquires_its_closer_road() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let nav = road(&net);
        let body = car(Vec3::new(60.0, 0.0, 100.0));
        let fresh = candidate(&net, &index, &nav, &body, None).expect("the car left the main-road corridor");
        assert_eq!(fresh.segment, 2);
        assert!(fresh.position.distance(body.position) < 6.0);
        assert!(fresh.trail().is_some());
    }

    #[test]
    fn leaving_the_centre_line_does_not_replace_a_segment_already_on_the_path() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let nav = road(&net);
        assert!(candidate(&net, &index, &nav, &car(Vec3::new(20.0, 0.0, 60.0)), None).is_none());
    }

    #[test]
    fn a_recent_trail_segment_is_not_reacquired_even_after_the_path_moves_on() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let mut nav = road(&net);
        nav.advance(&net, 70.0, Vec3::Z, &mut SplitMix(1));
        nav.path = vec![1];
        assert!(nav.trail().unwrap().cookies().iter().any(|cookie| cookie.segment == 0));
        assert!(candidate(&net, &index, &nav, &car(Vec3::new(12.0, 0.0, 80.0)), None).is_none());
    }

    #[test]
    fn a_reset_can_find_a_different_race_leg_but_never_the_nearby_side_street() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let route = route(&net, &index);
        let roads = RaceRoads { route: &route, leg: 1, alternatives: &[] };
        for y in [-6.0, 0.0, 6.0] {
            let (at, forward) = roads.reset_lane(&net, &index, Vec3::new(1.0, y, 20.0), -Vec3::Z).unwrap();
            assert!(forward.z > 0.99 && (at.z - 20.0).abs() < 1.0);
        }
        for y in [-6.1, 6.1] {
            assert!(roads.reset_lane(&net, &index, Vec3::new(1.0, y, 20.0), -Vec3::Z).is_none());
        }
        assert!(roads.reset_lane(&net, &index, Vec3::new(60.0, 0.0, 100.0), Vec3::X).is_none());
    }

    #[test]
    fn in_a_race_a_side_street_is_no_way_out_but_a_way_through_a_fork_is() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let nav = road(&net);
        let route = route(&net, &index);
        let body = car(Vec3::new(60.0, 0.0, 100.0));
        let race = RaceRoads { route: &route, leg: 0, alternatives: &[] };
        assert!(candidate(&net, &index, &nav, &body, Some(race)).is_none(), "the side street is not in the race");
        // A way that comes back along the side street: the cursor heads the way that branch runs, not the way the car faces.
        let back = [(0, LegPath { segments: vec![2, 1], from_t: 1.0, goal: (1, 0.5) })];
        let mut body = body;
        body.forward = Vec2::X;
        let race = RaceRoads { alternatives: &back, ..race };
        let fresh = candidate(&net, &index, &nav, &body, Some(race)).expect("the branch is in the race");
        assert_eq!((fresh.segment, fresh.node_ind), (2, 0));
    }

    #[test]
    fn a_gap_in_the_route_does_not_open_a_side_street_for_recovery() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let mut route = route(&net, &index);
        route.legs[0].steps = 0..0;
        assert!(route.legs[0].missing());
        let race = RaceRoads::of(Some(&route), Some(0), &[]);
        let body = car(Vec3::new(60.0, 0.0, 100.0));
        assert!(candidate(&net, &index, &road(&net), &body, race).is_none());
    }

    #[test]
    fn a_junction_connector_is_not_taken() {
        let mut net = network();
        net.segments[2].flags = blackbox_roads::flags::DECISION;
        let index = SegmentIndex::build(&net);
        let nav = road(&net);
        assert!(candidate(&net, &index, &nav, &car(Vec3::new(60.0, 0.0, 100.0)), None).is_none());
    }
}
