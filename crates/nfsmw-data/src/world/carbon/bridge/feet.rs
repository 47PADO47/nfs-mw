//! The feet of Palmont's towers beside the bridge. They hang in the air behind the trees of the park, some of them 60 m
//! up, which no street of the city shows and the bridge does.

use super::mesh::Mesh;
use super::model::NORMAL_MAPPED;

/// The towers: the middle, half the width and the depth, the degrees they are turned by, and the height they start at.
const TOWERS: [[f32; 6]; 10] = [
    [-3735.6, 1439.9, 11.3, 7.3, 0.0, 91.6],
    [-3758.8, 1470.8, 10.1, 12.6, 51.0, 88.4],
    [-3674.1, 1479.8, 24.7, 12.0, 0.0, 65.4],
    [-3414.0, 1098.0, 18.8, 19.5, 0.0, 101.9],
    [-3336.8, 1041.4, 38.4, 28.0, 88.5, 92.5],
    [-3495.8, 1183.9, 15.2, 21.4, 0.0, 95.1],
    [-3474.3, 1253.6, 20.7, 20.8, 0.5, 85.9],
    [-3484.3, 1317.1, 12.4, 25.3, 77.5, 81.0],
    [-3528.1, 1357.4, 11.3, 11.5, -24.2, 106.5],
    [-3314.9, 1190.6, 21.3, 33.0, 40.0, 55.6],
];
/// How far a foot stands inside its tower's walls, how far it reaches into them, and the height all of them go down to.
const INSIDE: f32 = 0.4;
const INTO: f32 = 0.3;
const DOWN: f32 = -5.0;
const WALL: [&str; 2] = ["ARC_CONCRETE_GRUNGY_03_D", "ARC_CONCRETE_GRUNGY_03_N"];
const WALL_LIT: [u8; 4] = [40, 43, 45, 255];
const REPEAT: f32 = 9.0;

pub fn build() -> Mesh {
    let mut mesh = Mesh::new("CARBON_BRIDGE_FEET".into(), [-3500.0, 1250.0, 40.0]);
    for tower in &TOWERS {
        let (corners, top) = (corners(tower), tower[5] + INTO);
        for i in 0..4 {
            let ([ax, ay], [bx, by]) = (corners[i], corners[(i + 1) % 4]);
            let (wide, high) = ((bx - ax).hypot(by - ay) / REPEAT, (top - DOWN) / REPEAT);
            let places = [[ax, ay, DOWN], [bx, by, DOWN], [ax, ay, top], [bx, by, top]];
            mesh.quad(places, [[0.0, high], [wide, high], [0.0, 0.0], [wide, 0.0]], WALL_LIT);
        }
    }
    mesh.material(NORMAL_MAPPED, WALL);
    mesh
}

/// The corners of a tower's foot, anticlockwise from above.
fn corners(&[x, y, width, depth, turned, _]: &[f32; 6]) -> [[f32; 2]; 4] {
    let (sin, cos) = turned.to_radians().sin_cos();
    let (width, depth) = (width - INSIDE, depth - INSIDE);
    [[-width, -depth], [width, -depth], [width, depth], [-width, depth]]
        .map(|[u, v]| [x + u * cos - v * sin, y + u * sin + v * cos])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::carbon::bridge::bridge;

    #[test]
    fn no_foot_stands_in_the_road() {
        let line = &bridge().line;
        for step in 0..150 {
            let [x, y, z] = line.at(line.length - step as f32 * 2.0).position;
            for tower in TOWERS.iter().filter(|tower| tower[5] > z - 1.8) {
                let near = corners(tower).iter().map(|c| (c[0] - x).hypot(c[1] - y)).fold(f32::MAX, f32::min);
                assert!(near > 12.0, "{tower:?} is {near} m from {x} {y}");
            }
        }
    }
}
