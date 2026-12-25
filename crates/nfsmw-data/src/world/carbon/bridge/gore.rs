//! The ground between Rockport's highway and the road that leaves it, up to where the wall between them has begun: asphalt,
//! as the hill that lay there is pressed down.

use super::exit;
use super::mesh::Mesh;
use super::model::{LIT, ROAD};
use super::surface::SLIP_ROAD;

/// Where along the exit it lies, and how far apart the places are that it is made between.
const FROM: f32 = 56.0;
const PARTS: usize = 10;
const STEP: f32 = 4.0;
/// How far it reaches from the edge of the exit, where it lies under the highway, and how far it falls to there.
const OUT: f32 = 3.0;
const DOWN: f32 = 0.2;
/// The places in the texture of the shoulder at the edge and out there.
const ACROSS: [f32; 2] = [0.15, 0.9];

/// Its cross-sections: the outer place, the one at the edge of the exit, and how far along that is.
fn sections() -> impl Iterator<Item = ([[f32; 3]; 2], f32)> {
    let road = exit();
    (0..=PARTS).map(move |i| {
        let along = FROM + i as f32 * STEP;
        let (station, half) = (road.line.at(along), road.half_width(along));
        ([station.beside(-half - OUT, -DOWN), station.beside(-half, 0.0)], along)
    })
}

pub(super) fn build() -> Mesh {
    let all: Vec<_> = sections().collect();
    let mut mesh = Mesh::new("CARBON_EXIT_GORE".into(), all[PARTS / 2].0[1]);
    for pair in all.windows(2) {
        let [(near, from), (far, to)] = [pair[0], pair[1]];
        let v = [from, to].map(|along| along / SLIP_ROAD.repeat);
        let uv = [[ACROSS[1], v[0]], [ACROSS[0], v[0]], [ACROSS[1], v[1]], [ACROSS[0], v[1]]];
        mesh.quad([near[0], near[1], far[0], far[1]], uv, LIT);
    }
    mesh.glossy(ROAD, SLIP_ROAD.strips[0].textures);
    mesh
}

/// The same for the wheels of a car.
pub(super) fn floor() -> Vec<[[f32; 3]; 3]> {
    let all: Vec<_> = sections().map(|(places, _)| places).collect();
    all.windows(2).flat_map(|p| [[p[0][0], p[0][1], p[1][0]], [p[0][1], p[1][1], p[1][0]]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_faces_up() {
        let (solid, _) = build().finish();
        assert!(solid.vertices.iter().all(|v| v.normal[2] > 0.9));
    }
}
