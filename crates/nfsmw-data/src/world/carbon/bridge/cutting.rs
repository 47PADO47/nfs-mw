//! The stone walls that hold the hill back where a road runs through a cutting: the ground behind them is torn open there.

use super::line::Station;
use super::mesh::Mesh;
use super::model::{CONCRETE, NORMAL_MAPPED};
use super::road::Road;
use super::tunnel::{FRONT, FRONT_LIT, FRONT_REPEAT};
use super::walls::PARAPET;

/// How far apart the places are that a wall is made between.
const STEP: f32 = 4.0;
/// A wall ends in a coping: how far it reaches back, how thick it is and how far it stands out over the road.
const COPING: [f32; 3] = [0.55, 0.22, 0.08];
const COPING_LIT: [u8; 4] = [74, 74, 74, 127];
/// Behind it lies the grass that covers the torn ground: how far it reaches, how far it begins below the top of the coping and
/// how far it falls to where it goes into the hill.
const GRASS: [&str; 2] = ["TRNS_GRASSA_LD_GRASSA_01"; 2];
const LAWN: f32 = 4.2;
const LOWER: f32 = 0.12;
const FALL: f32 = 0.45;
const LAWN_LIT: [u8; 4] = [60, 60, 60, 127];
const LAWN_REPEAT: f32 = 8.0;
/// Where a wall begins, the far edge of the grass lies so much lower, and it is up at its own height so far on. The end is
/// closed with stone that goes down to so far below the road.
const DIP: [f32; 2] = [1.1, 14.0];
const FOOT: f32 = 2.5;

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
        begin(&mut mesh, road, (side, tops));
    }
    mesh.material(NORMAL_MAPPED, FRONT);
    let [back, thick, over] = COPING;
    let coping = [[-over, -thick], [-over, 0.0], [back, 0.0]];
    for (side, tops) in sides() {
        for edges in coping.windows(2) {
            strip(
                &mut mesh,
                road,
                (side, tops),
                |_, i| edges[i],
                |along, i| [0.2 + 0.1 * i, along / FRONT_REPEAT],
                COPING_LIT,
            );
        }
    }
    mesh.material(NORMAL_MAPPED, CONCRETE);
    for (side, tops) in sides() {
        let lawn = |along: f32, i: usize| [[back, -LOWER], [LAWN, -LOWER - FALL - dip(along, tops)]][i];
        let across = (LAWN - back) / LAWN_REPEAT;
        strip(&mut mesh, road, (side, tops), lawn, |along, i| [across * i, along / LAWN_REPEAT], LAWN_LIT);
    }
    mesh.material(0, GRASS);
    Some(mesh)
}

/// How much lower than further on the far edge of the grass lies `along`.
fn dip(along: f32, tops: &[[f32; 2]]) -> f32 {
    let from = tops.first().map_or(along, |top| top[0]);
    DIP[0] * (1.0 - (along - from) / DIP[1]).clamp(0.0, 1.0)
}

/// Closes the end a wall begins with, under its coping and the grass, for who drives towards it.
fn begin(mesh: &mut Mesh, road: &Road, (side, tops): (f32, &[[f32; 2]])) {
    let Some(&[along, top]) = tops.first() else { return };
    let station = road.line.at(along);
    let low = station.position[2] - FOOT;
    let behind = [(0.0, top), (COPING[0], top - LOWER), (LAWN, top - LOWER - FALL - DIP[0])];
    for pair in behind.windows(2) {
        let [near, far] = if side > 0.0 { [pair[0], pair[1]] } else { [pair[1], pair[0]] };
        let corner = |(by, _): (f32, f32), z: f32| {
            let [x, y, _] = out(road, &station, side, by);
            ([x, y, z], [by / FRONT_REPEAT, z / FRONT_REPEAT])
        };
        let quad = [corner(near, low), corner(far, low), corner(near, near.1), corner(far, far.1)];
        mesh.quad(quad.map(|c| c.0), quad.map(|c| c.1), FRONT_LIT);
    }
}

/// A strip along the top of the wall of one side, between two edges: `edge` gives how far each lies behind the wall and how high
/// above its top, `along` the road. It shows its face to the road and upwards. `uv` gives the texture's place `along` the road at the first edge (0) and at
/// the second (1).
fn strip(
    mesh: &mut Mesh,
    road: &Road,
    (side, tops): (f32, &[[f32; 2]]),
    edge: impl Fn(f32, usize) -> [f32; 2],
    uv: impl Fn(f32, f32) -> [f32; 2],
    color: [u8; 4],
) {
    for pair in places(road, tops).windows(2) {
        let corner = |(station, top): (Station, f32), i: usize| {
            let [behind, above] = edge(station.along, i);
            let [x, y, _] = out(road, &station, side, behind);
            ([x, y, top + above], uv(station.along, i as f32))
        };
        let quad = [corner(pair[0], 0), corner(pair[0], 1), corner(pair[1], 0), corner(pair[1], 1)];
        let quad = if side > 0.0 { quad } else { [quad[1], quad[0], quad[3], quad[2]] };
        mesh.quad(quad.map(|c| c.0), quad.map(|c| c.1), color);
    }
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
                .map(|along| road.line.at(along as f32))
                .min_by(|a, b| {
                    let away = |at: &Station| (at.position[0] - place[0]).hypot(at.position[1] - place[1]);
                    away(a).total_cmp(&away(b))
                })
                .unwrap();
            let (sin, cos) = middle.heading.sin_cos();
            if normal[0] * cos + normal[1] * sin < -0.8 {
                continue; // The end it begins with.
            }
            let middle = middle.position;
            let toward = (middle[0] - place[0]) * normal[0] + (middle[1] - place[1]) * normal[1];
            assert!(toward >= 0.0, "{place:?} {normal:?}");
        }
    }

    #[test]
    fn a_wall_begins_with_a_face_towards_who_comes() {
        let road = exit();
        for (side, tops) in [-1.0, 1.0].into_iter().zip(road.cutting) {
            let at = road.line.at(tops[0][0]);
            let mut mesh = Mesh::new(String::new(), at.position);
            begin(&mut mesh, road, (side, tops));
            let (solid, _) = mesh.finish();
            let (sin, cos) = at.heading.sin_cos();
            assert!(solid.vertices.iter().all(|v| v.normal[0] * cos + v.normal[1] * sin < -0.9), "{side}");
        }
    }
}
