//! The roads made here in the road network: Rockport's highway, the exit, the canyon's own road and the bridge to Palmont.

use anyhow::{Context, Result};
use blackbox_roads::{RoadNetwork, RoadNode, RoadSegment, flags};
use glam::Vec3;

use super::line::Line;
use super::{bridge, exit};
use crate::world::carbon::place::to_physics;

/// The metres between the nodes.
const NODES: f32 = 80.0;
/// How near to an end of a line the road has to pass that it is linked with.
const NEAR: f32 = 120.0;

/// Links the roads that are there with the ones made here.
pub fn join(net: &mut RoadNetwork) -> Result<()> {
    link(net, &exit().line).context("the exit from Rockport")?;
    link(net, &bridge().line).context("the bridge to Palmont")
}

/// Adds the road along `line`, from the node nearest to its start to the one nearest to its end. Its lanes are those of the
/// narrower of the two roads.
fn link(net: &mut RoadNetwork, line: &Line) -> Result<()> {
    let start = nearest_node(net, line, 0.0).context("no road passes where it begins")?;
    let end = nearest_node(net, line, line.length).context("no road passes where it ends")?;
    let lanes = |n: u16| net.profiles.get(usize::from(net.node(n).profile)).map_or(usize::MAX, |p| p.zones.len());
    let narrow = usize::from(lanes(end) < lanes(start));
    let profile = net.node([start, end][narrow]).profile;
    let direction = |along: f32| {
        let (a, b) = (line.at(along - 0.5).position, line.at(along + 0.5).position);
        (Vec3::from_array(to_physics(b)) - Vec3::from_array(to_physics(a))).normalize_or_zero()
    };
    let (out, into) = (direction(0.0), direction(line.length));
    let mirrored = [is_mirrored(net, start, out), is_mirrored(net, end, into)];
    let count = (line.length / NODES).round().max(2.0) as usize;
    let first = u16::try_from(net.nodes.len()).context("too many road nodes")?;
    let mut places = vec![(start, net.node(start).position, out)];
    for i in 1..count {
        let along = line.length * i as f32 / count as f32;
        let position = Vec3::from_array(to_physics(line.at(along).position));
        net.nodes.push(RoadNode { position, profile, segments: Vec::new() });
        places.push((first + i as u16 - 1, position, direction(along)));
    }
    places.push((end, net.node(end).position, into));
    let segments = places.len() - 1;
    for (at, pair) in places.windows(2).enumerate() {
        let [(from, a, leaving), (to, b, arriving)] = [pair[0], pair[1]];
        let length = a.distance(b);
        let turned = |mirrored: bool, flag: u16| if mirrored { flag } else { 0 };
        // The nodes between have the narrow road's lanes, stored the way they are there.
        let sides = turned(mirrored[if at == 0 { 0 } else { narrow }], flags::START_INVERTED)
            | turned(mirrored[if at + 1 == segments { 1 } else { narrow }], flags::END_INVERTED);
        let segment = RoadSegment {
            packed_xz: None,
            nodes: [from, to],
            length,
            road: None,
            flags: flags::CURVED | sides,
            start_handle: leaving * length / 3.0,
            end_handle: -arriving * length / 3.0,
        };
        let index = u16::try_from(net.segments.len()).context("too many road segments")?;
        net.segments.push(segment);
        for node in [from, to] {
            net.nodes[usize::from(node)].segments.push(index);
        }
    }
    Ok(())
}

/// Whether the profile of `node` is stored for the way opposite to `way`: segments flag the ends where theirs is.
fn is_mirrored(net: &RoadNetwork, node: u16, way: Vec3) -> bool {
    let Some(segment) = net.node(node).segments.first().map(|&s| net.segment(s)) else { return false };
    let [a, b] = segment.nodes.map(|n| net.node(n).position);
    let flag = if segment.nodes[1] == node { flags::END_INVERTED } else { flags::START_INVERTED };
    let with_it = (b - a).dot(way) >= 0.0;
    segment.has(flag) == with_it
}

fn nearest_node(net: &RoadNetwork, line: &Line, along: f32) -> Option<u16> {
    let place = Vec3::from_array(to_physics(line.at(along).position));
    let (index, distance) = net
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (i, node.position.distance(place)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    (distance < NEAR).then_some(index as u16)
}
