//! What the roads made here look like: a deck between two parapets, on piers or through a tunnel. Made from Carbon's own
//! road, barrier and tunnel textures, which the city's shared sets keep loaded.

use blackbox_scenery::ScenerySection;
use blackbox_scenery::build::{Placement, section};
use blackbox_solid::Solid;

use super::line::Station;
use super::mesh::Mesh;
use super::road::Road;
use super::{cutting, feet, lamps, roads, routes, shore, tunnel};

/// Lane textures from the middle of the road outwards: diffuse and normal map. Their line is on the middle side.
const LANES: [[&str; 2]; 3] = [
    ["TRN_PAVA_YL_01_D", "TRN_PAVA_YL_01_N"],
    ["TRN_PAVA_WD_01_D", "TRN_PAVA_WD_01_N"],
    ["TRN_PAVA_WD_01_D", "TRN_PAVA_WD_01_N"],
];
pub(super) const CONCRETE: [&str; 2] = ["ARC_CONCRETE_FWYBARRIER_05_D", "ARC_CONCRETE_FWYBARRIER_05_N"];
/// The metres one repeat of a texture takes along the road.
const REPEAT: f32 = 30.0;
/// The grey of the roads of both games by day, and that of the parts that face down.
pub(super) const LIT: [u8; 4] = [86, 86, 86, 127];
const SHADED: [u8; 4] = [48, 48, 50, 127];

pub(super) const PARAPET: [f32; 2] = [0.35, 1.0];
const DEPTH: f32 = 1.8;
/// Half the width and half the length of a pier's column, how far it stands from the edge, and how far below the sea it ends.
const COLUMN: [f32; 2] = [2.2, 1.3];
const COLUMN_IN: f32 = 4.5;
const SEA_BED: f32 = -20.0;
/// The bottom of the outside of a parapet where the deck lies on land.
const FOOT: f32 = 6.0;
/// The effect of the roads of both games, which are wet in the rain.
const ROAD: u32 = 1;
/// The effect of a surface with a normal map and no reflection.
pub(super) const NORMAL_MAPPED: u32 = 3;

/// An edge of a face, across the road: its place to the right and its height.
#[derive(Clone, Copy)]
pub(super) enum Edge {
    /// So far from the middle, but never past the edge of the deck.
    Lane(f32),
    /// So far outside the edge of the deck, on the side of the number's sign (`-0.0` is the left edge itself).
    Side(f32),
}

impl Edge {
    fn right(self, half: f32) -> f32 {
        match self {
            Self::Lane(right) => right.clamp(-half, half),
            Self::Side(out) => out + half.copysign(out),
        }
    }
}

/// A strip of a road's cross-section, from left to right as seen from the side it shows.
pub(super) struct Face {
    pub from: (Edge, f32),
    pub to: (Edge, f32),
    pub u: [f32; 2],
    pub color: [u8; 4],
}

impl Face {
    /// Its part of the texture on a road of this half width: a lane the edge of the deck cuts off shows less of it.
    fn across(&self, half: f32) -> [f32; 2] {
        let (Edge::Lane(from), Edge::Lane(to)) = (self.from.0, self.to.0) else { return self.u };
        [from, to].map(|right| {
            let part = (right.clamp(-half, half) - from) / (to - from);
            self.u[0] + (self.u[1] - self.u[0]) * part
        })
    }
}

/// The models and where they stand, as section `number`.
pub fn build(number: u32) -> (Vec<Solid>, ScenerySection) {
    let spans = roads().into_iter().flat_map(|road| road.spans().map(|(index, stations)| span(road, index, &stations)));
    let shores = [shore::sea(), shore::bed(), shore::bank(), feet::build()];
    let portals = roads().into_iter().flat_map(tunnel::portals);
    let cuttings = roads().into_iter().filter_map(cutting::walls);
    let closed = routes::CLOSED.iter().enumerate().map(|(index, ends)| block(index, *ends));
    let (mut solids, mut placements): (Vec<_>, Vec<_>) =
        spans.chain(portals).chain(cuttings).chain(closed).chain(shores).map(Mesh::finish).unzip();
    let (lamps, lamps_at) = lamps::build();
    solids.extend(lamps);
    placements.extend(lamps_at);
    (solids, placed(number, &placements))
}

/// The side of the canyon's last hill, as section `number`.
pub fn hill(number: u32) -> (Vec<Solid>, ScenerySection) {
    let (solid, placement) = shore::flank().finish();
    (vec![solid], placed(number, &[placement]))
}

fn placed(number: u32, placements: &[Placement]) -> ScenerySection {
    section(number, placements).unwrap_or_else(|e| {
        log::error!("Carbon: the land between the cities is not drawn: {e:?}");
        ScenerySection { section_number: number, infos: Vec::new(), instances: Vec::new(), override_hooks: Vec::new() }
    })
}

fn span(road: &Road, index: usize, stations: &[Station]) -> Mesh {
    let middle = stations[stations.len() / 2];
    let mut mesh = Mesh::new(format!("CARBON_{}_{index:02}", road.name), middle.position);
    for (at, textures) in LANES.iter().enumerate() {
        let (near, far) = (at as f32 * road.lane, (at + 1) as f32 * road.lane);
        if stations.iter().all(|s| road.half_width(s.along) <= near) {
            continue;
        }
        let edge = |right: f32| (Edge::Lane(right), 0.0);
        let right = Face { from: edge(near), to: edge(far), u: [0.0, 1.0], color: LIT };
        let left = Face { from: edge(-far), to: edge(-near), u: [1.0, 0.0], color: LIT };
        extrude(&mut mesh, road, stations, REPEAT, &[left, right]);
        mesh.material(ROAD, *textures);
    }
    let [left, right] = [parapet(-1.0, DEPTH), parapet(1.0, DEPTH)];
    let [left_foot, right_foot] = [parapet(-1.0, FOOT), parapet(1.0, FOOT)];
    for pair in stations.windows(2) {
        let along = (pair[0].along + pair[1].along) / 2.0;
        if road.tunnel.contains(&along) {
            continue;
        }
        let raised = road.raised.contains(&along);
        let [left, right] = if raised { [&left, &right] } else { [&left_foot, &right_foot] };
        for (faces, wall) in [(left, &road.walls[0]), (right, &road.walls[1])] {
            if wall.contains(&along) {
                extrude(&mut mesh, road, pair, REPEAT, faces);
            }
        }
        if raised {
            extrude(&mut mesh, road, pair, REPEAT, &[underside()]);
        }
    }
    if road.raised.contains(&middle.along) {
        pier(&mut mesh, road, middle);
    }
    if mesh.has_loose() {
        mesh.material(NORMAL_MAPPED, CONCRETE);
    }
    tunnel::inside(&mut mesh, road, stations);
    mesh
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

fn underside() -> Face {
    let edge = |out: f32| (Edge::Side(out), -DEPTH);
    Face { from: edge(PARAPET[0]), to: edge(-PARAPET[0]), u: [0.2, 0.9], color: SHADED }
}

/// Draws `faces` along the road; a texture repeats every `repeat` metres.
pub(super) fn extrude(mesh: &mut Mesh, road: &Road, stations: &[Station], repeat: f32, faces: &[Face]) {
    for face in faces {
        for pair in stations.windows(2) {
            let corner = |s: &Station, (edge, up): (Edge, f32)| s.beside(edge.right(road.half_width(s.along)), up);
            let [from_u, to_u] = [0, 1].map(|i| face.across(road.half_width(pair[i].along)));
            let corners = [
                corner(&pair[0], face.from),
                corner(&pair[0], face.to),
                corner(&pair[1], face.from),
                corner(&pair[1], face.to),
            ];
            let v = [0, 1].map(|i| pair[i].along / repeat);
            let uv = [[from_u[0], v[0]], [from_u[1], v[0]], [to_u[0], v[1]], [to_u[1], v[1]]];
            let [near, far] = [0, 1].map(|i| road.lit(pair[i].along, face.color));
            mesh.shaded_quad(corners, uv, [near, near, far, far]);
        }
    }
}

/// Concrete across a road that is there, from one point of it to another.
fn block(index: usize, [from, to]: [[f32; 3]; 2]) -> Mesh {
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
    mesh.material(NORMAL_MAPPED, CONCRETE);
    mesh
}

/// Two columns down to the bed of the sea.
fn pier(mesh: &mut Mesh, road: &Road, station: Station) {
    let (sin, cos) = station.heading.sin_cos();
    let top = station.position[2] - DEPTH;
    let out = road.half_width(station.along) - COLUMN_IN;
    for side in [-out, out] {
        let corner = |right: f32, ahead: f32, z: f32| {
            let [x, y, _] = station.beside(side + right, 0.0);
            [x + cos * ahead, y + sin * ahead, z]
        };
        let [w, l] = COLUMN;
        let ring = [[w, -l], [w, l], [-w, l], [-w, -l]];
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let corners = [
                corner(a[0], a[1], SEA_BED),
                corner(b[0], b[1], SEA_BED),
                corner(a[0], a[1], top),
                corner(b[0], b[1], top),
            ];
            let v = (top - SEA_BED) / REPEAT;
            mesh.quad(corners, [[0.2, 0.0], [0.7, 0.0], [0.2, v], [0.7, v]], LIT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deck_faces_up_and_every_index_has_its_vertex() {
        let (solids, scenery) = build(1);
        assert!(scenery.infos.iter().all(|i| solids.iter().any(|s| s.name_hash == i.solid_keys[0])));
        for solid in &solids[..roads().into_iter().map(|road| road.spans().count()).sum()] {
            assert!(solid.indices.iter().all(|i| usize::from(*i) < solid.vertices.len()));
            let lanes = solid.groups.iter().filter(|g| {
                let hash = solid.texture_hashes[usize::from(g.texture_slots[0])];
                LANES.iter().any(|lane| blackbox_hash::bstring_hash(lane[0]) == hash)
            });
            for group in lanes {
                let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
                for t in solid.indices[range].as_chunks::<3>().0 {
                    let [a, b, c] =
                        [t[0], t[1], t[2]].map(|i| glam::Vec3::from_array(solid.vertices[usize::from(i)].position));
                    assert!((b - a).cross(c - a).z >= 0.0, "{}", solid.name);
                }
            }
        }
    }
}
