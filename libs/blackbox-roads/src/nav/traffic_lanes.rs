//! Traffic lane numbering: the n-th traffic lane from the centre, or from the curb, and the connector that enters a
//! road from the right. Spec: `docs/specs/ai-road-network.md` section 4.3.

use glam::Vec2;

use crate::{RoadNetwork, RoadProfile, flags, travel_profile, zone};

/// The traffic lanes that run in the travel direction (right of the middle), centre first.
pub fn forward_traffic_lanes(profile: &RoadProfile) -> Vec<usize> {
    profile.lanes_of(zone::TRAFFIC, true)
}

/// The lane to continue in on a new profile: the `nth` traffic lane from the centre, or from the curb
/// when `from_curb`. Falls back to the nearest traffic lane when `nth` is out of range, and to the
/// middle zone when there is none.
pub fn pick_lane(profile: &RoadProfile, nth: usize, from_curb: bool) -> usize {
    let lanes = forward_traffic_lanes(profile);
    let Some(last) = lanes.len().checked_sub(1) else {
        return usize::from(profile.middle).min(profile.zones.len().saturating_sub(1));
    };
    match from_curb {
        true => lanes[last - nth.min(last)],
        false => lanes[nth.min(last)],
    }
}

/// Position of `lane` among the forward traffic lanes counted from the centre, if it is one.
pub fn nth_from_centre(profile: &RoadProfile, lane: usize) -> Option<usize> {
    forward_traffic_lanes(profile).iter().position(|&l| l == lane)
}

/// The `nth` traffic lane from the curb of `profile`. A number outside the lanes, a negative one included, gives the
/// lane next to the centre; the middle zone when there is no traffic lane.
pub fn lane_from_curb(profile: &RoadProfile, nth: isize) -> usize {
    let lanes = forward_traffic_lanes(profile);
    let Some(last) = lanes.len().checked_sub(1) else {
        return usize::from(profile.middle).min(profile.zones.len().saturating_sub(1));
    };
    match usize::try_from(nth) {
        Ok(nth) if nth <= last => lanes[last - nth],
        _ => lanes[0],
    }
}

/// The segment at `node`, other than `onto`, that comes onto the road `onto` from furthest right: the connector of
/// the right turn. None when the node joins fewer than three segments or `onto` has no traffic lane leaving it.
///
/// Each other segment counts when the node at its far end has a traffic lane toward `node`; that profile is read
/// with the mirror flag of `onto`'s matching end, not the segment's own.
pub fn rightmost_entrance(net: &RoadNetwork, node: u16, onto: u16) -> Option<u16> {
    let attached = &net.node(node).segments;
    if attached.len() < 3 {
        return None;
    }
    let road = net.segment(onto);
    let leaving = usize::from(road.nodes[0] == node);
    if travel_profile(net, onto, leaving, false).traffic_count(true) == 0 {
        return None;
    }
    let flat = |v: glam::Vec3| Vec2::new(v.x, v.z);
    let origin = net.node(node).position;
    // The way `onto` leaves the node: its handle there, the chord for a segment without one.
    let handle = match leaving {
        1 => road.start_handle,
        _ => road.end_handle,
    };
    let chord = net.node(road.other_node(node)?).position - origin;
    let away = flat(if handle.length_squared() > 0.0 { handle } else { chord });
    let mut best: Option<(u16, f32, Vec2)> = None;
    for &from in attached {
        let Some(far) = net.segment(from).other_node(node).filter(|_| from != onto) else { continue };
        let far_is_start = net.segment(from).nodes[0] == far;
        let mirrored = road.has(if far_is_start { flags::START_INVERTED } else { flags::END_INVERTED });
        let raw = &net.profiles[usize::from(net.node(far).profile)];
        if raw.traffic_count(far_is_start != mirrored) == 0 {
            continue;
        }
        let to_far = flat(net.node(far).position - origin);
        let cross = to_far.perp_dot(away);
        if let Some((_, best_cross, best_to_far)) = best {
            let (right_of_road, right_of_best) = (cross >= 0.0, best_to_far.perp_dot(to_far) >= 0.0);
            let better = match best_cross < 0.0 {
                true => right_of_road || right_of_best,
                false => right_of_road && right_of_best,
            };
            if !better {
                continue;
            }
        }
        best = Some((from, cross, to_far));
    }
    best.map(|(segment, ..)| segment)
}
