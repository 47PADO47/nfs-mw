//! The stone walls that hold the hill back where a road runs through a cutting: the ground behind them is torn open there.

use super::line::Station;
use super::mesh::Mesh;
use super::model::{CONCRETE, NORMAL_MAPPED, PARAPET};
use super::road::Road;
use super::tunnel::{FRONT, FRONT_LIT, FRONT_REPEAT};

/// How far apart the places are that a wall is made between, and how wide its cap is: it covers the torn ground.
const STEP: f32 = 4.0;
const CAP: f32 = 3.8;
/// How far the back of the cap lies below its front.
const FALL: f32 = 0.35;
const CAP_LIT: [u8; 4] = [50, 50, 50, 127];

/// The walls along both sides of `road`, if it has any.
pub(super) fn walls(road: &Road) -> Option<Mesh> {
    let first = road.cutting.iter().find_map(|tops| tops.first())?;
    let mut mesh = Mesh::new(format!("CARBON_{}_CUTTING", road.name), road.line.at(first[0]).position);
    let sides = || [-1.0, 1.0].into_iter().zip(road.cutting);
    for (side, tops) in sides() {
        for pair in places(road, tops).windows(2) {
            let foot = |(station, _): (Station, f32)| (out(road, &station, side, 0.0), station.along);
            let [(a, from), (b, to)] = [foot(pair[0]), foot(pair[1])];
            let up = |[x, y, _]: [f32; 3], top: f32| [x, y, top];
            let (high_a, high_b) = (up(a, pair[0].1), up(b, pair[1].1));
            let uv = |p: [f32; 3], along: f32| [along / FRONT_REPEAT, p[2] / FRONT_REPEAT];
            let quad = [(a, from), (high_a, from), (b, to), (high_b, to)];
            // Turned so that it shows the road its face.
            let quad = if side > 0.0 { quad } else { [quad[1], quad[0], quad[3], quad[2]] };
            mesh.quad(quad.map(|(p, _)| p), quad.map(|(p, along)| uv(p, along)), FRONT_LIT);
        }
    }
    mesh.material(NORMAL_MAPPED, FRONT);
    for (side, tops) in sides() {
        for pair in places(road, tops).windows(2) {
            let edge = |(station, top): (Station, f32), by: f32| {
                let [x, y, _] = out(road, &station, side, by);
                [x, y, top - FALL * by / CAP]
            };
            let quad = [edge(pair[0], 0.0), edge(pair[0], CAP), edge(pair[1], 0.0), edge(pair[1], CAP)];
            let quad = if side > 0.0 { quad } else { [quad[1], quad[0], quad[3], quad[2]] };
            let [from, to] = [pair[0].0.along, pair[1].0.along].map(|along| along / FRONT_REPEAT);
            mesh.quad(quad, [[0.2, from], [0.7, from], [0.2, to], [0.7, to]], CAP_LIT);
        }
    }
    mesh.material(NORMAL_MAPPED, CONCRETE);
    Some(mesh)
}

/// The places a wall is made between, and the height of its top at each.
fn places(road: &Road, tops: &[[f32; 2]]) -> Vec<(Station, f32)> {
    tops.windows(2)
        .flat_map(|pair| {
            let count = ((pair[1][0] - pair[0][0]) / STEP).ceil() as usize;
            (0..=count).map(move |i| {
                let t = i as f32 / count as f32;
                [0, 1].map(|axis| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * t)
            })
        })
        .map(|[along, top]| (road.line.at(along), top))
        .collect()
}

/// The place `by` metres behind the parapet of one side.
fn out(road: &Road, station: &Station, side: f32, by: f32) -> [f32; 3] {
    station.beside(side * (road.half_width(station.along) + PARAPET[0] + by), 0.0)
}

#[cfg(test)]
mod tests {
    use super::super::exit;
    use super::*;

    #[test]
    fn the_walls_face_the_road_and_the_caps_face_up() {
        let road = exit();
        let (solid, _) = walls(road).unwrap().finish();
        let origin = road.line.at(road.cutting[0][0][0]).position;
        for quad in solid.vertices.as_chunks::<4>().0 {
            let normal = quad[0].normal;
            if normal[2] > 0.5 {
                continue;
            }
            let place = [0, 1].map(|i| quad[0].position[i] + origin[i]);
            let middle = (0..road.line.length as i32)
                .map(|along| road.line.at(along as f32).position)
                .min_by(|a, b| {
                    let away = |p: &[f32; 3]| (p[0] - place[0]).hypot(p[1] - place[1]);
                    away(a).total_cmp(&away(b))
                })
                .unwrap();
            let toward = (middle[0] - place[0]) * normal[0] + (middle[1] - place[1]) * normal[1];
            assert!(toward >= 0.0, "{place:?} {normal:?}");
        }
    }
}
