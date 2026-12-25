//! The lamps along the roads made here: posts on the parapets in the open, and pairs of them under the ceiling of the tunnel.
//! Each is one model placed many times. The marker of a lamp's head lights it at night as Carbon's own
//! (`docs/specs/carbon-props.md`).

use blackbox_scenery::build::{Placement, yaw_rows};
use blackbox_solid::{PositionMarker, Solid};

use super::line::Station;
use super::mesh::Mesh;
use super::model::{CONCRETE, LIT, NORMAL_MAPPED};
use super::road::Road;
use super::roads;
use super::tunnel::CEILING;
use super::walls::PARAPET;

/// Named as Carbon's lamps are, which is how the lights of a night know them.
const POST: &str = "XOS_CARBONROADLAMP";
const TUNNEL: &str = "XOS_CARBONTUNNELLAMP";
const GLASS: &str = "OBJ_LIGHT_TUNNEL_01_D";
const GLOW: [u8; 4] = [255, 255, 255, 255];
/// The marker type of the head of a lamp in Carbon.
const HEAD: i32 = 6;

/// How far apart the posts are; on a narrow road they change sides.
const POSTS: f32 = 45.0;
const NARROW: f32 = 6.0;
/// The height of a post, the length of its arm, half its thickness at the foot and at the top, and the half size of its head.
const HEIGHT: f32 = 8.5;
const ARM: f32 = 2.4;
const THICK: [f32; 2] = [0.11, 0.06];
const HEAD_SIZE: [f32; 3] = [0.2, 0.5, 0.07];

/// The same for the lamps of the tunnel: half their size, and how far from the middle of the road they hang.
const LAMPS: f32 = 15.0;
const LAMP_SIZE: [f32; 2] = [2.4, 0.45];
const LAMP_AT: f32 = 2.6;

/// Where a lamp stands, and whether it is turned round.
type Place = (Station, bool);

/// The two models, each with all its placements.
pub(super) fn build() -> (Vec<Solid>, Vec<Placement>) {
    let kinds: [(Mesh, [f32; 3], Vec<Place>); 2] = [
        (post(), [0.0, ARM, HEIGHT], roads().into_iter().flat_map(posts).collect()),
        (tunnel_lamp(), [0.0, 0.0, CEILING - 0.1], roads().into_iter().flat_map(tunnel_lamps).collect()),
    ];
    let mut models = (Vec::new(), Vec::new());
    for (mesh, head, places) in kinds {
        let (mut solid, model) = mesh.finish();
        solid.markers.push(marker(head));
        models.0.push(solid);
        models.1.extend(places.into_iter().map(|(at, turned)| Placement {
            position: at.position,
            rows: yaw_rows(at.heading.to_degrees() + if turned { 180.0 } else { 0.0 }, 1.0),
            ..model.clone()
        }));
    }
    models
}

fn marker([x, y, z]: [f32; 3]) -> PositionMarker {
    let mut matrix = glam::Mat4::IDENTITY.to_cols_array();
    matrix[12..15].copy_from_slice(&[x, y, z]);
    PositionMarker { name_hash: 0, int_param: HEAD, float_params: [0.0; 2], matrix }
}

/// The feet of the posts along `road`; those on its left are turned round.
fn posts(road: &Road) -> Vec<Place> {
    let count = (road.line.length / POSTS) as usize;
    let mut found = Vec::new();
    for i in 0..count {
        let along = (i as f32 + 0.5) * POSTS;
        let half = road.half_width(along);
        for (side, turned) in [(0, true), (1, false)] {
            let skipped = half < NARROW && i % 2 != side;
            if skipped
                || road.parapet(side, along) < 1.0
                || !road.walls[side].range.contains(&along)
                || road.tunnel.contains(&along)
            {
                continue;
            }
            let right = (half + PARAPET[0] / 2.0) * if turned { -1.0 } else { 1.0 };
            let station = road.line.at(along);
            found.push((Station { position: station.beside(right, PARAPET[1]), ..station }, turned));
        }
    }
    found
}

fn tunnel_lamps(road: &Road) -> Vec<Place> {
    let inside = road.tunnel.start + LAMP_SIZE[0]..road.tunnel.end - LAMP_SIZE[0];
    let count = (road.line.length / LAMPS) as usize;
    (0..count).map(|i| i as f32 * LAMPS).filter(|a| inside.contains(a)).map(|a| (road.line.at(a), false)).collect()
}

/// A post on the right of a road along +x: its arm reaches over the road, to +y.
fn post() -> Mesh {
    let mut mesh = Mesh::new(POST.into(), [0.0; 3]);
    let [foot, top] = THICK;
    let ring = |half: f32, z: f32| [[-half, -half, z], [half, -half, z], [half, half, z], [-half, half, z]];
    tube(&mut mesh, ring(foot, 0.0), ring(top, HEIGHT));
    let arm = |y: f32, z: f32| [[top, y, z - top], [-top, y, z - top], [-top, y, z + top], [top, y, z + top]];
    tube(&mut mesh, arm(0.0, HEIGHT - 0.1), arm(ARM, HEIGHT + 0.12));
    let [x, y, z] = HEAD_SIZE;
    let (low, high) = (HEIGHT + 0.12 - z, HEIGHT + 0.12 + z);
    let head = |z: f32| [[-x, ARM - y, z], [x, ARM - y, z], [x, ARM + y, z], [-x, ARM + y, z]];
    tube(&mut mesh, head(low), head(high));
    let [a, b, c, d] = head(high);
    mesh.quad([a, b, d, c], [[0.3, 0.0], [0.35, 0.0], [0.3, 0.05], [0.35, 0.05]], LIT);
    mesh.material(NORMAL_MAPPED, CONCRETE);
    let [a, b, c, d] = head(low);
    mesh.quad([b, a, c, d], [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]], GLOW);
    mesh.material(0, [GLASS; 2]);
    mesh
}

/// The four sides between two rings of corners, which go round anticlockwise seen from the second.
fn tube(mesh: &mut Mesh, from: [[f32; 3]; 4], to: [[f32; 3]; 4]) {
    for i in 0..4 {
        let next = (i + 1) % 4;
        let uv = [[0.3, 0.0], [0.35, 0.0], [0.3, 0.3], [0.35, 0.3]];
        mesh.quad([from[i], from[next], to[i], to[next]], uv, LIT);
    }
}

fn tunnel_lamp() -> Mesh {
    let mut mesh = Mesh::new(TUNNEL.into(), [0.0; 3]);
    let [x, y] = LAMP_SIZE;
    for side in [-LAMP_AT, LAMP_AT] {
        let corner = |x: f32, y: f32| [x, side + y, CEILING - 0.06];
        let corners = [corner(-x, -y), corner(-x, y), corner(x, -y), corner(x, y)];
        mesh.quad(corners, [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]], GLOW);
    }
    mesh.material(0, [GLASS; 2]);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glass_shows_from_below_and_the_rest_from_outside() {
        let (solids, placements) = build();
        for solid in &solids {
            let glass = &solid.groups[solid.groups.len() - 1];
            let range = glass.first_index as usize..(glass.first_index + glass.num_indices) as usize;
            assert!(solid.indices[range].iter().all(|&i| solid.vertices[usize::from(i)].normal[2] < -0.99));
        }
        // The first side of the mast looks to -y, away from the road.
        assert!(solids[0].vertices[0].normal[1] < -0.99);
        assert!(placements.len() > 60, "{}", placements.len());
    }

    #[test]
    fn the_posts_stand_outside_the_lanes() {
        for road in roads() {
            let half = road.half_widths()[0];
            for (foot, _) in posts(road) {
                let [x, y, _] = road.line.at(foot.along).position;
                assert!((foot.position[0] - x).hypot(foot.position[1] - y) > half);
            }
        }
    }
}
