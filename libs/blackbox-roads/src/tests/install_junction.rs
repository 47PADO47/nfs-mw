//! The traffic exit rule against a real install (set `NFSMW_GAME_DIR`).
//! Spec: `docs/specs/ai-road-network.md` section 4.3.

use glam::{Vec2, Vec3};

use super::install::network;
use crate::{RoadNetwork, flags, forward_traffic_lanes, rightmost_entrance, travel_profile};

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// Where the far end of `connector` lies as seen from `node` by a driver leaving along `away`: 0 straight behind,
/// positive round to the right, in radians.
fn side(net: &RoadNetwork, node: u16, connector: u16, away: Vec2) -> Option<f32> {
    let far = net.segment(connector).other_node(node)?;
    let to_far = flat(net.node(far).position - net.node(node).position);
    let right = Vec2::new(away.y, -away.x);
    Some(to_far.dot(right).atan2(to_far.dot(-away)))
}

/// On the shipped network the rightmost entrance of a road is the connector that comes in from furthest right:
/// 496 of the 541 road ends with an entrance. The rule reads the mirror flag of the road entered in place of the
/// connector's own, so at some ends it counts other connectors than the ones traffic arrives over.
#[test]
#[ignore = "needs a game install; set NFSMW_GAME_DIR"]
fn real_install_rightmost_entrances_come_in_from_the_right() {
    let Some(net) = network() else { return };
    let (mut ends, mut found, mut furthest, mut on_the_right) = (0, 0, 0, 0);
    for exit in 0..net.segments.len() as u16 {
        let road = net.segment(exit);
        if road.is_decision() || road.has(flags::NO_TRAFFIC) {
            continue;
        }
        for (node, handle) in [(road.nodes[0], road.start_handle), (road.nodes[1], road.end_handle)] {
            // Connectors a traffic car can arrive over: lanes towards the node at their far end, by their own flags.
            let arrives = |c: u16| {
                let towards = usize::from(net.segment(c).nodes[1] == node);
                !forward_traffic_lanes(&travel_profile(&net, c, towards, false)).is_empty()
            };
            let connectors: Vec<u16> = net
                .node(node)
                .segments
                .iter()
                .copied()
                .filter(|&s| s != exit && net.segment(s).nodes.contains(&node) && arrives(s))
                .collect();
            if connectors.len() < 2 {
                continue;
            }
            ends += 1;
            let Some(entrance) = rightmost_entrance(&net, node, exit) else { continue };
            found += 1;
            let Some(away) = flat(handle).try_normalize() else { continue };
            let sides: Vec<(u16, f32)> =
                connectors.iter().filter_map(|&c| Some((c, side(&net, node, c, away)?))).collect();
            let Some(&(rightmost, _)) = sides.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
            furthest += usize::from(rightmost == entrance);
            on_the_right += usize::from(sides.iter().any(|&(c, side)| c == entrance && side > 0.0));
        }
    }
    eprintln!(
        "{ends} road ends with connectors, {found} with an entrance: {furthest} furthest right, {on_the_right} right"
    );
    assert!(found > 500, "{found} entrances");
    assert!(furthest * 10 >= found * 9, "{furthest} of {found} entrances come in from furthest right");
}
