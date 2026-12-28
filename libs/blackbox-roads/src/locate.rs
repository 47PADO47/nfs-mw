//! Finding the road segment closest to a point.
//! Spec: `docs/specs/ai-road-network.md` (§3.1).

use glam::Vec3;

use crate::lane::{centre_line, right_of, travel_profile};
use crate::{Bezier, RoadNetwork, SegmentIndex, flags};

/// Radius of the closest-segment search.
pub const SEARCH_RADIUS: f32 = 32.0;
/// Weight of the heading term.
const DIRECTION_WEIGHT: f32 = 10.0;
/// Initial best score.
const WORST_SCORE: f32 = 20_000.0;
/// Which segments a search may consider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SegmentFilter {
    /// Only segments where traffic is allowed.
    pub traffic: bool,
    /// Only segments cops should consider (`NO_TRAFFIC` xor `COPS_XOR_TRAFFIC` is false).
    pub cop: bool,
    /// Skip junction connectors.
    pub no_decision: bool,
    /// Skip segments a barrier line closes (`CROSSES_BARRIER`, `CROSSES_DRIVE_THROUGH_BARRIER`): a route's end on a
    /// gate is then put on the road the lines leave open (`route::build_leg`).
    pub open: bool,
}

impl SegmentFilter {
    pub fn allows(&self, seg: &crate::RoadSegment) -> bool {
        let no_traffic = seg.has(flags::NO_TRAFFIC);
        if self.traffic && no_traffic {
            return false;
        }
        if self.cop && no_traffic != seg.has(flags::COPS_XOR_TRAFFIC) {
            return false;
        }
        if self.open && seg.has(flags::CROSSES_BARRIER | flags::CROSSES_DRIVE_THROUGH_BARRIER) {
            return false;
        }
        !(self.no_decision && seg.is_decision())
    }
}

/// The result of a search.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Located {
    pub segment: u16,
    /// Parameter along the stored direction (0 at node 0, 1 at node 1).
    pub t: f32,
    pub point: Vec3,
}

/// The segment closest to `point` among those near it. With `direction_weight > 0` the distance is the
/// distance to the edge of the road, `heading` breaks ties towards the segment direction and a road far
/// above or below the point (a bridge over it, the road under it) scores worse.
pub fn closest_segment(
    net: &RoadNetwork,
    index: &SegmentIndex,
    point: Vec3,
    heading: Vec3,
    direction_weight: f32,
    filter: SegmentFilter,
) -> Option<Located> {
    let allows = |s| filter.allows(net.segment(s));
    locate_with(net, index, point, heading, direction_weight, allows, crate::Bezier::closest_t)
}

/// [`closest_segment`] among the segments `allows` accepts, with the original's own walk along each curve: a car beside
/// a bend is put where the original puts it, which is not always the nearest point.
pub fn closest_segment_among(
    net: &RoadNetwork,
    index: &SegmentIndex,
    point: Vec3,
    heading: Vec3,
    direction_weight: f32,
    allows: impl Fn(u16) -> bool,
) -> Option<Located> {
    locate_with(net, index, point, heading, direction_weight, allows, car_projection)
}

/// Share road scoring while allowing a caller to choose how it projects onto each curve.
pub(crate) fn locate_with(
    net: &RoadNetwork,
    index: &SegmentIndex,
    point: Vec3,
    heading: Vec3,
    direction_weight: f32,
    allows: impl Fn(u16) -> bool,
    project: impl Fn(&crate::Bezier, Vec3, f32) -> f32,
) -> Option<Located> {
    let mut best: Option<(f32, Located)> = None;
    let mut best_score = WORST_SCORE;
    for s in index.near(point, SEARCH_RADIUS) {
        if !allows(s) {
            continue;
        }
        let seg = net.segment(s);
        let curve = centre_line(net, s, 1);
        let t = project(&curve, point, seg.length);
        let on_road = curve.position(t);
        let mut score = on_road.distance(point);
        if direction_weight > 0.0 {
            let side = right_of(curve.tangent(t));
            let (left, right) = edges(net, s, t);
            let delta = point - on_road;
            let inside = delta.dot(side).clamp(left.min(right), left.max(right));
            let chord = (curve.end() - curve.start()).normalize_or_zero();
            let along = heading.try_normalize().map(|h| h.dot(chord)).unwrap_or(1.0);
            let alignment = if seg.is_one_way() { along } else { along.abs() };
            // Only the width of the road is free. Keep elevation and the distance beyond either end.
            score = (delta - side * inside).length() + direction_weight * DIRECTION_WEIGHT * (1.0 - alignment);
        }
        if score < best_score {
            best_score = score;
            best = Some((score, Located { segment: s, t, point: on_road }));
        }
    }
    best.map(|(_, located)| located)
}

/// The signed left and right edges can be different distances from the centre line.
fn edges(net: &RoadNetwork, s: u16, t: f32) -> (f32, f32) {
    let at = |end| {
        let p = travel_profile(net, s, 1, end);
        let Some((first, rest)) = p.zones.split_first() else { return (0.0, 0.0) };
        let last = rest.len();
        (p.signed_offset(0) - first.width * 0.5, p.signed_offset(last) + p.zones[last].width * 0.5)
    };
    let (a, b) = at(false);
    let (c, d) = at(true);
    (a + (c - a) * t, b + (d - b) * t)
}

pub(crate) fn chord_projection(line: &Bezier, point: Vec3) -> f32 {
    let chord = line.end() - line.start();
    ((point - line.start()).dot(chord) / chord.length_squared().max(crate::MIN_CHORD.powi(2))).clamp(0.0, 1.0)
}

/// Each pass probes only the side suggested by the chord. Trying both sides can select a
/// different road where two curves meet, changing the entire route out of a parking area.
pub(crate) fn car_projection(line: &Bezier, point: Vec3, length: f32) -> f32 {
    let mut t = chord_projection(line, point);
    let chord = line.end() - line.start();
    let mut delta = point - line.position(t);
    for metres in [1.0, 0.25] {
        let step = metres / length.max(1.0);
        let step = if delta.dot(chord) < 0.0 { -step } else { step };
        loop {
            let next = t + step;
            if next <= 0.0 || next >= 1.0 || next == t {
                break;
            }
            let candidate = point - line.position(next);
            if candidate.length_squared() > delta.length_squared() {
                break;
            }
            t = next;
            delta = candidate;
        }
    }
    t
}
