//! A continuous curve through the forward lanes of the GPS segments.
//! The road profile and the direction both change at a junction.

use blackbox_roads::{Bezier, Gps, RoadNetwork, RoadProfile, centre_line, right_of, travel_profile, zone};

/// Innermost through lane on the driving side. Some roads without traffic
/// have only drivable strips. Do not follow a shoulder, parking bay or median.
fn offset(profile: &RoadProfile) -> Option<f32> {
    let lanes = &profile.zones[usize::from(profile.middle)..];
    [zone::TRAFFIC, zone::ROAD, zone::DRIVABLE]
        .into_iter()
        .find_map(|kind| lanes.iter().find(|z| z.kind == kind && z.width > 0.0))
        .map(|lane| lane.offset)
}

pub(super) fn path(net: &RoadNetwork, route: &Gps) -> Vec<Option<Bezier>> {
    let ids = route.path();
    let mut lanes = Vec::with_capacity(ids.len());
    for (i, &id) in ids.iter().enumerate() {
        let nodes = net.segment(id).nodes;
        let direction = match (ids.get(i + 1), i) {
            (Some(&next), _) => usize::from(net.segment(next).nodes.contains(&nodes[1])),
            (None, 0) => {
                let line = centre_line(net, id, 1);
                usize::from((line.end() - line.start()).dot(route.arrow_heading()) >= 0.0)
            }
            (None, _) => usize::from(net.segment(ids[i - 1]).nodes.contains(&nodes[0])),
        };
        lanes.push(directed(net, id, direction));
    }
    join(&mut lanes);
    lanes
}

fn directed(net: &RoadNetwork, id: u16, direction: usize) -> Option<Bezier> {
    let line = centre_line(net, id, direction);
    let at = |end| offset(&travel_profile(net, id, direction, end));
    at(false).zip(at(true)).map(|(a, b)| shifted(line, a, b))
}

/// A gate can divide one road into two pieces. Shift and join the whole road just once.
pub(super) fn course(net: &RoadNetwork, route: &blackbox_roads::Route) -> Vec<Bezier> {
    let mut roads = Vec::new();
    let mut indices = Vec::new();
    for step in &route.steps {
        let road = (step.segment, step.node_ind);
        if roads.last() != Some(&road) {
            roads.push(road);
        }
        indices.push(roads.len() - 1);
    }
    let mut lines: Vec<_> = roads
        .into_iter()
        .map(|(id, dir)| Some(directed(net, id, dir).unwrap_or_else(|| centre_line(net, id, dir))))
        .collect();
    join(&mut lines);
    indices.into_iter().map(|i| lines[i].expect("each road has a centre line")).collect()
}

fn shifted(line: Bezier, start: f32, end: f32) -> Bezier {
    let [a, b, c, d] = line.points;
    let from = a + right_of(b - a) * start;
    let to = d + right_of(d - c) * end;
    let scale = from.distance(to) / a.distance(d).max(0.01);
    Bezier::with_handles(from, (b - a) * scale, (c - d) * scale, to)
}

/// Give both sides of a seam the same endpoint and tangent. Keep the
/// authored handle lengths. A near reversal has no safe bisector.
fn join(lanes: &mut [Option<Bezier>]) {
    for i in 1..lanes.len() {
        let (before, after) = lanes.split_at_mut(i);
        let (Some(a), Some(b)) = (&mut before[i - 1], &mut after[0]) else { continue };
        let incoming = a.end() - a.points[2];
        let outgoing = b.points[1] - b.start();
        let Some(tangent) = (incoming.normalize_or_zero() + outgoing.normalize_or_zero()).try_normalize() else {
            continue;
        };
        let shared = (a.end() + b.start()) * 0.5;
        a.points[2] = shared - tangent * incoming.length();
        a.points[3] = shared;
        b.points[0] = shared;
        b.points[1] = shared + tangent * outgoing.length();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_roads::Zone;
    use glam::Vec3;

    fn strip(kind: u8, offset: f32) -> Zone {
        Zone { kind, width: 4.0, offset }
    }

    #[test]
    fn use_forward_traffic_and_skip_the_median_on_either_side() {
        let divided = RoadProfile {
            middle: 1,
            zones: vec![
                strip(zone::TRAFFIC, 7.0),
                strip(zone::MEDIAN, 0.0),
                strip(zone::TRAFFIC, 10.0),
                strip(zone::TRAFFIC, 14.0),
                strip(zone::SHOULDER, 18.0),
            ],
        };
        assert_eq!(offset(&divided), Some(10.0));
        assert_eq!(offset(&divided.inverted()), Some(7.0));
        let path = RoadProfile { middle: 0, zones: vec![strip(zone::GRASS_MEDIAN, 0.0), strip(zone::ROAD, 3.0)] };
        assert_eq!(offset(&path), Some(3.0));
        assert_eq!(offset(&path.inverted()), None);
    }

    #[test]
    fn lane_change_and_corner_have_one_tangent_and_no_step() {
        let a = shifted(Bezier::line(Vec3::ZERO, Vec3::Z * 40.0), 2.0, 3.0);
        let b = shifted(Bezier::line(Vec3::Z * 40.0, Vec3::new(8.0, 1.0, 70.0)), 3.0, 2.0);
        let mut lanes = [Some(a), Some(b)];
        join(&mut lanes);
        let [a, b] = lanes.map(Option::unwrap);
        assert_eq!(a.start(), Vec3::X * 2.0);
        assert_eq!(a.end(), b.start());
        assert!(a.tangent(1.0).normalize().dot(b.tangent(0.0).normalize()) > 0.99999);
        assert!(a.end().x > 2.8);
    }
}
