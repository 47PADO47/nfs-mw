//! The west side of the canyon's last hill. Carbon leaves it open, as its canyon road does not show it; the bridge does.

use super::mesh::Mesh;
use super::model::NORMAL_MAPPED;

/// The open west edge of the hill from north to south with its height, and which way the ground falls there.
const EDGE: [[f32; 5]; 15] = [
    [-2060.0, 1960.0, 392.0, 0.35, 0.94],
    [-2069.6, 1904.5, 380.6, 0.7, 0.7],
    [-2069.4, 1853.3, 371.3, 0.9, 0.4],
    [-2069.3, 1802.2, 366.4, 1.0, 0.2],
    [-2069.1, 1751.0, 360.3, 1.0, 0.1],
    [-2068.9, 1699.8, 343.5, 1.0, 0.0],
    [-2068.7, 1648.6, 304.0, 1.0, 0.0],
    [-2068.6, 1597.5, 242.1, 1.0, 0.0],
    [-2069.1, 1547.2, 176.0, 1.0, 0.0],
    [-2070.0, 1497.3, 122.1, 1.0, 0.0],
    [-2070.5, 1447.0, 79.8, 1.0, -0.1],
    [-2063.0, 1421.9, 62.7, 0.9, -0.3],
    [-2060.5, 1410.8, 51.9, 0.7, -0.7],
    [-2036.0, 1406.0, 51.0, 0.2, -1.0],
    [-2012.8, 1404.1, 50.0, 0.0, -1.0],
];
/// The middle of that edge and how far the hill reaches from it.
pub const MIDDLE: [f32; 2] = [-2120.0, 1650.0];
pub const RADIUS: f32 = 400.0;
/// How the hill falls: the height and the way out, both as parts of the edge's height.
const SIDE: [[f32; 2]; 7] =
    [[1.0, 0.0], [0.94, 0.08], [0.82, 0.16], [0.6, 0.27], [0.36, 0.36], [0.14, 0.5], [-0.05, 0.64]];
/// The stretches each part of the edge is cut into, and the rows of the side.
const PARTS: usize = 5;
const ROWS: usize = 22;
/// The gullies that run down it: how far apart they are and how deep, metres, wide ones and narrow ones.
const GULLIES: [[f32; 2]; 3] = [[118.0, 26.0], [47.0, 11.0], [19.0, 4.0]];
/// Its layers of rock: how thick each is, and how far its foot stands out.
const LAYER: f32 = 34.0;
const LEDGE: f32 = 7.0;
/// Below this height the gullies grow from nothing at the edge itself, which has to meet the hill.
const GROWS: f32 = 0.18;
const ROCK: [&str; 2] = ["TRN_CLIFFA_DESERT_01_D", "TRN_CLIFFA_DESERT_01_N"];
/// The light on it, and how much of it reaches the bottom of a gully.
const LIT: f32 = 58.0;
const DEEP: f32 = 0.5;
const REPEAT: f32 = 62.0;

/// A place on the side of the hill, how it is lit there, and how far it lies from the start of the edge.
#[derive(Clone, Copy)]
struct Spot {
    at: [f32; 3],
    lit: [u8; 4],
    along: f32,
}

pub fn build() -> Mesh {
    let mut mesh = Mesh::new("CARBON_BRIDGE_FLANK".into(), [MIDDLE[0], MIDDLE[1], 150.0]);
    let columns: Vec<_> = (0..=(EDGE.len() - 1) * PARTS).map(column).collect();
    for pair in columns.windows(2) {
        for row in 1..=ROWS {
            let corners = [pair[0][row - 1], pair[0][row], pair[1][row - 1], pair[1][row]];
            // The seams of the texture wander, so that no straight line shows where it repeats.
            let uv = |s: Spot| {
                [s.along / REPEAT + 0.12 * (s.at[2] / 41.0).sin(), -s.at[2] / REPEAT + 0.1 * (s.along / 67.0).sin()]
            };
            mesh.shaded_quad(corners.map(|s| s.at), corners.map(uv), corners.map(|s| s.lit));
        }
    }
    mesh.round();
    mesh.material(NORMAL_MAPPED, ROCK);
    mesh
}

/// The places from the edge down into the sea at the `i`th of the places along the edge.
fn column(i: usize) -> [Spot; ROWS + 1] {
    let at = (i / PARTS).min(EDGE.len() - 2);
    let t = (i - at * PARTS) as f32 / PARTS as f32;
    let [x, y, top, west, north] = std::array::from_fn(|n| EDGE[at][n] + (EDGE[at + 1][n] - EDGE[at][n]) * t);
    let turn = west.hypot(north);
    let along = (at as f32 + t) * 51.0;
    std::array::from_fn(|row| {
        let down = row as f32 / ROWS as f32;
        let height = 1.05 * (1.0 - down) - 0.05;
        let (out, depth) = (out(height), gully(along + 0.25 * top * down));
        let grown = (down / GROWS).min(1.0);
        // As deep as the hill is high there, and no deeper than it reaches out.
        let cut = depth * (top / 300.0).min(1.0) * grown;
        let z = top * height;
        let layer = (z / LAYER).rem_euclid(1.0);
        let ledge = LEDGE * (1.0 - layer) * (1.0 - layer) * grown;
        let out = (out * top + ledge - cut).max(0.0);
        let whole: f32 = GULLIES.iter().map(|g| g[1]).sum();
        let light = LIT * (1.0 - DEEP * depth / whole) * (0.86 + 0.14 * (1.0 - layer));
        let grey = |part: f32| (light * part).round() as u8;
        Spot {
            at: [x - west / turn * out, y + north / turn * out, z],
            lit: [grey(0.96), grey(0.98), grey(1.0), 255],
            along,
        }
    })
}

/// How far out the side is at a part of the edge's height.
fn out(height: f32) -> f32 {
    let next = SIDE.iter().position(|s| s[0] <= height).unwrap_or(SIDE.len() - 1).max(1);
    let ([high, from], [low, to]) = (SIDE[next - 1], SIDE[next]);
    from + (to - from) * (high - height) / (high - low)
}

/// How deep the gullies are at a place along the edge, metres: sharp ridges between round bottoms.
fn gully(along: f32) -> f32 {
    GULLIES
        .iter()
        .enumerate()
        .map(|(n, [apart, deep])| {
            let wanders = along + 0.3 * apart * (along / (apart * 2.7) + n as f32).sin();
            deep * (wanders / apart * std::f32::consts::PI).sin().abs()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_at_the_open_edge_and_ends_in_the_sea() {
        for (i, edge) in EDGE.iter().enumerate() {
            let spots = column(i * PARTS);
            let [x, y, z] = spots[0].at;
            assert!((x - edge[0]).abs() < 0.01 && (y - edge[1]).abs() < 0.01 && (z - edge[2]).abs() < 0.01);
            assert!(spots[ROWS].at[2] < -1.0);
            assert!(spots.windows(2).all(|pair| pair[1].at[2] < pair[0].at[2]));
        }
    }

    #[test]
    fn it_faces_the_sea() {
        let (solid, _) = build().finish();
        let away = solid.vertices.iter().filter(|v| v.normal[0] > 0.7 && v.normal[2] < 0.3).count();
        assert!(away * 50 < solid.vertices.len(), "{away} of {}", solid.vertices.len());
    }
}
