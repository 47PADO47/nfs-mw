//! What lies under and beside the bridge where neither city has anything: the sea, the hillside below the park that Palmont
//! ends in there, and the west side of the canyon's last hill. The streets and the canyon road show neither open edge, the
//! bridge shows both.

use std::ops::Range;

use super::mesh::Mesh;
use super::model::NORMAL_MAPPED;

/// The water of Carbon's own distant ocean. Its nearer water lets light through and needs a shore below it.
const WATER: &str = "PAN_OCEANWATER_04_D";

/// The low and high corner of the water.
const SEA: [[f32; 2]; 2] = [[-4400.0, -4000.0], [-300.0, 6000.0]];
const LEVEL: f32 = -0.5;
const TILES: usize = 24;
/// The metres a repeat of the waves takes, and their light, as Carbon's ocean has it here.
const WAVES: f32 = 230.0;
const SEA_LIT: [u8; 4] = [64, 58, 52, 255];

/// A dark floor under the sea and all of Palmont. Its water lets light through and there are gaps between its shores: with
/// nothing below, the sky under the horizon shows there, which is bright orange at night.
const BED: [[f32; 2]; 2] = [[-10_500.0, -4000.0], [-300.0, 6000.0]];
const BED_LEVEL: f32 = -12.0;
const BED_LIT: [u8; 4] = [30, 26, 22, 255];

/// A place on the edge of the land beside the park, where towers stand on nothing.
struct Edge {
    at: [f32; 2],
    /// Which way the ground falls there, and its height.
    falls: [f32; 2],
    height: f32,
    /// How far behind it the park's own ground ends, and at what height.
    behind: [f32; 2],
    /// The height between the two, which the towers there stand on.
    crown: f32,
}

const fn edge(at: [f32; 2], falls: [f32; 2], height: f32, behind: [f32; 2], crown: f32) -> Edge {
    Edge { at, falls, height, behind, crown }
}

/// From the south side of the park's ring round the towers east of it, along the bridge and to the west. It begins at the
/// outer rim of the park's own ground all along: the ring's streets lie on the inside.
const EDGE: [Edge; 21] = [
    edge([-3660.0, 440.0], [0.1, -0.995], 71.0, [51.0, 72.0], 71.5),
    edge([-3560.0, 420.0], [0.0, -1.0], 71.0, [69.0, 72.5], 72.0),
    edge([-3440.0, 405.0], [0.21, -0.978], 72.0, [76.7, 75.5], 74.0),
    edge([-3350.0, 420.0], [0.589, -0.808], 74.0, [141.0, 73.0], 80.0),
    edge([-3240.0, 520.0], [0.967, -0.253], 80.0, [197.0, 73.0], 85.0),
    edge([-3215.0, 610.0], [0.996, -0.093], 84.0, [236.0, 74.5], 88.0),
    edge([-3200.0, 670.0], [0.982, -0.19], 86.0, [262.8, 76.0], 92.0),
    edge([-3194.0, 730.0], [0.999, -0.046], 86.0, [258.3, 83.5], 93.0),
    edge([-3190.0, 800.0], [0.999, -0.045], 86.0, [222.0, 95.0], 94.0),
    edge([-3195.0, 920.0], [0.983, 0.18], 83.0, [223.0, 91.0], 88.0),
    edge([-3240.0, 1010.0], [0.934, 0.355], 80.0, [197.0, 84.0], 84.0),
    edge([-3330.0, 1075.0], [0.825, 0.565], 80.0, [115.0, 85.0], 84.0),
    edge([-3405.0, 1110.0], [0.8, 0.6], 82.0, [50.0, 86.0], 85.0),
    edge([-3480.0, 1140.0], [0.9, 0.45], 81.5, [12.0, 82.5], 82.0),
    edge([-3540.0, 1180.0], [1.0, 0.2], 81.5, [12.0, 82.5], 82.0),
    edge([-3552.0, 1290.0], [1.0, 0.0], 81.5, [12.0, 82.5], 82.0),
    edge([-3555.0, 1390.0], [1.0, 0.15], 79.0, [12.0, 80.0], 79.5),
    edge([-3590.0, 1412.0], [0.5, 0.87], 79.0, [21.0, 80.0], 79.5),
    edge([-3650.0, 1412.0], [0.0, 1.0], 78.0, [12.0, 78.4], 78.2),
    edge([-3730.0, 1414.0], [0.0, 1.0], 77.5, [10.0, 78.5], 78.0),
    edge([-3790.0, 1424.0], [0.0, 1.0], 74.0, [12.0, 75.0], 74.5),
];
/// Where the crown is, as a part of the way back to the park's ground.
const CROWN: f32 = 0.6;
/// How the ground falls from there: metres from the edge, the height as a part of the edge's, and the metres the way out
/// differs from one place to the next.
const FALL: [[f32; 3]; 6] =
    [[0.0, 1.0, 0.0], [12.0, 0.93, 4.0], [32.0, 0.74, 9.0], [58.0, 0.48, 7.0], [92.0, 0.2, 12.0], [125.0, -0.07, 10.0]];
/// The rows of ground before the fall, which are grass.
const TOP: usize = 2;
/// The rocks at the water's edge of Carbon's own distant hills.
const CLIFF: &str = "PAN_EXCLIFF_01_D";
const CLIFF_LIT: [u8; 4] = [40, 42, 44, 255];
const CLIFF_REPEAT: f32 = 144.0;
const GRASS: &str = "TRN_GRASS_CLEANCUT_01_NG_D";
const GRASS_LIT: [u8; 4] = [70, 74, 70, 255];
const GRASS_REPEAT: f32 = 14.0;
/// The parts a stretch of the edge is cut into.
const PARTS: usize = 4;

/// The open west edge of the canyon's hill from north to south with its height, and which way the ground falls there.
const HILL: [[f32; 5]; 15] = [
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
pub const HILL_MIDDLE: [f32; 2] = [-2120.0, 1650.0];
pub const HILL_RADIUS: f32 = 400.0;
/// How the hill falls: the way out and the height, both as parts of the edge's height, and how much the way out differs
/// from one stretch to the next.
const SIDE: [[f32; 3]; 6] =
    [[0.0, 1.0, 0.0], [0.07, 0.84, 0.03], [0.2, 0.6, 0.07], [0.3, 0.36, 0.08], [0.46, 0.14, 0.1], [0.62, -0.05, 0.08]];
const ROCK: [&str; 2] = ["TRN_CLIFFA_DESERT_01_D", "TRN_CLIFFA_DESERT_01_N"];
const ROCK_LIT: [u8; 4] = [46, 46, 46, 255];
const ROCK_REPEAT: f32 = 75.0;

pub fn sea() -> Mesh {
    let mut mesh = plane("CARBON_BRIDGE_SEA", SEA, LEVEL, SEA_LIT);
    mesh.material(0, [WATER; 2]);
    mesh
}

pub fn bed() -> Mesh {
    let mut mesh = plane("CARBON_BRIDGE_BED", BED, BED_LEVEL, BED_LIT);
    mesh.material(0, [WATER; 2]);
    mesh
}

fn plane(name: &str, [low, high]: [[f32; 2]; 2], level: f32, color: [u8; 4]) -> Mesh {
    let at = |i: usize, axis: usize| low[axis] + (high[axis] - low[axis]) * i as f32 / TILES as f32;
    let mut mesh = Mesh::new(name.into(), [at(TILES / 2, 0), at(TILES / 2, 1), level]);
    for (i, j) in (0..TILES).flat_map(|i| (0..TILES).map(move |j| (i, j))) {
        let corners = [[i, j], [i + 1, j], [i, j + 1], [i + 1, j + 1]].map(|[i, j]| [at(i, 0), at(j, 1), level]);
        mesh.quad(corners, corners.map(|[x, y, _]| [x / WAVES, y / WAVES]), color);
    }
    mesh
}

pub fn bank() -> Mesh {
    let mut mesh = Mesh::new("CARBON_BRIDGE_BANK".into(), [-3400.0, 1000.0, 40.0]);
    let grass = |_: f32, [x, y, z]: [f32; 3]| [(x + z) / GRASS_REPEAT, y / GRASS_REPEAT];
    strips(&mut mesh, 1..TOP + 1, GRASS_LIT, grass);
    mesh.material(0, [GRASS; 2]);
    let rock = |along: f32, [_, _, z]: [f32; 3]| [along / CLIFF_REPEAT, -z / CLIFF_REPEAT];
    strips(&mut mesh, TOP + 1..ROWS, CLIFF_LIT, rock);
    mesh.material(0, [CLIFF; 2]);
    mesh
}

/// Adds the ground between each of the `rows` and the one before it, all along the edge.
fn strips(mesh: &mut Mesh, rows: Range<usize>, lit: [u8; 4], uv: impl Fn(f32, [f32; 3]) -> [f32; 2]) {
    let mut along = 0.0;
    for i in 0..(EDGE.len() - 1) * PARTS {
        let [from, to] = [down(i), down(i + 1)];
        let next = along + (to[TOP][0] - from[TOP][0]).hypot(to[TOP][1] - from[TOP][1]);
        for row in rows.clone() {
            let corners = [from[row - 1], from[row], to[row - 1], to[row]];
            let uvs = [(along, corners[0]), (along, corners[1]), (next, corners[2]), (next, corners[3])];
            mesh.quad(corners, uvs.map(|(along, p)| uv(along, p)), lit);
        }
        along = next;
    }
}

const ROWS: usize = FALL.len() + TOP;

/// The places from the park's ground over the edge down to the water, at the `i`th of the places along the edge.
fn down(i: usize) -> [[f32; 3]; ROWS] {
    let at = (i / PARTS).min(EDGE.len() - 2);
    let (from, to, t) = (&EDGE[at], &EDGE[at + 1], (i - at * PARTS) as f32 / PARTS as f32);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    let mix2 = |a: [f32; 2], b: [f32; 2]| [mix(a[0], b[0]), mix(a[1], b[1])];
    let (edge, falls, behind) = (mix2(from.at, to.at), mix2(from.falls, to.falls), mix2(from.behind, to.behind));
    let (height, crown) = (mix(from.height, to.height), mix(from.crown, to.crown));
    let place = |out: f32, z: f32| [edge[0] + falls[0] * out, edge[1] + falls[1] * out, z];
    std::array::from_fn(|row| match row {
        0 => place(-behind[0], behind[1]),
        1 => place(-behind[0] * CROWN, crown),
        _ => {
            let [out, part, differs] = FALL[row - TOP];
            place(out + differs * (i as f32 * 1.9 + row as f32).sin(), part * height)
        }
    })
}

pub fn flank() -> Mesh {
    let place = |i: usize, [out, height, differs]: [f32; 3]| {
        let [x, y, top, west, north] = HILL[i];
        let out = (out + differs * (i as f32 * 2.4).sin()) * top;
        [x - west * out, y + north * out, top * height]
    };
    let mut mesh = Mesh::new("CARBON_BRIDGE_FLANK".into(), [HILL_MIDDLE[0], HILL_MIDDLE[1], 150.0]);
    for (i, side) in (1..HILL.len()).flat_map(|i| SIDE.windows(2).map(move |side| (i, side))) {
        let corners = [place(i - 1, side[0]), place(i - 1, side[1]), place(i, side[0]), place(i, side[1])];
        let uv = |[x, y, z]: [f32; 3]| [(y + 0.3 * x) / ROCK_REPEAT, -z / ROCK_REPEAT];
        mesh.quad(corners, corners.map(uv), ROCK_LIT);
    }
    mesh.material(NORMAL_MAPPED, ROCK);
    mesh
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::world::carbon::bridge::bridge;
    use crate::world::carbon::place::to_map;

    #[test]
    fn the_bank_stays_under_the_bridge() {
        for step in 0..100 {
            let [x, y, z] = bridge().line.at(bridge().line.length - step as f32 * 3.0).position;
            for i in 0..=(EDGE.len() - 1) * PARTS {
                for rows in down(i).windows(2) {
                    let near =
                        (0..=20).map(|k| [0, 1, 2].map(|a| rows[0][a] + (rows[1][a] - rows[0][a]) * k as f32 / 20.0));
                    let under = near.filter(|p| (p[0] - x).hypot(p[1] - y) < 12.0);
                    under.for_each(|p| assert!(p[2] < z - 1.8, "{p:?} at {x} {y} {z}"));
                }
            }
        }
    }

    /// The bank fills the empty land beside Palmont's streets, and none of it comes up through them.
    #[test]
    #[ignore = "needs Carbon (set NFSC_GAME_DIR)"]
    fn the_bank_stays_under_the_streets() {
        let Some(carbon) = crate::world::carbon::open_install(None).unwrap() else { return };
        let city = crate::world::carbon::CarbonCity::load(&carbon).unwrap();
        let floor: Vec<[Vec3; 3]> = city
            .collision
            .values()
            .flat_map(|pack| pack.instances.iter().map(move |i| (i, &pack.articles[usize::from(i.article)])))
            .flat_map(|(i, article)| {
                let place = |p| Vec3::from_array(to_map(i.to_world(p)));
                article.strips.iter().flat_map(|s| s.triangles()).map(move |t| t.pts.map(place))
            })
            .filter(|t| t.iter().any(|p| p.x > -4000.0 && p.x < -3000.0 && p.y > 0.0))
            .collect();
        let street = |p: Vec3| floor.iter().filter_map(|t| height_in(t, p)).fold(f32::INFINITY, f32::min);
        let mut over = Vec::new();
        for i in 1..=(EDGE.len() - 1) * PARTS {
            let [from, to] = [down(i - 1), down(i)].map(|rows| rows.map(Vec3::from_array));
            for row in 1..=TOP + 1 {
                for n in 0..100 {
                    let (across, on) = ((n / 10) as f32 / 9.0, (n % 10) as f32 / 9.0);
                    let p = from[row - 1].lerp(from[row], across).lerp(to[row - 1].lerp(to[row], across), on);
                    over.extend((street(p) < p.z + 0.2).then_some(p));
                }
            }
        }
        assert!(
            over.is_empty(),
            "{} places, {:?}",
            over.len(),
            over.iter().step_by(over.len() / 20 + 1).collect::<Vec<_>>()
        );
    }

    /// The height of a triangle over or under `p`.
    fn height_in([a, b, c]: &[Vec3; 3], p: Vec3) -> Option<f32> {
        let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
        let u = ((b.y - c.y) * (p.x - c.x) + (c.x - b.x) * (p.y - c.y)) / d;
        let v = ((c.y - a.y) * (p.x - c.x) + (a.x - c.x) * (p.y - c.y)) / d;
        let w = 1.0 - u - v;
        (u.min(v).min(w) >= 0.0).then_some(u * a.z + v * b.z + w * c.z)
    }
}
