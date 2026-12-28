//! The tunnel of a road made here: its walls and ceiling, and the front around each of its mouths.

use blackbox_roads::TrackZone;
use glam::Vec2;

use super::line::Station;
use super::mesh::Mesh;
use super::model::{Edge, Face, NORMAL_MAPPED, extrude};
use super::road::Road;
use super::{exit, zones};

const WALL: [&str; 2] = ["ARC_CONCRETE_TUNNELWALL_02_D", "ARC_CONCRETE_TUNNELWALL_02_N"];
const ROOF: [&str; 2] = ["ARC_TUNNEL_ROOFA_01_D", "ARC_TUNNEL_ROOFA_01_N"];
pub(super) const FRONT: [&str; 2] = ["ARC_WALL_ROCK_01_D", "ARC_WALL_ROCK_01_N"];

/// The type of a tunnel's zone (`docs/formats/road-network.md`).
const TUNNEL: u32 = 3;
/// Into how many zones the tunnel is cut, and the steps along each.
const PIECES: usize = 6;
const STEPS: usize = 7;
const SEAM: f32 = 0.5;
/// The height of the walls and of the ceiling, and how far the ceiling's edge is in from them.
const SPRING: f32 = 4.6;
pub const CEILING: f32 = 6.6;
const HAUNCH: f32 = 2.4;
/// The metres one repeat of the textures takes along the tunnel.
const REPEAT: f32 = 8.0;
const DIM: [u8; 4] = [58, 62, 66, 127];
/// How far the front reaches beside and above the opening, and back into the hill.
const AROUND: [f32; 2] = [9.0, 6.0];
const BACK: f32 = 12.0;
pub(super) const FRONT_REPEAT: f32 = 9.0;
pub(super) const FRONT_LIT: [u8; 4] = [92, 92, 92, 127];

/// Adds the part of the tunnel that lies between `stations`.
pub(super) fn inside(mesh: &mut Mesh, road: &Road, stations: &[Station]) {
    let within: Vec<_> = stations.iter().copied().filter(|s| holds(road, s.along)).collect();
    if within.len() < 2 {
        return;
    }
    let wall = |side: f32, up: f32| (Edge::Side(0.0f32.copysign(side)), up);
    let color = DIM;
    let walls = [
        Face { from: wall(1.0, 0.0), to: wall(1.0, SPRING), u: [1.0, 0.0], color },
        Face { from: wall(-1.0, SPRING), to: wall(-1.0, 0.0), u: [0.0, 1.0], color },
    ];
    extrude(mesh, road, &within, REPEAT, &walls);
    mesh.material(NORMAL_MAPPED, WALL);
    let half = road.half_width(within[0].along);
    let edge = |right: f32| (Edge::Lane(right), CEILING);
    let roof = [
        Face { from: wall(1.0, SPRING), to: edge(half - HAUNCH), u: [0.0, 0.3], color },
        Face { from: edge(half - HAUNCH), to: edge(HAUNCH - half), u: [0.3, 1.7], color },
        Face { from: edge(HAUNCH - half), to: wall(-1.0, SPRING), u: [1.7, 2.0], color },
    ];
    extrude(mesh, road, &within, REPEAT, &roof);
    mesh.material(NORMAL_MAPPED, ROOF);
}

fn holds(road: &Road, along: f32) -> bool {
    (road.tunnel.start..=road.tunnel.end).contains(&along) && !road.tunnel.is_empty()
}

/// The tunnel as the zones the police, the sound, the cameras and the rain know one by: one after the other, as the renderer
/// takes roofs of at most sixteen corners.
pub fn track_zones() -> Vec<TrackZone> {
    let road = exit();
    let length = (road.tunnel.end - road.tunnel.start) / PIECES as f32;
    (0..PIECES)
        .map(|index| {
            let from = road.tunnel.start + length * index as f32;
            // They reach into each other a little, so that no drop falls between them.
            track_zone(road, [(from - SEAM).max(road.tunnel.start), (from + length + SEAM).min(road.tunnel.end)])
        })
        .collect()
}

fn track_zone(road: &Road, [from, to]: [f32; 2]) -> TrackZone {
    let strip = zones::strip_of(&road.line, [from, to], road.half_widths()[0], 0, STEPS);
    let heights = (0..=STEPS).map(|i| road.line.at(from + (to - from) * i as f32 / STEPS as f32).position[2]);
    TrackZone {
        kind: TUNNEL,
        position: strip.centre.into(),
        direction: Vec2::from_angle(road.line.at((from + to) / 2.0).heading),
        // A zone's elevation is its ceiling: all of the road is under it.
        elevation: heights.fold(f32::NEG_INFINITY, f32::max) + CEILING,
        visit_info: 0,
        data: [0; 4],
        bbox_min: strip.bbox_min.into(),
        bbox_max: strip.bbox_max.into(),
        polygon: strip.points.into_iter().map(Vec2::from_array).collect(),
    }
}

/// The front of each mouth: what is seen of it from the road outside.
pub(super) fn portals(road: &Road) -> Vec<Mesh> {
    if road.tunnel.is_empty() {
        return Vec::new();
    }
    let ends = [(road.tunnel.start, 1.0), (road.tunnel.end, -1.0)];
    ends.into_iter().enumerate().map(|(index, (along, onward))| front(road, index, along, onward)).collect()
}

fn front(road: &Road, index: usize, along: f32, onward: f32) -> Mesh {
    let station = road.line.at(along);
    let half = road.half_width(along);
    let mut mesh = Mesh::new(format!("CARBON_{}_MOUTH_{index}", road.name), station.position);
    // To the right as seen by whoever drives in.
    let place = |[right, up]: [f32; 2]| station.beside(right * onward, up);
    let outer = half + AROUND[0];
    let top = CEILING + AROUND[1];
    let inner = half - HAUNCH;
    let panels: [[[f32; 2]; 4]; 5] = [
        [[-outer, -1.0], [-half, -1.0], [-outer, SPRING], [-half, SPRING]],
        [[half, -1.0], [outer, -1.0], [half, SPRING], [outer, SPRING]],
        [[-outer, SPRING], [-half, SPRING], [-outer, CEILING], [-inner, CEILING]],
        [[half, SPRING], [outer, SPRING], [inner, CEILING], [outer, CEILING]],
        [[-outer, CEILING], [outer, CEILING], [-outer, top], [outer, top]],
    ];
    for corners in panels {
        mesh.quad(corners.map(place), corners.map(|p| p.map(|v| v / FRONT_REPEAT)), FRONT_LIT);
    }
    // Its sides and top go back to where the hill closes over them.
    let (sin, cos) = station.heading.sin_cos();
    let behind = |p: [f32; 2]| {
        let [x, y, z] = place(p);
        [x + cos * onward * BACK, y + sin * onward * BACK, z]
    };
    for [a, b] in [[[-outer, -1.0], [-outer, top]], [[-outer, top], [outer, top]], [[outer, top], [outer, -1.0]]] {
        let u = (a[0] - b[0]).hypot(a[1] - b[1]) / FRONT_REPEAT;
        let v = BACK / FRONT_REPEAT;
        mesh.quad([place(a), place(b), behind(a), behind(b)], [[0.0, 0.0], [u, 0.0], [0.0, v], [u, v]], FRONT_LIT);
    }
    mesh.material(NORMAL_MAPPED, FRONT);
    mesh
}

#[cfg(test)]
mod tests {
    use super::super::roads;
    use super::*;

    #[test]
    fn a_roof_the_renderer_takes_is_over_the_whole_tunnel() {
        let (road, zones) = (exit(), track_zones());
        assert!(zones.iter().all(|zone| zone.polygon.len() <= 16));
        for i in 0..=400 {
            let along = road.tunnel.start + 0.1 + (road.tunnel.end - road.tunnel.start - 0.2) * i as f32 / 400.0;
            for right in [-6.5, 0.0, 6.5] {
                let [x, y, z] = road.line.at(along).beside(right, CEILING - 0.5);
                let covered = zones.iter().any(|zone| zone.elevation >= z && zone.contains(Vec2::new(x, y)));
                assert!(covered, "{along} m along, {right} m to the right");
            }
        }
    }

    #[test]
    fn each_mouth_faces_whoever_drives_in() {
        for road in roads().into_iter().filter(|road| !road.tunnel.is_empty()) {
            for (mesh, (along, onward)) in
                portals(road).into_iter().zip([(road.tunnel.start, 1.0), (road.tunnel.end, -1.0)])
            {
                let (sin, cos) = road.line.at(along).heading.sin_cos();
                let (solid, _) = mesh.finish();
                // The first five quads are the front itself.
                for v in &solid.vertices[..20] {
                    assert!((v.normal[0] * cos + v.normal[1] * sin) * onward < -0.99, "{:?}", v.normal);
                }
            }
        }
    }
}
