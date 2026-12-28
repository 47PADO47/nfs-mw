//! The roads of the joined city that lie under a roof, and how far in from the open each point of them is
//! (`docs/specs/enhanced-wet-surfaces.md`, "Sheltered roads"): what keeps the rain off its tunnel floors.
//!
//! The city's own data says it all: its tunnel and garage zones hold the map outline of every roofed stretch, and its road
//! network runs through them with a height. This game's own tunnels are left out, so its roads stay as they were.

use std::collections::BTreeMap;

use blackbox_gfx::ShelteredRoad;
use blackbox_roads::{RoadNetwork, TrackZone, centre_line};
use glam::{Vec2, Vec3};

/// The zone types with a roof over a whole stretch of road: tunnel and garage. An overpass is too short to dry a road.
const ROOFED: [u32; 2] = [3, GARAGE];
const GARAGE: u32 = 7;
/// How far above and below its road a tunnel's roof counts, metres, and a garage's: its floors reach beyond its road.
const HEIGHTS: [f32; 2] = [3.5, 8.0];
/// Metres between the places a road is looked at.
const STEP: f32 = 4.0;
/// A road this much higher than another in the same zone runs on top of the roof, metres; within this distance on the map.
const ABOVE: f32 = 4.5;
const BESIDE: f32 = 14.0;
/// How far a straight piece may stray from the road it stands for, metres.
const STRAY: f32 = 1.5;
/// The least and most a road reaches to either side of its middle, metres.
const WIDTHS: [f32; 2] = [8.0, 24.0];
/// Depths beyond this are all the same: nothing of the weather comes this far.
const DEEPEST: f32 = 60.0;

/// One look at a road.
struct Place {
    at: Vec3,
    /// Metres from the segment's start.
    along: f32,
    roofed: bool,
    depth: f32,
}

/// The sheltered pieces of the roads of `net` from segment `first` on, by `zones` (those of the joined city alone).
pub fn roads(net: &RoadNetwork, first: usize, zones: &[TrackZone]) -> Vec<ShelteredRoad> {
    let roofs: Vec<&TrackZone> = zones.iter().filter(|zone| ROOFED.contains(&zone.kind)).collect();
    let mut segments: Vec<(usize, Vec<Place>)> =
        (first..net.segments.len()).filter_map(|index| Some((index, places(net, index, &roofs)?))).collect();
    keep_the_lowest(&mut segments);
    depths(net, &mut segments);
    segments.iter().flat_map(|(_, places)| pieces(places, &roofs)).collect()
}

/// The places of a segment, if any of them is under a roof.
fn places(net: &RoadNetwork, index: usize, roofs: &[&TrackZone]) -> Option<Vec<Place>> {
    let index = u16::try_from(index).ok()?;
    let line = centre_line(net, index, 1);
    let length = line.length(16).max(0.01);
    let count = (length / STEP).ceil().max(1.0) as usize;
    let places: Vec<Place> = (0..=count)
        .map(|k| {
            let t = k as f32 / count as f32;
            let p = line.position(t);
            let at = Vec3::new(p.z, -p.x, p.y);
            let roofed = roofs.iter().any(|zone| under(zone, at));
            Place { at, along: t * length, roofed, depth: f32::INFINITY }
        })
        .collect();
    places.iter().any(|p| p.roofed).then_some(places)
}

/// A zone's elevation is its ceiling; at zero it has none.
fn under(zone: &TrackZone, at: Vec3) -> bool {
    (zone.elevation == 0.0 || at.z <= zone.elevation) && zone.contains(at.truncate())
}

/// Takes the roof off the roads that run over a tunnel: a zone without a ceiling holds them too.
fn keep_the_lowest(segments: &mut [(usize, Vec<Place>)]) {
    let cell = |at: Vec2| (at / BESIDE).floor().as_ivec2().to_array();
    let mut grid: BTreeMap<[i32; 2], Vec<Vec3>> = BTreeMap::new();
    for place in segments.iter().flat_map(|(_, places)| places).filter(|p| p.roofed) {
        grid.entry(cell(place.at.truncate())).or_default().push(place.at);
    }
    for place in segments.iter_mut().flat_map(|(_, places)| places).filter(|p| p.roofed) {
        let [x, y] = cell(place.at.truncate());
        let near = (x - 1..=x + 1).flat_map(|x| (y - 1..=y + 1).map(move |y| [x, y]));
        place.roofed = !near
            .filter_map(|key| grid.get(&key))
            .flatten()
            .any(|other| place.at.z - other.z > ABOVE && place.at.truncate().distance(other.truncate()) < BESIDE);
    }
}

/// How far in each roofed place is, along the roads: from where a road leaves the roof, on through the junctions.
fn depths(net: &RoadNetwork, segments: &mut [(usize, Vec<Place>)]) {
    let mut nodes: BTreeMap<u16, f32> = BTreeMap::new();
    let known: std::collections::BTreeSet<usize> = segments.iter().map(|(index, _)| *index).collect();
    // A road that never comes under a roof opens the junction it meets.
    for (_, segment) in net.segments.iter().enumerate().filter(|(index, _)| !known.contains(index)) {
        for node in segment.nodes {
            nodes.insert(node, 0.0);
        }
    }
    loop {
        let mut settled = true;
        for (index, places) in &mut *segments {
            let ends = net.segments[*index].nodes;
            let depth = |nodes: &BTreeMap<u16, f32>, node: u16| nodes.get(&node).copied().unwrap_or(f32::INFINITY);
            let from_nodes = ends.map(|node| depth(&nodes, node));
            sweep(places.iter_mut(), from_nodes[0]);
            sweep(places.iter_mut().rev(), from_nodes[1]);
            for (node, place) in ends.into_iter().zip([0, places.len() - 1]) {
                let own = if places[place].roofed { places[place].depth } else { 0.0 };
                if own < depth(&nodes, node) {
                    nodes.insert(node, own);
                    settled = false;
                }
            }
        }
        if settled {
            return;
        }
    }
}

/// Lowers the depths of the places in the order given to what the way from the first of them leaves.
fn sweep<'a>(places: impl Iterator<Item = &'a mut Place>, start: f32) {
    let (mut depth, mut last) = (start, None);
    for place in places {
        depth += last.map_or(0.0, |last: f32| (place.along - last).abs());
        last = Some(place.along);
        if !place.roofed {
            depth = 0.0;
            continue;
        }
        place.depth = place.depth.min(depth);
        depth = place.depth;
    }
}

/// The straight pieces that stand for the roofed stretches of a segment.
fn pieces(places: &[Place], roofs: &[&TrackZone]) -> Vec<ShelteredRoad> {
    let depth = |place: &Place| if place.roofed { place.depth.min(DEEPEST) } else { 0.0 };
    let mut out = Vec::new();
    for run in places.chunk_by(|a, b| a.roofed == b.roofed).filter(|run| run[0].roofed) {
        let mut from = 0;
        while from + 1 < run.len() {
            let fits = |to: &usize| {
                let ([a, b], [da, db]) = ([&run[from], &run[*to]].map(|p| p.at), [&run[from], &run[*to]].map(depth));
                run[from..=*to].iter().enumerate().all(|(k, place)| {
                    let t = k as f32 / (*to - from) as f32;
                    place.at.distance(a.lerp(b, t)) < STRAY && (depth(place) - (da + (db - da) * t)).abs() < STEP
                })
            };
            let to = (from + 1..run.len()).take_while(fits).last().unwrap_or(from + 1);
            let ends = [run[from].at, run[to].at];
            let half_width = half_width(ends, roofs);
            let middle = (ends[0] + ends[1]) / 2.0;
            let garage = roofs.iter().any(|zone| zone.kind == GARAGE && under(zone, middle));
            out.push(ShelteredRoad {
                ends: ends.map(|end| end.to_array()),
                depths: [depth(&run[from]), depth(&run[to])],
                half_width,
                half_height: HEIGHTS[usize::from(garage)],
            });
            from = to;
        }
    }
    out
}

/// How far the roof reaches to the further side of the middle of a piece, metres.
fn half_width(ends: [Vec3; 2], roofs: &[&TrackZone]) -> f32 {
    let middle = (ends[0] + ends[1]) / 2.0;
    let side = (ends[1] - ends[0]).truncate().perp().normalize_or_zero();
    let reach = |side: Vec2| {
        let steps = (WIDTHS[0] as u32..=WIDTHS[1] as u32).map(|m| m as f32);
        steps.take_while(|m| roofs.iter().any(|zone| under(zone, middle + (side * *m).extend(0.0)))).last()
    };
    reach(side).into_iter().chain(reach(-side)).fold(WIDTHS[0], f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Places every 4 m along x, under a roof from `roof[0]` to `roof[1]`.
    fn road(length: f32, roof: [f32; 2], z: f32) -> Vec<Place> {
        (0..=(length / STEP) as usize)
            .map(|k| {
                let along = k as f32 * STEP;
                let roofed = (roof[0]..=roof[1]).contains(&along);
                Place { at: Vec3::new(along, 0.0, z), along, roofed, depth: f32::INFINITY }
            })
            .collect()
    }

    fn swept(mut places: Vec<Place>) -> Vec<Place> {
        sweep(places.iter_mut(), f32::INFINITY);
        sweep(places.iter_mut().rev(), f32::INFINITY);
        places
    }

    #[test]
    fn a_tunnel_is_deepest_in_its_middle_and_its_pieces_say_so() {
        let places = swept(road(200.0, [40.0, 140.0], 0.0));
        let pieces = pieces(&places, &[]);
        let depth_at = |x: f32| {
            let depth = |road: &ShelteredRoad| {
                let ([a, b], [from, to]) = (road.ends.map(|end| end[0]), road.depths);
                (a..=b).contains(&x).then_some(from + (to - from) * (x - a) / (b - a))
            };
            pieces.iter().find_map(depth)
        };
        assert_eq!(depth_at(20.0), None, "the open road has no piece");
        assert!(depth_at(40.0).unwrap() <= STEP, "the mouth");
        assert!((depth_at(90.0).unwrap() - 52.0).abs() < 2.0 * STEP, "the middle: {:?}", depth_at(90.0));
        assert!(pieces.len() <= 3, "straight pieces are few: {}", pieces.len());
    }

    #[test]
    fn a_street_over_a_tunnel_is_not_under_its_roof() {
        let mut segments = vec![(0, road(80.0, [0.0, 80.0], 0.0)), (1, road(80.0, [0.0, 80.0], 9.0))];
        keep_the_lowest(&mut segments);
        assert!(segments[0].1.iter().all(|place| place.roofed));
        assert!(segments[1].1.iter().all(|place| !place.roofed));
    }
}
