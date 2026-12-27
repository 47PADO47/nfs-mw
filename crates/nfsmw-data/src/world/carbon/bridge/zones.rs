//! Listing the roads made here in the zones of the joined world: a zone for the bridge and one for the tunnel, and the
//! zones that see them.

use blackbox_streaming::VisibleSections;
use blackbox_streaming::visible::{Boundary, DrivableSection, JOINED, Numbering};

use super::line::Line;
use super::{bridge, exit};

/// How far to each side of a road its zone reaches, metres.
const BRIDGE_REACH: f32 = 120.0;
const TUNNEL_REACH: f32 = 30.0;
/// How far outside its first mouth the zone of the tunnel begins, where an empty zone of the mountains does, and how far
/// outside the second it ends: the canyon's own zones begin there.
const TUNNEL_BEFORE: f32 = 50.0;
const TUNNEL_OUT: f32 = 60.0;
/// How far from its ends the zone of the bridge stops: the canyon's own and the first streets of Palmont hold there.
const SHORE: [f32; 2] = [100.0, 82.0];
/// Zones of Rockport with a border this near to one of the roads draw them. Palmont's all do, for the floor under them.
const SEEN_FROM: f32 = 1500.0;
/// The zones of Palmont this near to the end of the bridge add what they see to what the bridge's zone does.
const SEEN_BEYOND: f32 = 450.0;
/// The zones of Palmont this near to it show the canyon. Farther off its hills show the sides Carbon left open.
const SEEN_BACK: f32 = 1500.0;
/// The zones of the canyon this near to the start of the bridge see what the bridge's does: Palmont is in view from there,
/// and loads before the bridge is reached.
const SEEN_BEFORE: f32 = 500.0;
/// The zones of the canyon this near to the end of the exit draw the crest over its tunnel.
const SEEN_BEHIND: f32 = 1300.0;

/// The zones of the roads made here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Numbers {
    /// Its far section is the one that holds all of them.
    pub bridge: i16,
    /// Its far section holds the side of the canyon's last hill.
    pub tunnel: i16,
    /// No zone: its far section holds the crest over the tunnel.
    pub crest: i16,
}

impl Numbers {
    /// Three zone numbers of the joined map's that nothing uses, nor their far sections'.
    pub fn free(visible: &VisibleSections, taken: impl Fn(i16) -> bool) -> Option<Self> {
        let numbering = visible.numbering();
        let used = |n: i16| taken(n) || visible.boundary(n).is_some() || visible.drivable(n).is_some();
        let mut free = (JOINED + 101..JOINED + 2100)
            .rev()
            .filter(|&n| numbering.is_drivable(n) && Numbering::is_regular(n))
            .filter(|&n| !used(n) && !used(numbering.far_of(n)));
        Some(Self { bridge: free.next()?, tunnel: free.next()?, crest: free.next()? })
    }
}

/// Adds the zones `numbers`.
pub fn join(visible: &mut VisibleSections, numbers: Numbers) {
    let section = visible.numbering().far_of(numbers.bridge);
    let hill = visible.numbering().far_of(numbers.tunnel);
    let crest = visible.numbering().far_of(numbers.crest);
    let (bridge, exit) = (&bridge().line, exit());
    let near: Vec<i16> = visible
        .drivable
        .iter()
        .map(|d| d.section)
        .filter(|&s| {
            let seen = |b: &Boundary| distance(b, bridge).min(distance(b, &exit.line)) < SEEN_FROM;
            s >= JOINED || visible.boundary(s).is_some_and(seen)
        })
        .collect();
    let zone_at = |line: &Line, along: f32| {
        let [x, y, _] = line.at(along).position;
        visible.closest_drivable([x, y], |_| true).map(|(d, _)| d.section)
    };
    // From the bridge both shores are in view, and Palmont's behind the first streets.
    let beyond = visible.drivable.iter().filter(|d| d.section >= JOINED).filter(|d| {
        let [x, y, _] = bridge.at(bridge.length).position;
        visible.boundary(d.section).is_some_and(|b| b.distance_outside([x, y]) < SEEN_BEYOND)
    });
    let view = |zones: Vec<i16>| {
        let mut seen: Vec<i16> =
            zones.into_iter().filter_map(|s| visible.drivable(s)).flat_map(|d| d.visible.iter().copied()).collect();
        seen.push(section);
        seen.sort_unstable();
        seen.dedup();
        seen
    };
    let ends = [zone_at(bridge, 0.0), zone_at(bridge, bridge.length)];
    let of_canyon = view(ends[0].into_iter().collect());
    let canyon: Vec<i16> = of_canyon.into_iter().filter(|&s| s >= JOINED).chain([hill]).collect();
    let mut from_bridge = view(ends.into_iter().flatten().chain(beyond.map(|d| d.section)).collect());
    from_bridge.push(hill);
    let round = |line: &Line, along: f32, reach: f32| -> Vec<i16> {
        let [x, y, _] = line.at(along).position;
        let is_near = |s: i16| visible.boundary(s).is_some_and(|b| b.distance_outside([x, y]) < reach);
        near.iter().copied().filter(|&s| s >= JOINED && is_near(s)).collect()
    };
    let (before, back) = (round(bridge, 0.0, SEEN_BEFORE), round(bridge, bridge.length, SEEN_BACK));
    let under_the_crest = round(&exit.line, exit.line.length, SEEN_BEHIND);
    // In the tunnel what lies at either end of the exit is loaded; the highway is in view from its first mouth.
    let mouths = [zone_at(&exit.line, 0.0), zone_at(&exit.line, exit.tunnel.end + TUNNEL_OUT + 10.0)];
    let mut from_tunnel = view(mouths.into_iter().flatten().collect());
    from_tunnel.push(crest);
    log::info!("Carbon: the bridge joins {ends:?} and the tunnel {mouths:?}; {} zones see them", near.len());
    for drivable in visible.drivable.iter_mut().filter(|d| near.contains(&d.section)) {
        drivable.visible.push(section);
        if before.contains(&drivable.section) {
            drivable.visible.extend(&from_bridge);
        }
        if under_the_crest.contains(&drivable.section) {
            drivable.visible.push(crest);
        }
        if back.contains(&drivable.section) {
            drivable.visible.extend(&canyon);
        }
        drivable.visible.sort_unstable();
        drivable.visible.dedup();
    }
    visible.region.extend([numbers.bridge, numbers.tunnel]);
    let [from, to] = [exit.tunnel.start - TUNNEL_BEFORE, exit.tunnel.end + TUNNEL_OUT];
    // First, as they lie in zones of both sides. Those of Palmont's that hold the sea under the bridge show almost nothing.
    let over_the_sea = [SHORE[0], bridge.length - SHORE[1]];
    visible.boundaries.insert(0, strip(bridge, over_the_sea, BRIDGE_REACH, numbers.bridge));
    visible.boundaries.insert(0, strip(&exit.line, [from, to], TUNNEL_REACH, numbers.tunnel));
    visible.drivable.push(DrivableSection { section: numbers.bridge, visible: from_bridge });
    visible.drivable.push(DrivableSection { section: numbers.tunnel, visible: from_tunnel });
}

/// The strip of land along a part of a line.
pub fn strip(line: &Line, ends: [f32; 2], reach: f32, zone: i16) -> Boundary {
    strip_of(line, ends, reach, zone, 40)
}

/// The same in `count` steps.
pub fn strip_of(line: &Line, [from, to]: [f32; 2], reach: f32, zone: i16, count: usize) -> Boundary {
    let side = |right: f32| {
        (0..=count).map(move |i| {
            let [x, y, _] = line.at(from + (to - from) * i as f32 / count as f32).beside(right, 0.0);
            [x, y]
        })
    };
    let points: Vec<[f32; 2]> = side(-reach).chain(side(reach).rev()).collect();
    let corner = |start: f32, pick: fn(f32, f32) -> f32| [0, 1].map(|i| points.iter().map(|p| p[i]).fold(start, pick));
    let [x, y, _] = line.at((from + to) / 2.0).position;
    Boundary {
        section: zone,
        panorama: false,
        bbox_min: corner(f32::INFINITY, f32::min),
        bbox_max: corner(f32::NEG_INFINITY, f32::max),
        centre: [x, y],
        points,
    }
}

fn distance(boundary: &Boundary, line: &Line) -> f32 {
    (0..=30)
        .map(|i| {
            let [x, y, _] = line.at(line.length * i as f32 / 30.0).position;
            boundary.distance_outside([x, y])
        })
        .fold(f32::INFINITY, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zone_holds_the_whole_bridge() {
        let line = &bridge().line;
        let zone = strip(line, [0.0, line.length], BRIDGE_REACH, 12_039);
        for i in 1..200 {
            let [x, y, _] = line.at(line.length * i as f32 / 200.0).position;
            assert!(zone.contains([x, y]), "{i}: {x} {y}");
        }
        assert!(!zone.contains([-6000.0, 900.0]) && !zone.contains([-1000.0, 2500.0]));
    }

    #[test]
    fn free_numbers_leave_the_far_ones_free_too() {
        let visible = VisibleSections {
            lod_offset: 40,
            region: Vec::new(),
            boundaries: Vec::new(),
            drivable: vec![DrivableSection { section: JOINED + 2039, visible: Vec::new() }],
            loading: Vec::new(),
        };
        let numbers = Numbers::free(&visible, |n| n == JOINED + 2078);
        assert_eq!(numbers, Some(Numbers { bridge: JOINED + 2037, tunnel: JOINED + 2036, crest: JOINED + 2035 }));
    }
}
