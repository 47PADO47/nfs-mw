//! Cutting the large triangles of the ground finely where the roads made here run, so that pressing the ground under the deck
//! moves only what lies there.

use blackbox_solid::{Solid, Vertex};

use super::way;

/// The longest side a triangle in the way may keep, metres.
const SIDE: f32 = 2.5;
/// How far apart a triangle is looked at to see whether any of it is in the way.
const LOOK: f32 = 2.5;

/// Splits the triangles of `solid` that reach over the deck until they are small.
pub fn subdivide(solid: &mut Solid, to_world: impl Fn([f32; 3]) -> [f32; 3]) {
    let old = std::mem::take(&mut solid.indices);
    for at in 0..solid.groups.len() {
        let group = &solid.groups[at];
        let (base, first) = (group.base_vertex, group.first_index as usize);
        let indices = old.get(first..first + group.num_indices as usize).unwrap_or(&[]);
        let start = solid.indices.len();
        let mut waiting: Vec<[u32; 3]> =
            indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| u32::from(i) + base)).collect();
        while let Some(triangle) = waiting.pop() {
            match split(solid, triangle, base, &to_world) {
                Some(parts) => waiting.extend(parts),
                None => solid.indices.extend(triangle.map(|i| (i - base) as u16)),
            }
        }
        let group = &mut solid.groups[at];
        group.first_index = start as u32;
        group.num_indices = (solid.indices.len() - start) as u32;
        group.num_triangles = group.num_indices / 3;
    }
    if let Some(last) = solid.vertex_buffers.last_mut() {
        last.vertex_count = solid.vertices.len() as u32 - last.first_vertex;
    }
}

/// The two halves of a triangle cut across its longest side, or `None` when it is small, out of the way, or the group's
/// indices cannot number another corner.
fn split(
    solid: &mut Solid,
    [a, b, c]: [u32; 3],
    base: u32,
    to_world: &impl Fn([f32; 3]) -> [f32; 3],
) -> Option<[[u32; 3]; 2]> {
    let place = |i: u32| solid.vertices.get(i as usize).map(|v| glam::Vec3::from_array(to_world(v.position)));
    let places = [place(a)?, place(b)?, place(c)?];
    let sides = [places[0].distance(places[1]), places[1].distance(places[2]), places[2].distance(places[0])];
    let longest = (0..3).max_by(|&i, &j| sides[i].total_cmp(&sides[j]))?;
    let next = u32::try_from(solid.vertices.len()).ok()?;
    if sides[longest] < SIDE || next - base > u32::from(u16::MAX) || !in_the_way(places, sides[longest]) {
        return None;
    }
    let [a, b, c] = [[a, b, c], [b, c, a], [c, a, b]][longest];
    let (from, to) = (a as usize, b as usize);
    let middle = between(&solid.vertices[from], &solid.vertices[to]);
    solid.vertices.push(middle);
    if let Some(tangents) = solid.tangents.as_mut() {
        tangents.push(tangents[from]);
    }
    if let Some(uvs) = solid.secondary_uvs.as_mut() {
        uvs.push([0, 1].map(|i| (uvs[from][i] + uvs[to][i]) / 2.0));
    }
    Some([[a, next, c], [next, b, c]])
}

fn between(a: &Vertex, b: &Vertex) -> Vertex {
    let half = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
    let color = [0, 1, 2, 3].map(|i| ((u16::from(a.color_bgra[i]) + u16::from(b.color_bgra[i])) / 2) as u8);
    let normal = glam::Vec3::from_array(half(a.normal, b.normal)).normalize_or_zero().to_array();
    let uv = [0, 1].map(|i| (a.uv[i] + b.uv[i]) / 2.0);
    Vertex { position: half(a.position, b.position), normal, color_bgra: color, uv }
}

/// Whether any of the triangle lies under or over the deck.
fn in_the_way([a, b, c]: [glam::Vec3; 3], longest: f32) -> bool {
    let parts = (longest / LOOK).ceil().clamp(2.0, 128.0) as usize;
    (0..=parts).flat_map(|i| (0..=parts - i).map(move |j| (i, j))).any(|(i, j)| {
        let p = a + (b - a) * (i as f32 / parts as f32) + (c - a) * (j as f32 / parts as f32);
        way::at([p.x, p.y]).is_some()
    })
}

#[cfg(test)]
mod tests {
    use blackbox_solid::{ShadingGroup, VertexBuffer};

    use super::*;
    use crate::world::carbon::bridge::bridge;

    #[test]
    fn a_wide_triangle_is_cut_only_where_the_bridge_is() {
        let [x, y, z] = bridge().line.at(bridge().line.length - 60.0).position;
        let corner = |dx: f32, dy: f32| Vertex {
            position: [x + dx, y + dy, z],
            normal: [0.0, 0.0, 1.0],
            color_bgra: [128; 4],
            uv: [dx, dy],
        };
        let group = ShadingGroup {
            bounds_min: [0.0; 3],
            bounds_max: [0.0; 3],
            texture_slots: [0; 5],
            light_material: 0xFF,
            effect_id: 0,
            flags: 0,
            num_vertices: 3,
            num_triangles: 1,
            first_index: 0,
            num_indices: 3,
            base_vertex: 0,
            vertex_buffer: 0,
            bone_table: None,
        };
        let mut solid = Solid {
            name: String::new(),
            name_hash: 0,
            version: 0,
            flags: 0,
            bounds_min: [0.0; 3],
            bounds_max: [0.0; 3],
            transform: [0.0; 16],
            num_polys: 1,
            density: 0.0,
            texture_hashes: Vec::new(),
            light_material_hashes: Vec::new(),
            markers: Vec::new(),
            vertex_buffers: vec![VertexBuffer { stride: 36, first_vertex: 0, vertex_count: 3 }],
            vertices: vec![corner(-30.0, -30.0), corner(30.0, -30.0), corner(0.0, 60.0)],
            skin: None,
            secondary_uvs: None,
            tangents: None,
            indices: vec![0, 1, 2],
            groups: vec![group],
        };
        subdivide(&mut solid, |p| p);
        let area: f32 = solid
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] =
                    [t[0], t[1], t[2]].map(|i| glam::Vec3::from_array(solid.vertices[usize::from(i)].position));
                (b - a).cross(c - a).z / 2.0
            })
            .sum();
        assert!((area - 2700.0).abs() < 1.0, "{area}");
        assert!(solid.indices.len() > 300 && solid.indices.len() / 3 < 5000, "{}", solid.indices.len());
        assert_eq!(solid.groups[0].num_indices as usize, solid.indices.len());
    }
}
