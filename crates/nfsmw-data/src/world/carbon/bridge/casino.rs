//! The shore below Palmont's distant casinos. Carbon ends that land in an upright black wall in the water, which none of its
//! streets shows; the bridge does. Here the land falls to the sea over rocks.

use super::mesh::Mesh;

/// The top of the wall from west to east and then north: a place, its height and which way the shore falls there.
const EDGE: [[f32; 5]; 11] = [
    [-4778.0, 1790.0, 36.0, 0.0, -1.0],
    [-4643.0, 1796.0, 49.0, 0.0, -1.0],
    [-4485.0, 1841.0, 62.0, 0.0, -1.0],
    [-4264.0, 1847.0, 51.0, 0.0, -1.0],
    [-4005.0, 1807.0, 44.0, 0.1, -1.0],
    [-3739.0, 1739.0, 35.0, 0.1, -1.0],
    [-3480.0, 1744.0, 30.0, 0.0, -1.0],
    [-3222.0, 1749.0, 25.5, 0.8, -0.6],
    [-3311.0, 2027.0, 64.0, 0.94, 0.34],
    [-3494.0, 2423.0, 64.0, 0.92, 0.39],
    [-3684.0, 2911.0, 101.0, 0.93, 0.37],
];
/// How the shore falls: the height and the way out, both as parts of the edge's height, and the metres the way out differs
/// from place to place.
const FALL: [[f32; 3]; 5] = [[1.0, 0.0, 0.0], [0.8, 0.3, 2.0], [0.48, 0.68, 4.0], [0.2, 1.0, 5.0], [-0.12, 1.35, 6.0]];
/// The parts a stretch of the edge is cut into.
const PARTS: usize = 8;
const ROCK: &str = "PAN_EXCLIFF_01_D";
const LIT: f32 = 44.0;
const REPEAT: f32 = 120.0;

/// The middle of it and how far it reaches from there.
pub const MIDDLE: [f32; 2] = [-3900.0, 1900.0];
pub const RADIUS: f32 = 1100.0;

pub fn shore() -> Mesh {
    let mut mesh = Mesh::new("CARBON_CASINO_SHORE".into(), [MIDDLE[0], MIDDLE[1], 30.0]);
    let columns: Vec<_> = (0..=(EDGE.len() - 1) * PARTS).map(column).collect();
    let mut along = 0.0;
    for (i, pair) in columns.windows(2).enumerate() {
        let next = along + (pair[1][0][0] - pair[0][0][0]).hypot(pair[1][0][1] - pair[0][0][1]);
        let lit = [i, i + 1].map(|i| {
            let grey = LIT * (1.0 + 0.16 * (i as f32 * 2.3).sin());
            [grey * 0.94, grey, grey * 1.04, 255.0].map(|v| v as u8)
        });
        for row in 1..FALL.len() {
            let corners = [pair[0][row], pair[1][row], pair[0][row - 1], pair[1][row - 1]];
            let uv = |along: f32, p: [f32; 3]| [along / REPEAT, -p[2] / REPEAT * 1.6];
            let uvs = [uv(along, corners[0]), uv(next, corners[1]), uv(along, corners[2]), uv(next, corners[3])];
            mesh.shaded_quad(corners, uvs, [lit[0], lit[1], lit[0], lit[1]]);
        }
        along = next;
    }
    mesh.material(0, [ROCK; 2]);
    mesh
}

/// The places from the edge down into the sea, at the `i`th of the places along it.
fn column(i: usize) -> [[f32; 3]; FALL.len()] {
    let at = (i / PARTS).min(EDGE.len() - 2);
    let t = (i - at * PARTS) as f32 / PARTS as f32;
    let [x, y, top, east, north] = std::array::from_fn(|n| EDGE[at][n] + (EDGE[at + 1][n] - EDGE[at][n]) * t);
    std::array::from_fn(|row| {
        let [height, out, differs] = FALL[row];
        let out = out * top + differs * (i as f32 * 1.7 + row as f32).sin();
        [x + east * out, y + north * out, top * height]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_faces_out_and_ends_in_the_sea() {
        let (solid, _) = shore().finish();
        assert!(solid.vertices.iter().all(|v| v.normal[2] > 0.0));
        assert!((0..=(EDGE.len() - 1) * PARTS).all(|i| column(i)[FALL.len() - 1][2] < -1.0));
    }
}
