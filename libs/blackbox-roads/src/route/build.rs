//! Searching the legs of a route and putting them together.

use super::{Goal, Leg, Route, RouteStep};
use crate::closest_segment;
use crate::{
    Located, NodeInd, PathRequest, PathState, PathType, RoadNetwork, SegmentFilter, SegmentIndex, centre_line,
    find_path,
};

/// The road of one leg: its segments in order, where on the first one it starts and where on the last one its goal is
/// (stored-direction parameters).
#[derive(Debug, Clone, PartialEq)]
pub struct LegPath {
    pub segments: Vec<u16>,
    pub from_t: f32,
    pub goal: (u16, f32),
}

impl LegPath {
    /// Each segment of the leg with the end of it the leg heads to.
    pub fn headings<'a>(&'a self, net: &'a RoadNetwork) -> impl Iterator<Item = (u16, NodeInd)> + 'a {
        let at = move |i| heading(net, &self.segments, i, self.from_t, self.goal.1);
        self.segments.iter().enumerate().map(move |(i, &segment)| (segment, at(i)))
    }
}

/// Searches the road from `from` to `to` for `path_type`, starting the way `from` faces and arriving the way `to`
/// faces. `None` without a full path (a search that runs out of nodes is not a route).
pub fn build_leg(
    net: &RoadNetwork,
    index: &SegmentIndex,
    from: Goal,
    to: Goal,
    path_type: PathType,
) -> Option<LegPath> {
    let race = path_type == PathType::RaceRoute;
    let filter = SegmentFilter { open: race, no_decision: race, ..SegmentFilter::default() };
    let start = closest_segment(net, index, from.position, from.forward, if race { 1.0 } else { 0.0 }, filter)?;
    let end = closest_segment(net, index, to.position, to.forward, 0.0, filter)?;
    between(net, (from, start), (to, end), path_type)
}

/// As for path navigation, require the goal to be entered in its authored direction.
pub(super) fn between(
    net: &RoadNetwork,
    (from, start): (Goal, Located),
    (to, end): (Goal, Located),
    path_type: PathType,
) -> Option<LegPath> {
    let node = |hit: Located, heading: glam::Vec3| {
        let tangent = centre_line(net, hit.segment, 1).tangent(hit.t);
        net.segment(hit.segment).nodes[usize::from(heading.dot(tangent) >= 0.0)]
    };
    let path = find_path(
        net,
        &PathRequest {
            segment: start.segment,
            node: node(start, from.forward),
            may_turn_round: path_type != PathType::RaceRoute,
            goal_segment: end.segment,
            goal_node: Some(node(end, to.forward)),
            goal_position: to.position,
            path_type,
        },
    );
    (path.state == PathState::Full && !path.segments.is_empty()).then_some(LegPath {
        segments: path.segments,
        from_t: start.t,
        goal: (end.segment, end.t),
    })
}

impl Route {
    /// Search an alternative with the original leg's two crossings fixed. An
    /// adjacent connector at the same gate can lead down a different street.
    pub fn reroute_leg(&self, net: &RoadNetwork, index: usize) -> Option<LegPath> {
        let leg = self.legs.get(index)?;
        let first = self.steps.get(leg.steps.clone())?.first()?;
        let from_t = if first.node_ind == 1 { first.from_t } else { 1.0 - first.from_t };
        let locate = |(segment, t)| Located { segment, t, point: centre_line(net, segment, 1).position(t) };
        let from = locate((first.segment, from_t));
        let to = locate(leg.goal?);
        let filter = SegmentFilter { open: true, ..Default::default() };
        if !filter.allows(net.segment(from.segment)) || !filter.allows(net.segment(to.segment)) {
            return None;
        }
        between(net, (leg.from, from), (leg.to, to), PathType::RaceRoute)
    }
}

/// Puts a route together leg by leg.
#[derive(Debug)]
pub struct RouteBuilder<'a> {
    net: &'a RoadNetwork,
    route: Route,
}

impl<'a> RouteBuilder<'a> {
    pub fn new(net: &'a RoadNetwork) -> Self {
        Self { net, route: Route::default() }
    }

    /// Adds the leg from `from` to `to` along `path`, or as a missing leg (a straight line) with `None`.
    pub fn push(&mut self, from: Goal, to: Goal, path: Option<&LegPath>) {
        let leg = self.route.legs.len();
        let first = self.route.steps.len();
        let start = self.route.length;
        let mut length = 0.0;
        let mut goal = None;
        if let Some(path) = path.filter(|p| !p.segments.is_empty()) {
            let last = path.segments.len() - 1;
            for (i, &segment) in path.segments.iter().enumerate() {
                let node_ind = heading(self.net, &path.segments, i, path.from_t, path.goal.1);
                let travel = |stored: f32| if node_ind == 1 { stored } else { 1.0 - stored };
                let from_t = if i == 0 { travel(path.from_t) } else { 0.0 };
                let to_t = if i == last { travel(path.goal.1) } else { 1.0 };
                let step = RouteStep { segment, node_ind, from_t, to_t: to_t.max(from_t), start: start + length, leg };
                length += step.length(self.net);
                self.route.steps.push(step);
            }
            goal = Some(path.goal);
        }
        if goal.is_none() {
            length = from.position.distance(to.position);
        }
        let steps = first..self.route.steps.len();
        self.route.legs.push(Leg { from, to, steps, start, length, goal });
        self.route.length = start + length;
    }

    pub fn finish(self) -> Route {
        self.route
    }
}

/// The end of segment `i` of `segments` the route heads to: towards the segment after it, else away from the one
/// before it, else (a one-segment leg) from `from_t` towards `goal_t`.
fn heading(net: &RoadNetwork, segments: &[u16], i: usize, from_t: f32, goal_t: f32) -> NodeInd {
    let nodes = net.segment(segments[i]).nodes;
    if let Some(&next) = segments.get(i + 1) {
        return usize::from(net.segment(next).nodes.contains(&nodes[1]));
    }
    if let Some(&before) = i.checked_sub(1).and_then(|b| segments.get(b)) {
        return usize::from(net.segment(before).nodes.contains(&nodes[0]));
    }
    usize::from(goal_t >= from_t)
}
