//! Building a whole route, with a fallback for each leg whose search fails. The barrier lines of the route close the
//! roads they cross while the legs are searched, and the network's barrier flags are clear again afterwards.

use glam::Vec3;

use super::{Goal, LegPath, Route, RouteBuilder, build_leg};
use crate::{
    ActiveBarrier, Located, PathType, RoadNetwork, SEARCH_RADIUS, SegmentFilter, SegmentIndex, centre_line,
    closest_segment, flags, mark_barrier_crossings,
};

/// Metres around a leg's two ends inside which the lines are lifted for its second try: a goal a line passes close to.
pub const END_REACH: f32 = 60.0;
/// Spacing of the points of a leg's centre line that [`build_route`] hands to its check, metres.
pub const CHECK_SPACING: f32 = 2.0;

/// How a leg's road was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegSource {
    /// A route search with the barrier lines closing the roads they cross.
    Closed,
    /// The same with the lines lifted near the leg's ends.
    OpenEnds,
    /// A plain racer search with no lines: it may turn round where a route search may not.
    Open,
    /// No road: the leg is a straight line.
    Missing,
}

/// The route from `start` through `goals`. Each leg tries, in turn: a [`PathType::RaceRoute`] search with `lines`
/// marked (sparing the roads in `exempt`), the same with the marks lifted within [`END_REACH`] of its ends, and a
/// [`PathType::Racer`] search with no marks; else it is missing. A road found counts only when `accepts(leg, points)`
/// holds for its centre line sampled every [`CHECK_SPACING`] metres (for example: it passes through its goal). A leg
/// between the same two goals as an earlier one (the next lap) reuses that leg's road. Every barrier flag of `net` is
/// clear when this returns.
pub fn build_route(
    net: &mut RoadNetwork,
    index: &SegmentIndex,
    start: Goal,
    goals: &[Goal],
    (lines, exempt): (&[ActiveBarrier], &[u16]),
    mut accepts: impl FnMut(usize, &[Vec3]) -> bool,
) -> (Route, Vec<LegSource>) {
    let both = flags::CROSSES_BARRIER | flags::CROSSES_DRIVE_THROUGH_BARRIER;
    mark_barrier_crossings(net, index, lines, exempt);
    let marked: Vec<u16> = net.segments.iter().map(|s| s.flags & both).collect();
    let mut legs: Vec<(Goal, Goal, Option<LegPath>, LegSource)> = Vec::new();
    for (leg, &to) in goals.iter().enumerate() {
        let from = leg.checked_sub(1).map_or(start, |before| goals[before]);
        let previous = legs.last().and_then(|(_, _, path, _)| path.as_ref().map(|p| p.goal));
        if let Some((_, _, path, source)) = legs
            .iter()
            .find(|(f, t, p, _)| {
                *f == from
                    && *t == to
                    && previous.is_none_or(|(s, t)| {
                        p.as_ref().is_some_and(|p| p.segments.first() == Some(&s) && p.from_t == t)
                    })
            })
            .cloned()
        {
            legs.push((from, to, path, source));
            continue;
        }
        let tries = [
            (LegSource::Closed, PathType::RaceRoute),
            (LegSource::OpenEnds, PathType::RaceRoute),
            (LegSource::Open, PathType::Racer),
        ];
        let mut found = (None, LegSource::Missing);
        for (source, path_type) in tries {
            restore(net, &marked, both);
            match source {
                LegSource::OpenEnds => lift(net, index, [from.position, to.position], both),
                LegSource::Open => lift_all(net, both),
                _ => {}
            }
            if source == LegSource::Closed {
                if let Some(path) = open_approach(net, index, from, to, previous, goals.get(leg + 1).copied(), |path| {
                    accepts(leg, &centre_points(net, from, to, path))
                }) {
                    found = (Some(path), source);
                    break;
                }
                if let Some((before, _, Some(prior), status)) = legs.last_mut()
                    && let Some((incoming, outgoing)) =
                        through_junction(net, index, [*before, from, to], prior, |n, points| {
                            accepts(leg - 1 + n, points)
                        })
                {
                    *prior = incoming;
                    *status = LegSource::Closed;
                    found = (Some(outgoing), source);
                    break;
                }
                continue;
            }
            let Some(path) = build_leg(net, index, from, to, path_type) else { continue };
            if accepts(leg, &centre_points(net, from, to, &path)) {
                found = (Some(path), source);
                break;
            }
        }
        legs.push((from, to, found.0, found.1));
    }
    lift_all(net, both);
    let mut builder = RouteBuilder::new(net);
    for (from, to, path, _) in &legs {
        builder.push(*from, *to, path.as_ref());
    }
    (builder.finish(), legs.into_iter().map(|(.., source)| source).collect())
}

/// The centre line of one leg's road, a point every [`CHECK_SPACING`] metres and its end.
fn centre_points(net: &RoadNetwork, from: Goal, to: Goal, path: &LegPath) -> Vec<Vec3> {
    let mut builder = RouteBuilder::new(net);
    builder.push(from, to, Some(path));
    let route = builder.finish();
    let count = (route.length / CHECK_SPACING).ceil() as usize;
    (0..=count).filter_map(|i| route.point_at(net, i as f32 * CHECK_SPACING).map(|(p, _)| p)).collect()
}

fn restore(net: &mut RoadNetwork, marked: &[u16], both: u16) {
    for (segment, &bits) in net.segments.iter_mut().zip(marked) {
        segment.flags = (segment.flags & !both) | bits;
    }
}

fn lift(net: &mut RoadNetwork, index: &SegmentIndex, ends: [Vec3; 2], both: u16) {
    for end in ends {
        for s in index.near(end, END_REACH) {
            if net.segment(s).has(both) && on_segment(net, s, end).point.distance_squared(end) <= END_REACH * END_REACH
            {
                net.segments[usize::from(s)].flags &= !both;
            }
        }
    }
}

fn lift_all(net: &mut RoadNetwork, both: u16) {
    for segment in &mut net.segments {
        segment.flags &= !both;
    }
}

fn on_segment(net: &RoadNetwork, segment: u16, point: Vec3) -> Located {
    let curve = centre_line(net, segment, 1);
    let t = curve.closest_t(point, net.segment(segment).length);
    Located { segment, t, point: curve.position(t) }
}

/// Several roads can meet the same gate. A wall on the way to the closest connector must not
/// send the race through the wall when the adjoining road reaches the gate legally.
fn open_approach(
    net: &RoadNetwork,
    index: &SegmentIndex,
    from: Goal,
    to: Goal,
    previous: Option<(u16, f32)>,
    next: Option<Goal>,
    mut accepts: impl FnMut(&LegPath) -> bool,
) -> Option<LegPath> {
    let filter = SegmentFilter { open: true, ..Default::default() };
    let start = match previous.filter(|(s, _)| filter.allows(net.segment(*s))) {
        Some((segment, t)) => Located { segment, t, point: centre_line(net, segment, 1).position(t) },
        None => {
            closest_segment(net, index, from.position, from.forward, 1.0, SegmentFilter { no_decision: true, ..filter })
                .or_else(|| closest_segment(net, index, from.position, from.forward, 0.0, filter))?
        }
    };
    let attempt = |end| super::build::between(net, (from, start), (to, end), PathType::RaceRoute);
    let main = SegmentFilter { no_decision: true, ..filter };
    if let Some(end) = closest_segment(net, index, to.position, to.forward, 0.0, main)
        && let Some(mut path) = attempt(end)
    {
        if accepts(&path) {
            return Some(path);
        }
        // The leg search can stop at an ordinary street before a gate in the
        // junction. Keep its outgoing branch and split the path at the gate.
        if (end.point - to.position).dot(to.forward) < 0.0
            && end.point.distance_squared(to.position) <= SEARCH_RADIUS * SEARCH_RADIUS
            && let Some(next) = next
            && let Some(goal) = closest_segment(net, index, next.position, next.forward, 0.0, main)
            && let Some(onward) = super::build::between(net, (to, end), (next, goal), PathType::RaceRoute)
        {
            for &segment in onward.segments.iter().skip(1) {
                if !net.segment(segment).is_decision() {
                    break;
                }
                path.segments.push(segment);
                if let Some(cross) = crossing(net, segment, to) {
                    path.goal = (segment, cross.t);
                    if accepts(&path) {
                        return Some(path);
                    }
                    break;
                }
            }
        }
    }
    let first = closest_segment(net, index, to.position, to.forward, 0.0, filter)?;
    if let Some(path) = attempt(first).filter(&mut accepts) {
        return Some(path);
    }
    let mut candidates = Vec::new();
    for segment in index.near(to.position, SEARCH_RADIUS) {
        if !filter.allows(net.segment(segment)) {
            continue;
        }
        let Some(end) = gate_anchor(net, segment, to) else { continue };
        let Some(path) = attempt(end) else { continue };
        let mut builder = RouteBuilder::new(net);
        builder.push(from, to, Some(&path));
        let length = builder.finish().length;
        candidates.push((length, end.point.distance_squared(to.position), segment, path));
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    candidates.into_iter().map(|(.., path)| path).find(accepts)
}

/// Find the crossing of a road and the plane through the checkpoint. A gate can be
/// laterally offset from the lane, so a nearest-point projection can end short of it.
fn crossing(net: &RoadNetwork, segment: u16, gate: Goal) -> Option<Located> {
    let curve = centre_line(net, segment, 1);
    let along = |t| (curve.position(t) - gate.position).dot(gate.forward);
    let pieces = ((net.segment(segment).length / CHECK_SPACING).ceil() as usize).max(1);
    let mut prev = along(0.0);
    let mut best = None;
    let mut gap = END_REACH * END_REACH;
    for i in 1..=pieces {
        let mut high = i as f32 / pieces as f32;
        let next = along(high);
        if prev * next <= 0.0 {
            let mut low = (i - 1) as f32 / pieces as f32;
            for _ in 0..12 {
                let t = (low + high) * 0.5;
                if prev * along(t) <= 0.0 {
                    high = t;
                } else {
                    low = t;
                }
            }
            let t = (low + high) * 0.5;
            let point = curve.position(t);
            let d = point.distance_squared(gate.position);
            if d <= gap {
                gap = d;
                best = Some(Located { segment, t, point });
            }
        }
        prev = next;
    }
    best
}

fn gate_anchor(net: &RoadNetwork, segment: u16, gate: Goal) -> Option<Located> {
    crossing(net, segment, gate).or_else(|| {
        let p = on_segment(net, segment, gate.position);
        let d = p.point - gate.position;
        (d.dot(gate.forward).abs() <= CHECK_SPACING && d.length_squared() <= SEARCH_RADIUS * SEARCH_RADIUS).then_some(p)
    })
}

/// A gate at a fork can accept two roads with different exits. When its chosen road
/// dead-ends at a barrier, try both legs through the other crossing before lifting walls.
fn through_junction(
    net: &RoadNetwork,
    index: &SegmentIndex,
    [before, from, to]: [Goal; 3],
    prior: &LegPath,
    mut accepts: impl FnMut(usize, &[Vec3]) -> bool,
) -> Option<(LegPath, LegPath)> {
    let filter = SegmentFilter { open: true, ..Default::default() };
    let s = *prior.segments.first()?;
    if !filter.allows(net.segment(s)) {
        return None;
    }
    let start = Located { segment: s, t: prior.from_t, point: centre_line(net, s, 1).position(prior.from_t) };
    let mut best = None;
    let mut shortest = f32::INFINITY;
    for segment in index.near(from.position, SEARCH_RADIUS) {
        if segment == prior.goal.0 || !filter.allows(net.segment(segment)) {
            continue;
        }
        let Some(anchor) = gate_anchor(net, segment, from) else { continue };
        let Some(a) = super::build::between(net, (before, start), (from, anchor), PathType::RaceRoute) else {
            continue;
        };
        if !accepts(0, &centre_points(net, before, from, &a)) {
            continue;
        }
        let Some(b) = open_approach(net, index, from, to, Some(a.goal), None, |path| {
            accepts(1, &centre_points(net, from, to, path))
        }) else {
            continue;
        };
        let mut builder = RouteBuilder::new(net);
        builder.push(before, from, Some(&a));
        builder.push(from, to, Some(&b));
        let length = builder.finish().length;
        if length < shortest {
            best = Some((a, b));
            shortest = length;
        }
    }
    best
}
