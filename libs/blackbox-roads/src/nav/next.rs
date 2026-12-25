//! Choosing the segment after the one the cursor leaves.
//! Spec: `docs/specs/ai-road-network.md` (§4.2–§4.4).

use glam::Vec3;

use super::traffic_lanes::{forward_traffic_lanes, lane_from_curb, nth_from_centre, pick_lane, rightmost_entrance};
use super::{NavKind, RandomSource, RoadNav};
use crate::{RoadNetwork, RoadSegment, flags, travel_profile};

/// Below this squared length a target vector counts as none, and a junction exit is drawn at random.
const NO_TARGET: f32 = 0.01;

/// What the cursor does at the end of its segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// There is nowhere to go.
    Stay,
    To {
        segment: u16,
        node_ind: usize,
        lane: usize,
    },
}

/// The end of `segment` that touches `node`, as the `node_ind` of a cursor that leaves from `node`.
pub(super) fn leaving_from(seg: &RoadSegment, node: u16) -> usize {
    match seg.nodes[0] == node {
        true => 1,
        false => 0,
    }
}

impl RoadNav {
    pub(super) fn next_segment(&self, net: &RoadNetwork, toward: Vec3, rng: &mut impl RandomSource) -> Step {
        if let Some(step) = self.planned_step() {
            return step;
        }
        match self.kind {
            NavKind::Traffic => self.next_traffic(net, toward, rng),
            NavKind::Direction => self.next_direction(net, toward),
            NavKind::Path => self.next_path(net, toward),
        }
    }

    /// Whether a cursor of this kind may enter `segment` leaving from `node`.
    pub(super) fn may_enter(&self, net: &RoadNetwork, segment: u16, node: u16) -> bool {
        let seg = net.segment(segment);
        if !self.filter.allows(seg) {
            return false;
        }
        !(seg.is_one_way() && seg.nodes[0] != node)
    }

    /// The traffic lane position (from the centre) of the lane the cursor is in at the end of its segment.
    pub(super) fn traffic_nth(&self, net: &RoadNetwork) -> usize {
        let end = travel_profile(net, self.segment, self.node_ind, true);
        nth_from_centre(&end, self.lane).unwrap_or(0)
    }

    fn next_traffic(&self, net: &RoadNetwork, toward: Vec3, rng: &mut impl RandomSource) -> Step {
        let current = net.segment(self.segment);
        let node = current.nodes[self.node_ind];
        if net.node(node).segments.len() < 2 {
            return Step::Stay;
        }
        let nth = self.traffic_nth(net);
        // A plain road that goes on is followed whatever its flags, and before any connector at the same node.
        if let Some(next) = net.plain_segment_at(node, self.segment) {
            let node_ind = leaving_from(net.segment(next), node);
            let end = travel_profile(net, next, node_ind, true);
            return Step::To { segment: next, node_ind, lane: pick_lane(&end, nth, false) };
        }
        match toward.length_squared() > NO_TARGET {
            true => self.exit_toward(net, node, nth, toward),
            false => self.random_exit(net, node, nth, rng),
        }
    }

    /// The connectors a traffic car may take at `node`, each with the node it ends at and the plain road behind it:
    /// traffic is allowed on both.
    pub(super) fn traffic_exits<'a>(
        &'a self,
        net: &'a RoadNetwork,
        node: u16,
    ) -> impl Iterator<Item = (u16, u16, u16)> + 'a {
        let allowed = |segment: u16| !net.segment(segment).has(flags::NO_TRAFFIC);
        net.node(node).segments.iter().filter_map(move |&connector| {
            if connector == self.segment || !allowed(connector) {
                return None;
            }
            let far = net.segment(connector).other_node(node)?;
            let exit = net.plain_segment_at(far, connector).filter(|&exit| allowed(exit))?;
            Some((connector, far, exit))
        })
    }

    /// With a target: the connector whose road behind it points most nearly the target's way. The lane is counted
    /// from the curb, by the car's own place on the road it leaves, when the connector is the rightmost way onto
    /// that road.
    fn exit_toward(&self, net: &RoadNetwork, node: u16, nth: usize, toward: Vec3) -> Step {
        let mut best = None;
        let mut best_dot = -1.0;
        for (connector, far, exit) in self.traffic_exits(net, node) {
            let ends = net.segment(exit).nodes;
            let stored = (net.node(ends[1]).position - net.node(ends[0]).position).normalize_or_zero();
            let dot = toward.dot(if far == ends[0] { stored } else { -stored });
            if dot >= best_dot {
                (best, best_dot) = (Some((connector, far, exit)), dot);
            }
        }
        let Some((connector, far, exit)) = best else { return Step::Stay };
        let node_ind = leaving_from(net.segment(connector), node);
        let end = travel_profile(net, connector, node_ind, true);
        let here = forward_traffic_lanes(&travel_profile(net, self.segment, self.node_ind, true)).len();
        let lane = match rightmost_entrance(net, far, exit) == Some(connector) {
            true => lane_from_curb(&end, here as isize - nth as isize - 1),
            false => pick_lane(&end, nth, false),
        };
        Step::To { segment: connector, node_ind, lane }
    }

    /// Without a target: one of the connectors whose road is not one-way against the car and has a traffic lane its
    /// way, drawn at random. On the rightmost way onto a road the lane is counted from the curb of the new road, and
    /// a car that would not land in the curb lane takes the next connector in the list instead.
    fn random_exit(&self, net: &RoadNetwork, node: u16, nth: usize, rng: &mut impl RandomSource) -> Step {
        struct Candidate {
            step: Step,
            last_resort: bool,
        }
        let mut candidates = Vec::new();
        for (connector, far, exit) in self.traffic_exits(net, node) {
            let road = net.segment(exit);
            if road.is_one_way() && road.nodes[0] != far {
                continue;
            }
            let node_ind = leaving_from(net.segment(connector), node);
            let end = travel_profile(net, connector, node_ind, true);
            let lanes = end.traffic_count(true);
            if lanes == 0 {
                continue;
            }
            let from_curb = lanes as isize - nth as isize - 1;
            let (lane, last_resort) = match rightmost_entrance(net, far, exit) == Some(connector) {
                true => (lane_from_curb(&end, from_curb), from_curb > 0),
                false => (pick_lane(&end, nth, false), false),
            };
            candidates.push(Candidate { step: Step::To { segment: connector, node_ind, lane }, last_resort });
        }
        let pick = match candidates.len() {
            0 => return Step::Stay,
            1 => 0,
            count => {
                let first = rng.index(count);
                match candidates[first].last_resort {
                    true => (first + 1) % count,
                    false => first,
                }
            }
        };
        candidates[pick].step
    }
}
