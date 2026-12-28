//! What the roads made here look like: a deck between two parapets, on piers or through a tunnel. Made from Carbon's own
//! road, barrier and tunnel textures, which the city's shared sets keep loaded.

use blackbox_scenery::ScenerySection;
use blackbox_scenery::build::{Placement, section};
use blackbox_solid::Solid;

use super::line::Station;
use super::mesh::Mesh;
use super::road::Road;
use super::walls::DEPTH;
use super::{casino, crest, cutting, feet, gore, hill, lamps, rail, roads, routes, shore, tunnel, walls};

pub(super) const CONCRETE: [&str; 2] = ["ARC_CONCRETE_FWYBARRIER_05_D", "ARC_CONCRETE_FWYBARRIER_05_N"];
/// The metres one repeat of a texture takes along the road.
pub(super) const REPEAT: f32 = 30.0;
/// The grey of the roads of both games by day.
pub(super) const LIT: [u8; 4] = [86, 86, 86, 127];
/// Half the width and half the length of a pier's column, how far it stands from the edge, and how far below the sea it ends.
const COLUMN: [f32; 2] = [2.2, 1.3];
const COLUMN_IN: f32 = 4.5;
const SEA_BED: f32 = -20.0;
/// The effect of the roads of both games, which are wet in the rain.
pub(super) const ROAD: u32 = 1;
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
    let shores = [shore::sea(), shore::bed(), shore::bank(), feet::build(), gore::build()];
    let portals = roads().into_iter().flat_map(tunnel::portals);
    let cuttings = roads().into_iter().filter_map(cutting::walls);
    let closed = routes::CLOSED.iter().enumerate().map(|(index, ends)| {
        let mut block = walls::block(index, *ends);
        block.material(NORMAL_MAPPED, CONCRETE);
        block
    });
    let (mut solids, mut placements): (Vec<_>, Vec<_>) =
        spans.chain(portals).chain(cuttings).chain(closed).chain(shores).map(Mesh::finish).unzip();
    let (lamps, lamps_at) = lamps::build();
    solids.extend(lamps);
    placements.extend(lamps_at);
    placements.extend(rail::build());
    (solids, placed(number, &placements))
}

/// The side of the canyon's last hill, as section `number`.
pub fn hill(number: u32) -> (Vec<Solid>, ScenerySection) {
    alone(number, hill::build())
}

/// The crest over the exit's tunnel, as section `number`.
pub fn crest(number: u32) -> (Vec<Solid>, ScenerySection) {
    alone(number, crest::build())
}

/// The shore below the distant casinos, as section `number`.
pub fn shore(number: u32) -> (Vec<Solid>, ScenerySection) {
    alone(number, casino::shore())
}

fn alone(number: u32, mesh: Mesh) -> (Vec<Solid>, ScenerySection) {
    let (solid, placement) = mesh.finish();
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
    pave(&mut mesh, road, stations);
    for pair in stations.windows(2) {
        walls::along(&mut mesh, road, pair);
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

/// The surface between `stations`: the strips of what the road is paved with at each place.
fn pave(mesh: &mut Mesh, road: &Road, stations: &[Station]) {
    let surface = |pair: &[Station]| road.surface((pair[0].along + pair[1].along) / 2.0);
    let mut from = 0;
    while from + 1 < stations.len() {
        let here = surface(&stations[from..from + 2]);
        let same = stations[from..].windows(2).take_while(|pair| std::ptr::eq(surface(pair), here)).count();
        let part = &stations[from..=from + same];
        from += same;
        for strip in here.strips {
            let [near, far] = strip.across;
            if part.iter().all(|s| road.half_width(s.along) <= near) {
                continue;
            }
            let edge = |right: f32| (Edge::Lane(right), 0.0);
            let [inner, outer] = strip.u;
            let right = Face { from: edge(near), to: edge(far), u: [inner, outer], color: LIT };
            let left = Face { from: edge(-far), to: edge(-near), u: [outer, inner], color: LIT };
            extrude(mesh, road, part, here.repeat, &[left, right]);
            mesh.glossy(ROAD, strip.textures);
        }
    }
}

/// Draws `faces` along the road; a texture repeats every `repeat` metres.
pub(super) fn extrude(mesh: &mut Mesh, road: &Road, stations: &[Station], repeat: f32, faces: &[Face]) {
    extrude_to(mesh, road, stations, repeat, faces, |_| 1.0);
}

/// The same with what stands above the deck only as high at each place as the part of it that `height` gives.
pub(super) fn extrude_to(
    mesh: &mut Mesh,
    road: &Road,
    stations: &[Station],
    repeat: f32,
    faces: &[Face],
    height: impl Fn(f32) -> f32,
) {
    for face in faces {
        for pair in stations.windows(2) {
            let corner = |s: &Station, (edge, up): (Edge, f32)| {
                let up = if up > 0.0 { up * height(s.along) } else { up };
                s.beside(edge.right(road.half_width(s.along)), up)
            };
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
    use blackbox_scenery::SceneryInfo;

    use super::*;

    #[test]
    fn the_deck_faces_up_and_every_index_has_its_vertex() {
        let (solids, scenery) = build(1);
        let own = |i: &SceneryInfo| i.name.starts_with("CARBON_");
        assert!(scenery.infos.iter().filter(|i| own(i)).all(|i| solids.iter().any(|s| s.name_hash == i.solid_keys[0])));
        let paved = roads().into_iter().flat_map(|road| &road.surfaces).flat_map(|surface| surface.1.strips);
        let paving: Vec<u32> = paved.map(|strip| blackbox_hash::bstring_hash(strip.textures[0])).collect();
        for solid in &solids[..roads().into_iter().map(|road| road.spans().count()).sum()] {
            assert!(solid.indices.iter().all(|i| usize::from(*i) < solid.vertices.len()));
            let lanes = solid.groups.iter().filter(|g| {
                let hash = solid.texture_hashes[usize::from(g.texture_slots[0])];
                paving.contains(&hash)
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
