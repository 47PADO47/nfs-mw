//! Building the models made here: quads with a texture and its normal map.

use std::collections::HashMap;

use blackbox_scenery::build::Placement;
use blackbox_solid::{ShadingGroup, Solid, Vertex, VertexBuffer};

/// Bytes of a vertex with a tangent.
const STRIDE: usize = 60;
/// The flags of placements that cast no shadow map of their own and show in every view.
pub(super) const FLAGS: u32 = 0x60;

pub(super) struct Mesh {
    name: String,
    origin: [f32; 3],
    vertices: Vec<Vertex>,
    tangents: Vec<[f32; 4]>,
    indices: Vec<u16>,
    groups: Vec<ShadingGroup>,
    textures: Vec<u32>,
}

impl Mesh {
    pub(super) fn new(name: String, origin: [f32; 3]) -> Self {
        let (vertices, tangents) = (Vec::new(), Vec::new());
        Self { name, origin, vertices, tangents, indices: Vec::new(), groups: Vec::new(), textures: Vec::new() }
    }

    /// Adds a quad of the corners `a b` (one end) and `c d` (the other), which shows the side they go round anticlockwise
    /// as `a b d c`.
    pub(super) fn quad(&mut self, corners: [[f32; 3]; 4], uv: [[f32; 2]; 4], color: [u8; 4]) {
        self.shaded_quad(corners, uv, [color; 4]);
    }

    /// The same with a colour for each corner.
    pub(super) fn shaded_quad(&mut self, corners: [[f32; 3]; 4], uv: [[f32; 2]; 4], colors: [[u8; 4]; 4]) {
        let [a, b, c, _] = corners.map(glam::Vec3::from_array);
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let along_u = (b - a).normalize_or_zero() * (uv[1][0] - uv[0][0]).signum();
        let along_v = (c - a) * (uv[2][1] - uv[0][1]).signum();
        let hand = normal.cross(along_u).dot(along_v).signum();
        let first = self.vertices.len() as u16;
        for ((p, uv), color_bgra) in corners.into_iter().zip(uv).zip(colors) {
            let position = [0, 1, 2].map(|i| p[i] - self.origin[i]);
            self.vertices.push(Vertex { position, normal: normal.to_array(), color_bgra, uv });
            self.tangents.push([along_u.x, along_u.y, along_u.z, hand]);
        }
        self.indices.extend([0, 1, 2, 1, 3, 2].map(|i| first + i));
    }

    /// Shades everything added so far as one rounded surface: corners in the same place share the normal between them.
    pub(super) fn round(&mut self) {
        let place = |v: &Vertex| v.position.map(|p| (p * 100.0).round() as i32);
        let mut normals: HashMap<[i32; 3], glam::Vec3> = HashMap::new();
        for vertex in &self.vertices {
            *normals.entry(place(vertex)).or_default() += glam::Vec3::from_array(vertex.normal);
        }
        for vertex in &mut self.vertices {
            vertex.normal = normals[&place(vertex)].normalize_or_zero().to_array();
        }
    }

    /// Whether anything was added since the last material.
    pub(super) fn has_loose(&self) -> bool {
        self.groups.last().map_or(0, |g| g.first_index + g.num_indices) < self.indices.len() as u32
    }

    /// Ends the material of everything added since the last one: its diffuse and normal map.
    pub(super) fn material(&mut self, effect_id: u32, [diffuse, normal]: [&str; 2]) {
        self.glossy(effect_id, [diffuse, normal, diffuse]);
    }

    /// The same with a gloss map of its own.
    pub(super) fn glossy(&mut self, effect_id: u32, textures: [&str; 3]) {
        let first_index = self.groups.last().map_or(0, |g| g.first_index + g.num_indices);
        let num_indices = self.indices.len() as u32 - first_index;
        let slots = textures.map(|name| self.texture(name));
        let (bounds_min, bounds_max) = bounds(&self.vertices);
        self.groups.push(ShadingGroup {
            bounds_min,
            bounds_max,
            texture_slots: [slots[0], slots[1], slots[0], slots[2], slots[0]],
            light_material: 0xFF,
            effect_id,
            flags: 0,
            num_vertices: num_indices / 6 * 4,
            num_triangles: num_indices / 3,
            first_index,
            num_indices,
            base_vertex: 0,
            vertex_buffer: 0,
            bone_table: None,
        });
    }

    fn texture(&mut self, name: &str) -> u8 {
        let hash = blackbox_hash::bstring_hash(name);
        let at = self.textures.iter().position(|t| *t == hash).unwrap_or_else(|| {
            self.textures.push(hash);
            self.textures.len() - 1
        });
        at as u8
    }

    pub(super) fn finish(self) -> (Solid, Placement) {
        let name_hash = blackbox_hash::bstring_hash(&self.name);
        let (bounds_min, bounds_max) = bounds(&self.vertices);
        let radius = self.vertices.iter().map(|v| glam::Vec3::from_array(v.position).length()).fold(0.0, f32::max);
        let placement = Placement {
            name: self.name.clone(),
            solids: [name_hash, name_hash, name_hash, 0],
            local_min: bounds_min,
            local_max: bounds_max,
            radius,
            position: self.origin,
            rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            exclude_flags: FLAGS,
        };
        let solid = Solid {
            name: self.name,
            name_hash,
            version: 0,
            flags: 0,
            bounds_min,
            bounds_max,
            transform: glam::Mat4::IDENTITY.to_cols_array(),
            num_polys: (self.indices.len() / 3) as u16,
            density: 0.0,
            texture_hashes: self.textures,
            light_material_hashes: Vec::new(),
            markers: Vec::new(),
            vertex_buffers: vec![VertexBuffer {
                stride: STRIDE,
                first_vertex: 0,
                vertex_count: self.vertices.len() as u32,
            }],
            vertices: self.vertices,
            skin: None,
            secondary_uvs: None,
            tangents: Some(self.tangents),
            indices: self.indices,
            groups: self.groups,
        };
        (solid, placement)
    }
}

fn bounds(vertices: &[Vertex]) -> ([f32; 3], [f32; 3]) {
    let fold = |start: f32, pick: fn(f32, f32) -> f32| {
        [0, 1, 2].map(|i| vertices.iter().map(|v| v.position[i]).fold(start, pick))
    };
    (fold(f32::INFINITY, f32::min), fold(f32::NEG_INFINITY, f32::max))
}
