//! Hand-built networks for tests.

use glam::Vec3;

use crate::{Road, RoadNetwork, RoadNode, RoadProfile, RoadSegment, Zone, flags, zone};

pub fn lane(kind: u8, offset: f32) -> Zone {
    Zone { kind, width: 4.0, offset }
}

/// Shoulder, two lanes left of the middle, two lanes right of it, shoulder: the stored-direction lanes
/// are the right two.
pub fn two_way_profile() -> RoadProfile {
    RoadProfile {
        middle: 3,
        zones: vec![
            lane(zone::SHOULDER, 10.0),
            lane(zone::TRAFFIC, 6.0),
            lane(zone::TRAFFIC, 2.0),
            lane(zone::TRAFFIC, 2.0),
            lane(zone::TRAFFIC, 6.0),
            lane(zone::SHOULDER, 10.0),
        ],
    }
}

pub fn segment(nodes: [u16; 2], length: f32, flags: u16) -> RoadSegment {
    RoadSegment {
        packed_xz: None,
        nodes,
        length,
        road: Some(0),
        flags,
        start_handle: Vec3::ZERO,
        end_handle: Vec3::ZERO,
    }
}

/// A straight 100 m road along +z from the origin, one segment, `two_way_profile` at both ends.
pub fn straight_road() -> RoadNetwork {
    let node = |z: f32, segments: Vec<u16>, index: usize| {
        let _ = index;
        RoadNode { position: Vec3::new(0.0, 0.0, z), profile: 0, segments }
    };
    RoadNetwork {
        nodes: vec![node(0.0, vec![0], 0), node(100.0, vec![0], 1)],
        segments: vec![segment([0, 1], 100.0, 0)],
        profiles: vec![two_way_profile()],
        roads: vec![Road { scale: 1.0, speech_id: 0 }],
    }
}

/// Two 100 m segments in a row along +z (a chain node at z = 100) and a third one branching to +x
/// from a junction at z = 200 is not needed here: the chain is enough to test following.
pub fn chain_road() -> RoadNetwork {
    let node = |z: f32, segments: Vec<u16>| RoadNode { position: Vec3::new(0.0, 0.0, z), profile: 0, segments };
    RoadNetwork {
        nodes: vec![node(0.0, vec![0]), node(100.0, vec![0, 1]), node(200.0, vec![1])],
        segments: vec![segment([0, 1], 100.0, 0), segment([1, 2], 100.0, 0)],
        profiles: vec![two_way_profile()],
        roads: vec![Road { scale: 1.0, speech_id: 0 }],
    }
}

/// Two straight 100 m roads along +z over each other: segment 0 at y = 0, segment 1 a bridge at y = 10.
pub fn stacked_roads() -> RoadNetwork {
    let node =
        |y: f32, z: f32, segment: u16| RoadNode { position: Vec3::new(0.0, y, z), profile: 0, segments: vec![segment] };
    RoadNetwork {
        nodes: vec![node(0.0, 0.0, 0), node(0.0, 100.0, 0), node(10.0, 0.0, 1), node(10.0, 100.0, 1)],
        segments: vec![segment([0, 1], 100.0, 0), segment([2, 3], 100.0, 0)],
        profiles: vec![two_way_profile()],
        roads: vec![Road { scale: 1.0, speech_id: 0 }],
    }
}

/// One lane each way between two shoulders.
pub fn one_lane_profile() -> RoadProfile {
    RoadProfile {
        middle: 2,
        zones: vec![
            lane(zone::SHOULDER, 6.0),
            lane(zone::TRAFFIC, 2.0),
            lane(zone::TRAFFIC, 2.0),
            lane(zone::SHOULDER, 6.0),
        ],
    }
}

/// The nodes of `crossing` where an arm meets the junction.
pub const SOUTH: u16 = 1;
pub const NORTH: u16 = 2;
pub const EAST: u16 = 4;
pub const WEST: u16 = 6;

/// A four-way crossing at the origin. Segment 0 is the south arm, stored towards the junction; segments 1, 2 and 3
/// are the north, east and west arms, stored away from it. Connectors: 4 south to north, 5 south to east (the right
/// turn of a car heading north, +x being its right), 6 south to west, 7 north to east, 8 north to west, 9 east to
/// west. Every node has profile 0 (`two_way_profile`); profile 1 is `one_lane_profile`.
pub fn crossing() -> RoadNetwork {
    let node = |x: f32, z: f32, segments: &[u16]| RoadNode {
        position: Vec3::new(x, 0.0, z),
        profile: 0,
        segments: segments.to_vec(),
    };
    let connector = |nodes: [u16; 2], length: f32| segment(nodes, length, flags::DECISION);
    RoadNetwork {
        nodes: vec![
            node(0.0, -120.0, &[0]),
            node(0.0, -20.0, &[0, 4, 5, 6]),
            node(0.0, 20.0, &[1, 4, 7, 8]),
            node(0.0, 120.0, &[1]),
            node(20.0, 0.0, &[2, 5, 7, 9]),
            node(120.0, 0.0, &[2]),
            node(-20.0, 0.0, &[3, 6, 8, 9]),
            node(-120.0, 0.0, &[3]),
        ],
        segments: vec![
            segment([0, SOUTH], 100.0, 0),
            segment([NORTH, 3], 100.0, 0),
            segment([EAST, 5], 100.0, 0),
            segment([WEST, 7], 100.0, 0),
            connector([SOUTH, NORTH], 40.0),
            connector([SOUTH, EAST], 28.3),
            connector([SOUTH, WEST], 28.3),
            connector([NORTH, EAST], 28.3),
            connector([NORTH, WEST], 28.3),
            connector([EAST, WEST], 40.0),
        ],
        profiles: vec![two_way_profile(), one_lane_profile()],
        roads: vec![Road { scale: 1.0, speech_id: 0 }],
    }
}
