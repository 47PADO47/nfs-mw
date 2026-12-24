//! Backs for the buildings that Carbon leaves open behind. No street of Palmont shows that side of them, but the bridge
//! comes in behind some.

use blackbox_solid::{ShadingGroup, Solid, Vertex, VertexBuffer};
use glam::Vec3;

/// How the names begin of the buildings whose front, towards -y, stands at the back too.
const OPEN: &str = "XBU_OFFICEOLDB_1";
/// How far a triangle has to face the front to belong to it (the cosine).
const FACING: f32 = 0.5;
/// How far inside the back the dark wall stands, metres, and its light.
const INSIDE: f32 = 1.5;
/// How far the ledges of the front reach past the building's sides.
const LEDGE: f32 = 3.0;
const DARK: [u8; 4] = [7, 6, 5, 255];

pub fn close(solid: &mut Solid) {
    if solid.name.starts_with(OPEN) {
        mirror_front(solid);
    }
}

/// Adds the front again at the back, seen from there: its triangles mirrored in the middle of the building's depth. Behind
/// its open windows goes a dark wall, where the front has the building's inside.
fn mirror_front(solid: &mut Solid) {
    let depth = |start: f32, pick: fn(f32, f32) -> f32| solid.vertices.iter().map(|v| v.position[1]).fold(start, pick);
    let both = depth(f32::INFINITY, f32::min) + depth(f32::NEG_INFINITY, f32::max);
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let mut last = None;
    for group in solid.groups.clone() {
        let front = front(solid, &group);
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
        append(solid, group.clone(), mirrored, &front);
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
    append(solid, group, vec![a, c, b, b, c, d], &[like; 6]);
}

/// The vertices of the group's triangles that face the front, each triangle turned round.
fn front(solid: &Solid, group: &ShadingGroup) -> Vec<usize> {
    let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
    let place = |i: usize| solid.vertices.get(i).map_or(Vec3::NAN, |v| Vec3::from_array(v.position));
    let triangles = solid.indices.get(range).unwrap_or_default().as_chunks::<3>().0.iter();
    triangles
        .map(|triangle| triangle.map(|i| usize::from(i) + group.base_vertex as usize))
        .filter(|&[a, b, c]| (place(b) - place(a)).cross(place(c) - place(a)).normalize_or_zero().y < -FACING)
        .flat_map(|[a, b, c]| [a, c, b])
        .collect()
}

/// Adds triangles with the material of `group`. What a vertex has beside its common part is that of the one it is `like`,
/// mirrored.
fn append(solid: &mut Solid, mut group: ShadingGroup, vertices: Vec<Vertex>, like: &[usize]) {
    let (first, count) = (solid.vertices.len() as u32, vertices.len() as u32);
    solid.vertices.extend(vertices);
    if let Some(tangents) = solid.tangents.as_mut() {
        let mirrored = like.iter().map(|&i| tangents[i]).map(|[x, y, z, hand]| [x, -y, z, -hand]);
        let mirrored: Vec<_> = mirrored.collect();
        tangents.extend(mirrored);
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
}
