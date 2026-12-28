//! What Carbon's roads need to work as this game's (`docs/specs/carbon-police.md`).

use blackbox_roads::{RoadNetwork, RoadSegment, flags, zone};

/// Carbon marks its short cuts with the bit this game calls `ChopperStayLow`: whole roads, each beside a street and none
/// with a lane for traffic.
const SHORT_CUT: u16 = flags::CHOPPER_STAY_LOW;

/// Takes the street names off Carbon's roads. Their speech ids are Carbon's, and the same numbers here name Rockport's
/// streets in the radio; unnamed, the cops call out no street there.
pub fn unnamed(net: &mut RoadNetwork) {
    net.roads.iter_mut().for_each(|road| road.speech_id = 0);
}

/// Closes the roads without a lane for traffic, as this game's own are: Carbon leaves that to their profiles. No traffic
/// takes them and no roadblock is laid there. The short cuts are closed to cops too, who then neither start in one nor
/// come out of it; the others are the only streets of the docks, where a chase needs them.
pub fn close(net: &mut RoadNetwork) {
    let closed: Vec<u16> = net.segments.iter().map(|segment| closed(net, segment)).collect();
    for (segment, closed) in net.segments.iter_mut().zip(closed) {
        segment.flags = segment.flags & !SHORT_CUT | closed;
    }
}

/// The flags that close `segment`, or none when it has a lane for traffic or is a way across a junction.
fn closed(net: &RoadNetwork, segment: &RoadSegment) -> u16 {
    let lane = |node: &u16| {
        let profile = &net.profiles[usize::from(net.node(*node).profile)];
        profile.zones.iter().any(|z| z.kind == zone::TRAFFIC)
    };
    if segment.is_decision() || segment.nodes.iter().any(lane) {
        return 0;
    }
    match segment.has(SHORT_CUT) {
        true => flags::NO_TRAFFIC,
        false => flags::NO_TRAFFIC | flags::COPS_XOR_TRAFFIC,
    }
}

#[cfg(test)]
mod tests {
    use blackbox_roads::{RoadNode, RoadProfile, Zone};
    use glam::Vec3;

    use super::*;

    fn profile(kinds: &[u8]) -> RoadProfile {
        RoadProfile { middle: 1, zones: kinds.iter().map(|&kind| Zone { kind, width: 4.0, offset: 2.0 }).collect() }
    }

    fn segment(nodes: [u16; 2], flags: u16) -> RoadSegment {
        let [start_handle, end_handle] = [Vec3::ZERO; 2];
        RoadSegment { packed_xz: None, nodes, length: 60.0, road: None, flags, start_handle, end_handle }
    }

    #[test]
    fn roads_without_a_traffic_lane_close_and_the_short_cuts_to_cops_too() {
        let node = |profile| RoadNode { position: Vec3::ZERO, profile, segments: vec![0] };
        let street = [zone::SHOULDER, zone::TRAFFIC, zone::TRAFFIC, zone::SHOULDER];
        let mut net = RoadNetwork {
            nodes: vec![node(0), node(0), node(1), node(1)],
            segments: vec![
                segment([0, 1], 0),
                segment([2, 3], SHORT_CUT | flags::CURVED),
                segment([2, 3], 0),
                segment([1, 2], 0),
                segment([2, 3], flags::DECISION),
            ],
            profiles: vec![profile(&street), profile(&[zone::ROAD, zone::ROAD])],
            roads: Vec::new(),
        };
        close(&mut net);
        let flags: Vec<u16> = net.segments.iter().map(|s| s.flags).collect();
        let docks = flags::NO_TRAFFIC | flags::COPS_XOR_TRAFFIC;
        assert_eq!(flags, [0, flags::NO_TRAFFIC | flags::CURVED, docks, 0, flags::DECISION]);
    }
}
