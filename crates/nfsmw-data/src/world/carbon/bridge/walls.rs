//! The parapets along the roads made here, and the concrete across a road that leads nowhere.

use super::line::Station;
use super::mesh::Mesh;
use super::model::{Edge, Face, LIT, REPEAT, extrude, extrude_to};
use super::road::Road;

/// How wide and how high a parapet is.
pub(super) const PARAPET: [f32; 2] = [0.35, 1.0];
/// How far the deck of a road on piers reaches down.
pub(super) const DEPTH: f32 = 1.8;
/// The bottom of the outside of a parapet where the deck lies on land.
const FOOT: f32 = 6.0;
const SHADED: [u8; 4] = [48, 48, 50, 127];

/// The parapets of `road` between two places of its line, and the underside of its deck where it stands on piers.
pub(super) fn along(mesh: &mut Mesh, road: &Road, pair: &[Station]) {
    let middle = (pair[0].along + pair[1].along) / 2.0;
    if road.tunnel.contains(&middle) {
        return;
    }
    let raised = road.raised.contains(&middle);
    let depth = if raised { DEPTH } else { FOOT };
    for (side, right) in [-1.0, 1.0].into_iter().enumerate() {
        let range = &road.walls[side].range;
        if !range.contains(&middle) {
            continue;
        }
        extrude_to(mesh, road, pair, REPEAT, &parapet(right, depth), |along| road.parapet(side, along));
        for (at, onward) in [(&pair[0], 1.0), (&pair[1], -1.0)] {
            if at.along == range.start || at.along == range.end {
                end(mesh, road, at, right, onward, [road.parapet(side, at.along), depth]);
            }
        }
    }
    if raised {
        extrude(mesh, road, pair, REPEAT, &[underside()]);
    }
}

/// The parapet of one side: its top, its inside and its outside down to `depth` below the deck.
fn parapet(side: f32, depth: f32) -> Vec<Face> {
    let [width, top] = PARAPET;
    let (inner, outer) = (Edge::Side(0.0f32.copysign(side)), Edge::Side(width * side));
    let mut faces = vec![
        ((inner, 0.0), (inner, top), [0.7, 0.2]),
        ((inner, top), (outer, top), [0.2, 0.1]),
        ((outer, top), (outer, -depth), [0.1, 0.1 + 0.8 * (top + depth) / (top + DEPTH)]),
    ];
    if side < 0.0 {
        faces = faces.into_iter().map(|(from, to, [a, b])| (to, from, [b, a])).collect();
    }
    faces.into_iter().map(|(from, to, u)| Face { from, to, u, color: LIT }).collect()
}

/// The face a parapet ends in, seen from outside it: `onward` is 1 where it begins and -1 where it ends.
fn end(mesh: &mut Mesh, road: &Road, at: &Station, side: f32, onward: f32, [height, depth]: [f32; 2]) {
    let [width, top] = PARAPET;
    let half = road.half_width(at.along);
    let (low, high) = (-depth, top * height);
    let [near, far] = if side * onward > 0.0 { [half, half + width] } else { [half + width, half] };
    let corners = [(near, low), (far, low), (near, high), (far, high)].map(|(out, up)| at.beside(out * side, up));
    let v = (high - low) / REPEAT;
    let color = road.lit(at.along, LIT);
    mesh.quad(corners, [[0.2, 0.0], [0.3, 0.0], [0.2, v], [0.3, v]], color);
}

fn underside() -> Face {
    let edge = |out: f32| (Edge::Side(out), -DEPTH);
    Face { from: edge(PARAPET[0]), to: edge(-PARAPET[0]), u: [0.2, 0.9], color: SHADED }
}

/// Concrete across a road that is there, from one point of it to another.
pub(super) fn block(index: usize, [from, to]: [[f32; 3]; 2]) -> Mesh {
    let [a, b] = [from, to].map(glam::Vec3::from_array);
    let along = (b - a).normalize_or_zero();
    let across = glam::Vec3::new(along.y, -along.x, 0.0).normalize_or_zero();
    let mut mesh = Mesh::new(format!("CARBON_CLOSED_{index}"), ((a + b) / 2.0).to_array());
    let [width, top] = PARAPET;
    let ring = [(-width, -0.5), (-width / 2.0, top), (width / 2.0, top), (width, -0.5)];
    let corner = |end: glam::Vec3, (side, up): (f32, f32)| (end + across * side + glam::Vec3::Z * up).to_array();
    let v = a.distance(b) / REPEAT;
    for pair in ring.windows(2) {
        let corners = [corner(a, pair[0]), corner(a, pair[1]), corner(b, pair[0]), corner(b, pair[1])];
        mesh.quad(corners, [[0.2, 0.0], [0.7, 0.0], [0.2, v], [0.7, v]], LIT);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::super::exit;
    use super::*;

    #[test]
    fn an_end_of_a_parapet_faces_away_from_it() {
        let road = exit();
        for (side, right) in [(0, -1.0), (1, 1.0)] {
            let range = &road.walls[side].range;
            for (along, onward) in [(range.start, 1.0), (range.end, -1.0)] {
                let at = road.line.at(along);
                let mut mesh = Mesh::new(String::new(), at.position);
                end(&mut mesh, road, &at, right, onward, [1.0, 1.0]);
                let (sin, cos) = at.heading.sin_cos();
                let (solid, _) = mesh.finish();
                let [x, y, _] = solid.vertices[0].normal;
                assert!((x * cos + y * sin) * onward < -0.9, "{side} {along}");
            }
        }
    }
}
