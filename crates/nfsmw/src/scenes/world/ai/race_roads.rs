//! The roads of a race: while a race with a finish line runs, ambient traffic appears on these segments only.
//! Spec: `docs/specs/traffic-race-population.md` section 1.

use std::collections::BTreeSet;

use blackbox_roads::{
    ActiveBarrier, Goal, LaneType, LegPath, NavKind, RoadNav, Route, SegmentFilter, SplitMix, closest_segment, flags,
};
use glam::Vec3;

use super::TrafficWorld;

#[cfg(test)]
mod probe_count;

/// How far past its last point the race's road goes on (metres), and the step it is walked in.
const PAST_THE_END: usize = 100;
const WALK_STEP: f32 = 1.0;

/// The segments that belong to the race that runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RaceRoads(BTreeSet<u16>);

/// One original leg and the successive alternatives found by closing
/// the first shortcut in the previous path. The last is the main road.
pub(in crate::scenes::world) struct RaceBranches {
    pub legs: Vec<usize>,
    pub choices: Vec<(Vec<usize>, LegPath)>,
    pub main: LegPath,
}

impl RaceRoads {
    pub(super) fn contains(&self, segment: u16) -> bool {
        self.0.contains(&segment)
    }
}

impl TrafficWorld {
    /// Keeps ambient traffic on `route`, the roads of its shortcuts (`detours`) and the road just past its end. `None`, or a
    /// route no leg of which was found, lifts the rule: a failed search must not leave the race without traffic.
    pub fn set_race_roads<'a>(&mut self, route: Option<&Route>, detours: impl IntoIterator<Item = &'a LegPath>) {
        self.race_roads = None;
        self.race_course = None;
        let Some(route) = route.filter(|route| !route.steps.is_empty()) else { return };
        self.race_course = Some(std::rc::Rc::new(route.clone()));
        let mut roads: BTreeSet<u16> = route.steps.iter().map(|step| step.segment).collect();
        roads.extend(detours.into_iter().flat_map(|path| path.segments.iter().copied()));
        if let Some(end) = route.legs.last().map(|leg| leg.to) {
            self.walk_past(end.position, end.forward, &mut roads);
        }
        log::info!("traffic: {} road segment(s) belong to the race", roads.len());
        self.race_roads = Some(RaceRoads(roads));
    }

    /// Mark each route before closing its first shortcut, then search again
    /// with the same gate crossings. Racers and ambient traffic use that same set.
    pub fn race_branches(&self, route: &Route, markers: &[Goal], lines: &[ActiveBarrier]) -> Vec<RaceBranches> {
        let mut shortcuts = std::collections::BTreeMap::new();
        for (i, marker) in markers.iter().enumerate() {
            if let Some(loc) = closest_segment(
                &self.network,
                &self.index,
                marker.position,
                marker.forward,
                1.0,
                SegmentFilter { no_decision: true, ..Default::default() },
            ) && let Some(road) = self.network.segment(loc.segment).road
            {
                shortcuts.insert(road, i);
            }
        }
        if shortcuts.is_empty() {
            return Vec::new();
        }
        let marker = |s: u16| {
            let road = self.network.segment(s).road?;
            shortcuts.get(&road).map(|&index| (road, index))
        };
        let mut branches = Vec::new();
        for (index, leg) in route.legs.iter().enumerate() {
            if !route.steps[leg.steps.clone()].iter().any(|step| marker(step.segment).is_some()) {
                continue;
            }
            let same = |other: &blackbox_roads::Leg| {
                leg.from == other.from
                    && leg.to == other.to
                    && leg.goal == other.goal
                    && route.steps[leg.steps.clone()].first().map(|s| (s.segment, s.from_t, s.node_ind))
                        == route.steps[other.steps.clone()].first().map(|s| (s.segment, s.from_t, s.node_ind))
            };
            if route.legs[..index].iter().any(same) {
                continue;
            }
            let Some(mut path) = route.leg_path(index) else { continue };
            let mut net = self.race_network(route, index, lines);
            let mut choices = Vec::new();
            let mut closed = BTreeSet::new();
            while let Some((road, _)) = path.segments.iter().copied().find_map(marker) {
                if !closed.insert(road) {
                    break;
                }
                for segment in net.segments.iter_mut().filter(|segment| segment.road == Some(road)) {
                    segment.flags |= flags::CROSSES_BARRIER;
                }
                let Some(next) = route.reroute_leg(&net, index) else { break };
                let required: BTreeSet<_> = path.segments.iter().copied().filter_map(marker).map(|(_, i)| i).collect();
                choices.push((required.into_iter().collect(), path));
                path = next;
            }
            if !choices.is_empty() {
                let legs = route.legs.iter().enumerate().filter_map(|(i, other)| same(other).then_some(i)).collect();
                branches.push(RaceBranches { legs, choices, main: path });
            }
        }
        branches
    }

    /// Adds the segments of the road that goes on from `position` the way `forward` points.
    fn walk_past(&self, position: Vec3, forward: Vec3, roads: &mut BTreeSet<u16>) {
        let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
        if !nav.init_at_point(&self.network, &self.index, position, forward, true) {
            return;
        }
        // This kind of cursor follows the road by direction and draws nothing: the world's streams stay as they are.
        let mut unused = SplitMix(0);
        roads.insert(nav.segment);
        for _ in 0..PAST_THE_END {
            nav.advance(&self.network, WALK_STEP, Vec3::ZERO, &mut unused);
            roads.insert(nav.segment);
        }
    }

    /// Whether ambient traffic may appear on `segment` now.
    pub(super) fn on_race_roads(&self, segment: u16) -> bool {
        self.race_roads.as_ref().is_none_or(|roads| roads.contains(segment))
    }
}
