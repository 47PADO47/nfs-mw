//! The junction turn a traffic cursor is going to make, known before it gets there.
//!
//! The cursor itself only chooses an exit when it reaches the junction, a second or two before the car does. A driver
//! that wants to signal, or to give way, has to know earlier. [`RoadNav::turn_ahead`] draws the exit with the same rules
//! as the cursor and leaves the choice for it to take. This is an extension: a caller that never asks gets a cursor that
//! behaves as before.

use glam::Vec3;

use super::next::{Step, leaving_from};
use super::{NavKind, RandomSource, RoadNav, SplitMix};
use crate::{Bezier, MIN_CHORD, NodeInd, RoadNetwork, centre_line, flags, right_of};

/// Plain segments looked through for the next junction.
const MAX_HOPS: usize = 8;
/// How often an exit is drawn again for a car that would turn left out of an outer lane, across the lane beside it.
const REDRAWS: usize = 4;
/// A bend sharper than this (radians) is a turn wherever it is: 40 degrees.
const SHARP: f32 = 0.70;
/// A road that leaves at a smaller angle than [`SHARP`] is a turn when it bends more than this (15 degrees) and
/// another way out goes straighter by [`STRAIGHTER`] (10 degrees).
const SLIGHT: f32 = 0.26;
const STRAIGHTER: f32 = 0.17;
/// Where a turn's path is sampled on the connector (progress) and on the road behind it (metres).
const CONNECTOR_SAMPLES: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
const EXIT_SAMPLES: [f32; 3] = [4.0, 9.0, 14.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnSide {
    Left,
    Right,
}

/// An exit chosen before the cursor reached it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Planned {
    pub segment: u16,
    pub node_ind: NodeInd,
    pub step: Step,
}

/// The way a car takes through a junction.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    /// The plain road the junction is entered from, and the node it ends at.
    pub segment: u16,
    pub node: u16,
    /// The decision segment through the junction.
    pub connector: u16,
    /// Unit directions of travel, in the horizontal plane, on the road before and the road behind.
    pub heading_in: Vec3,
    pub heading_out: Vec3,
    /// The side a driver signals, `None` when the way goes straight on.
    pub side: Option<TurnSide>,
    /// Points of the lane through the junction and on for a few metres of the next road.
    pub path: Vec<Vec3>,
    /// The first point of `path` on the road behind the junction.
    pub exit_from: usize,
}

impl Turn {
    /// Where the lane enters the junction.
    pub fn entry(&self) -> Vec3 {
        self.path[0]
    }
}

fn chord(line: &Bezier) -> f32 {
    line.start().distance(line.end()).max(MIN_CHORD)
}

fn planar(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or_zero()
}

/// The angle from `from` to `to` (unit, horizontal), positive to the right.
fn angle(from: Vec3, to: Vec3) -> f32 {
    to.dot(right_of(from)).atan2(to.dot(from))
}

/// The side to signal for a way that bends by `angle` when the other ways out bend by `others`. With no other way it is a
/// bend of the road, however sharp.
fn side_of(angle: f32, others: impl Iterator<Item = f32>) -> Option<TurnSide> {
    let straightest = others.map(f32::abs).fold(f32::INFINITY, f32::min);
    let turns = straightest.is_finite()
        && (angle.abs() > SHARP || (angle.abs() > SLIGHT && straightest < angle.abs() - STRAIGHTER));
    turns.then_some(match angle > 0.0 {
        true => TurnSide::Right,
        false => TurnSide::Left,
    })
}

impl RoadNav {
    /// A cursor on the same lane without the trail and the path, to look ahead with.
    fn probe(&self) -> RoadNav {
        let mut probe = RoadNav::new(self.kind, self.lane_type, self.filter);
        (probe.segment, probe.node_ind, probe.lane) = (self.segment, self.node_ind, self.lane);
        probe
    }

    /// The exit already chosen for the end of the segment the cursor is on.
    pub(super) fn planned_step(&self) -> Option<Step> {
        let planned = self.planned?;
        (planned.segment == self.segment && planned.node_ind == self.node_ind).then_some(planned.step)
    }

    /// The turn at the next junction when the lane reaches it within `reach` metres of the cursor. The exit is drawn from
    /// `rng` the first time and the cursor takes that exit when it gets there. `None` with no junction in reach, at a dead
    /// end, and for a cursor that is not a traffic cursor.
    pub fn turn_ahead(&mut self, net: &RoadNetwork, reach: f32, rng: &mut impl RandomSource) -> Option<Turn> {
        if self.kind != NavKind::Traffic || self.dead_end {
            return None;
        }
        let mut probe = self.probe();
        let mut distance = (1.0 - self.t) * chord(self.lane_line());
        for _ in 0..MAX_HOPS {
            if distance > reach {
                return None;
            }
            let node = net.segment(probe.segment).nodes[probe.node_ind];
            let continues = net.plain_segment_at(node, probe.segment).is_some();
            probe.planned = self.planned.filter(|_| !continues);
            if !continues {
                let (step, turn) = probe.choose_exit(net, rng)?;
                self.planned = Some(Planned { segment: probe.segment, node_ind: probe.node_ind, step });
                return Some(turn);
            }
            let step = probe.next_segment(net, Vec3::ZERO, rng);
            let Step::To { segment, node_ind, lane } = step else { return None };
            probe.place(net, segment, node_ind, lane, 0.0);
            distance += chord(probe.lane_line());
        }
        None
    }

    /// Draws the exit of the junction ahead. The original's traffic turns left from any lane; a car that takes its time to
    /// signal does so from the lane at the centre when it has another way to go.
    fn choose_exit(&self, net: &RoadNetwork, rng: &mut impl RandomSource) -> Option<(Step, Turn)> {
        let outer = self.traffic_nth(net) > 0;
        let mut chosen = None;
        for _ in 0..REDRAWS {
            let step = self.next_segment(net, Vec3::ZERO, rng);
            let Step::To { segment, node_ind, lane } = step else { return None };
            let turn = turn_through(net, self, segment, node_ind, lane)?;
            let crosses = outer && turn.side == Some(TurnSide::Left);
            chosen = Some((step, turn));
            if !crosses || self.planned_step().is_some() {
                break;
            }
        }
        chosen
    }

    /// The turn of the junction the cursor is in now, for a caller that may not choose the exit early.
    pub fn turn_taken(&self, net: &RoadNetwork) -> Option<Turn> {
        let seg = net.segment(self.segment);
        if self.kind != NavKind::Traffic || !seg.is_decision() {
            return None;
        }
        let node = seg.nodes[1 - self.node_ind];
        let mut before = self.probe();
        before.segment = net.plain_segment_at(node, self.segment)?;
        before.node_ind = 1 - leaving_from(net.segment(before.segment), node);
        turn_through(net, &before, self.segment, self.node_ind, self.lane)
    }
}

/// The turn of a cursor `before` the junction that goes on along `connector`.
fn turn_through(net: &RoadNetwork, before: &RoadNav, connector: u16, node_ind: NodeInd, lane: usize) -> Option<Turn> {
    let node = net.segment(before.segment).nodes[before.node_ind];
    let heading_in = planar(centre_line(net, before.segment, before.node_ind).tangent(1.0));
    let leaves =
        |far: u16, exit: u16| planar(centre_line(net, exit, leaving_from(net.segment(exit), far)).tangent(0.0));
    let mut probe = before.probe();
    probe.place(net, connector, node_ind, lane, 0.0);
    let mut path = CONNECTOR_SAMPLES.map(|t| probe.lane_line().position(t)).to_vec();
    let exit_from = path.len();
    let far = net.segment(connector).nodes[node_ind];
    // The road behind a connector is a plain one, so nothing is drawn here.
    let Step::To { segment: exit, node_ind, lane } = probe.next_segment(net, Vec3::ZERO, &mut SplitMix(0)) else {
        return None;
    };
    let heading_out = leaves(far, exit);
    probe.place(net, exit, node_ind, lane, 0.0);
    let length = chord(probe.lane_line());
    path.extend(EXIT_SAMPLES.iter().filter(|&&m| m < length).map(|m| probe.lane_line().position(m / length)));
    // Every road at the junction counts, one that traffic may not enter too: the driver still turns there.
    let others = net.node(node).segments.iter().filter_map(|&other| {
        let road = net.segment(other);
        if other == connector || !road.is_decision() || road.has(flags::SHORTCUT) {
            return None;
        }
        let far = road.other_node(node)?;
        Some(angle(heading_in, leaves(far, net.plain_segment_at(far, other)?)))
    });
    let side = side_of(angle(heading_in, heading_out), others);
    Some(Turn { segment: before.segment, node, connector, heading_in, heading_out, side, path, exit_from })
}
