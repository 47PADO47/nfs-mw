//! Backs for what Carbon leaves open behind. No street of Palmont and no road of the canyon shows that side, but the bridge
//! passes behind some buildings and behind one bank of the canyon road.

use blackbox_solid::{ShadingGroup, Solid, Vertex, VertexBuffer};
use glam::Vec3;

use super::part::Part;

/// How the names begin of the buildings whose front, towards -y, stands at the back too.
const OPEN: &str = "XBU_OFFICEOLDB_1";
/// How far a triangle has to face the front to belong to it (the cosine).
const FACING: f32 = 0.5;
/// How far inside the back the dark wall stands, metres, and its light.
const INSIDE: f32 = 1.5;
/// How far the ledges of the front reach past the building's sides.
const LEDGE: f32 = 3.0;
const DARK: [u8; 4] = [7, 6, 5, 255];
/// How the names of the bank's models begin, where in this world it stands (low and high corner), and which way the bridge
/// lies from it. The road the bank stands beside turns away from the bridge behind it.
const BANK: &str = "TN_CTDRIFTE_TERRAIN_12_CHOP_R28";
const BANK_AT: [[f32; 2]; 2] = [[-2075.0, 1262.0], [-1965.0, 1400.0]];
const TO_BRIDGE: Vec3 = Vec3::new(-0.6, -0.8, 0.0);
/// A triangle that faces the bridge this much (the cosine) shows itself; the others need a back.
const SHOWS: f32 = 0.3;
/// The height its foot has, level with the road there, and how far from there its back goes on: down into the sea and out.
const FOOT: f32 = 13.7;
const DOWN: Vec3 = Vec3::new(-3.0, -4.0, -16.0);

pub fn close(solid: &mut Solid, part: Part) {
    if part == Part::City && solid.name.starts_with(OPEN) {
        mirror_front(solid);
    }
    if part == Part::Canyon && solid.name.starts_with(BANK) {
        let by = part.offset();
        let is_there = |p: Vec3| (0..2).all(|i| (BANK_AT[0][i]..BANK_AT[1][i]).contains(&(p[i] + by[i])));
        line_the_back(solid, is_there, FOOT - by[2]);
    }
}

/// Adds the triangles that do not face the bridge again, seen from it. `is_there` picks them by their middle. Those that stand
/// on the height `foot` go on below it.
fn line_the_back(solid: &mut Solid, is_there: impl Fn(Vec3) -> bool, foot: f32) {
    for group in solid.groups.clone() {
        let mut away = turned(solid, &group, |corners, normal| {
            normal.dot(TO_BRIDGE) < SHOWS && is_there((corners[0] + corners[1] + corners[2]) / 3.0)
        });
        if away.is_empty() || away.len() > usize::from(u16::MAX) {
            continue;
        }
        // Lit as a slope that rises to the same top from this side.
        let seen_from_behind = away.iter().map(|&i| {
            let mut vertex = solid.vertices[i];
            vertex.normal[0..2].iter_mut().for_each(|n| *n = -*n);
            vertex
        });
        let mut seen_from_behind: Vec<Vertex> = seen_from_behind.collect();
        for at in (0..seen_from_behind.len()).step_by(3) {
            for [a, b, c] in [[0, 1, 2], [1, 2, 0], [2, 0, 1]].map(|corners| corners.map(|i| at + i)) {
                let Some(below) = below([a, b, c].map(|i| seen_from_behind[i]), foot) else { continue };
                seen_from_behind.extend(below);
                away.extend([a, b, b, a, b, a].map(|i| away[i]));
            }
        }
        append(solid, group, seen_from_behind, &away, |[x, y, z, hand]| [x, y, z, -hand]);
    }
}

/// The two triangles that go on by [`DOWN`] from the first side of a triangle, when that stands on `foot`. The texture goes on
/// as it runs down to that side.
fn below([a, b, c]: [Vertex; 3], foot: f32) -> Option<[Vertex; 6]> {
    let stands = |v: Vertex| (v.position[2] - foot).abs() < 0.1;
    if !stands(a) || !stands(b) || stands(c) {
        return None;
    }
    let [from, to, top] = [a, b, c].map(|v| Vec3::from_array(v.position));
    let along = (top - from).dot(to - from) / (to - from).length_squared();
    let parts = DOWN.length() / (top - from.lerp(to, along)).length();
    let lower = |v: Vertex| Vertex {
        position: (Vec3::from_array(v.position) + DOWN).to_array(),
        uv: [0, 1].map(|i| v.uv[i] - (c.uv[i] - a.uv[i] - (b.uv[i] - a.uv[i]) * along) * parts),
        ..v
    };
    // In the order of the corners' [a, b, b, a, b, a].
    Some([lower(a), lower(b), b, lower(a), b, a])
}

/// Adds the front again at the back, seen from there: its triangles mirrored in the middle of the building's depth. Behind
/// its open windows goes a dark wall, where the front has the building's inside.
fn mirror_front(solid: &mut Solid) {
    let depth = |start: f32, pick: fn(f32, f32) -> f32| solid.vertices.iter().map(|v| v.position[1]).fold(start, pick);
    let both = depth(f32::INFINITY, f32::min) + depth(f32::NEG_INFINITY, f32::max);
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let mut last = None;
    for group in solid.groups.clone() {
        let front = turned(solid, &group, |_, normal| normal.y < -FACING);
        if front.is_empty() || front.len() > usize::from(u16::MAX) {
            continue;
        }
        let mirrored = front.iter().map(|&i| {
            let mut vertex = solid.vertices[i];
            vertex.position[1] = both - vertex.position[1];
            vertex.normal[1] = -vertex.normal[1];
            (low, high) = (low.min(vertex.position.into()), high.max(vertex.position.into()));
            vertex
        });
        let mirrored = mirrored.collect();
        append(solid, group.clone(), mirrored, &front, in_the_middle);
        last = Some((group, front[0]));
    }
    let Some((group, like)) = last else { return };
    let corner = |x: f32, z: f32| Vertex {
        position: [x, high.y - INSIDE, z],
        normal: [0.0, 1.0, 0.0],
        color_bgra: DARK,
        uv: solid.vertices[like].uv,
    };
    let (left, right, top) = (low.x + LEDGE, high.x - LEDGE, high.z - LEDGE);
    let [a, b, c, d] = [[left, low.z], [right, low.z], [left, top], [right, top]].map(|[x, z]| corner(x, z));
    append(solid, group, vec![a, c, b, b, c, d], &[like; 6], in_the_middle);
}

/// A tangent mirrored in the middle of the building's depth.
fn in_the_middle([x, y, z, hand]: [f32; 4]) -> [f32; 4] {
    [x, -y, z, -hand]
}

/// The vertices of those of the group's triangles that `is_wanted` takes by their corners and normal, each triangle turned
/// round.
fn turned(solid: &Solid, group: &ShadingGroup, is_wanted: impl Fn([Vec3; 3], Vec3) -> bool) -> Vec<usize> {
    let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
    let place = |i: usize| solid.vertices.get(i).map_or(Vec3::NAN, |v| Vec3::from_array(v.position));
    let triangles = solid.indices.get(range).unwrap_or_default().as_chunks::<3>().0.iter();
    triangles
        .map(|triangle| triangle.map(|i| usize::from(i) + group.base_vertex as usize))
        .filter(|triangle| {
            let [a, b, c] = triangle.map(place);
            is_wanted([a, b, c], (b - a).cross(c - a).normalize_or_zero())
        })
        .flat_map(|[a, b, c]| [a, c, b])
        .collect()
}

/// Adds triangles with the material of `group`. What a vertex has beside its common part is that of the one it is `like`,
/// with the tangent `turn` makes of it.
fn append(
    solid: &mut Solid,
    mut group: ShadingGroup,
    vertices: Vec<Vertex>,
    like: &[usize],
    turn: fn([f32; 4]) -> [f32; 4],
) {
    let (first, count) = (solid.vertices.len() as u32, vertices.len() as u32);
    solid.vertices.extend(vertices);
    if let Some(tangents) = solid.tangents.as_mut() {
        let turned: Vec<_> = like.iter().map(|&i| turn(tangents[i])).collect();
        tangents.extend(turned);
    }
    if let Some(uvs) = solid.secondary_uvs.as_mut() {
        like.iter().for_each(|&i| uvs.push(uvs[i]));
    }
    if let Some(skin) = solid.skin.as_mut() {
        like.iter().for_each(|&i| skin.push(skin[i]));
    }
    let stride = solid.vertex_buffers.get(group.vertex_buffer as usize).map_or(0, |b| b.stride);
    group.vertex_buffer = solid.vertex_buffers.len() as u32;
    solid.vertex_buffers.push(VertexBuffer { stride, first_vertex: first, vertex_count: count });
    (group.first_index, group.num_indices) = (solid.indices.len() as u32, count);
    (group.num_triangles, group.num_vertices) = (count / 3, count);
    group.base_vertex = first;
    (group.bounds_min, group.bounds_max) = (solid.bounds_min, solid.bounds_max);
    solid.indices.extend(0..count as u16);
    solid.groups.push(group);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::carbon::bridge::Bridge;

    #[test]
    fn a_front_stands_at_the_back_too() {
        let mut solids = Bridge::build(1).unwrap().solids;
        let solid = solids.iter_mut().find(|s| s.name.starts_with("CARBON_BRIDGE_BANK")).unwrap();
        let (vertices, groups) = (solid.vertices.len(), solid.groups.len());
        // The bank falls north; its front is what another turn of it makes face south.
        solid.vertices.iter_mut().for_each(|v| v.position[0..2].iter_mut().for_each(|p| *p = -*p));
        mirror_front(solid);
        assert_eq!(solid.groups.len(), groups + 2);
        assert_eq!(solid.vertices.len(), solid.tangents.as_ref().unwrap().len());
        let back = &solid.vertices[vertices..];
        assert!(!back.is_empty() && back.len() as u32 == solid.groups[groups].num_indices + 6);
        for corners in back.as_chunks::<3>().0 {
            let [a, b, c] = corners.map(|v| Vec3::from_array(v.position));
            assert!((b - a).cross(c - a).normalize().y > FACING);
        }
    }

    #[test]
    fn a_bank_seen_from_behind_faces_the_bridge() {
        let mut solids = Bridge::build(1).unwrap().solids;
        let solid = solids.iter_mut().find(|s| s.name.starts_with("CARBON_BRIDGE_BANK")).unwrap();
        let (vertices, groups) = (solid.vertices.len(), solid.groups.len());
        line_the_back(solid, |_| false, f32::NAN);
        assert_eq!(solid.groups.len(), groups);
        line_the_back(solid, |_| true, f32::NAN);
        let back = &solid.vertices[vertices..];
        assert!(!back.is_empty());
        for corners in back.as_chunks::<3>().0 {
            let [a, b, c] = corners.map(|v| Vec3::from_array(v.position));
            let normal = (b - a).cross(c - a).normalize();
            assert!(normal.dot(TO_BRIDGE) > -SHOWS && corners.iter().all(|v| v.normal[2] >= 0.0));
        }
    }

    #[test]
    fn a_bank_goes_on_below_its_foot() {
        let corner = |position: [f32; 3], uv| Vertex { position, uv, normal: [0.0, 0.0, 1.0], color_bgra: DARK };
        let [a, b, c] = [
            corner([0.0, 8.0, FOOT], [0.0, 1.0]),
            corner([0.0, 0.0, FOOT], [2.0, 1.0]),
            corner([4.0, 4.0, FOOT + 9.0], [1.0, 0.5]),
        ];
        assert!(below([b, c, a], FOOT).is_none());
        let low = below([a, b, c], FOOT).unwrap();
        let normal = |t: &[Vertex]| {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(t[i].position));
            (b - a).cross(c - a).normalize()
        };
        assert!(normal(&low[..3]).dot(normal(&[a, b, c])) > 0.5 && normal(&low[3..]).dot(normal(&[a, b, c])) > 0.5);
        assert!(low[0].position[2] < 0.0 && low[0].uv[1] > 1.5 && low[0].uv[0].abs() < 1e-5);
    }
}
