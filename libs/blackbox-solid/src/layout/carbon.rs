//! NFS: Carbon (PC). `SolidInfo` is the version 0x16 record, version byte included; the shading groups, the vertices with
//! a tangent and the alignment of the vertex buffers differ. Checked on every solid of the city's stream
//! (`docs/formats/models.md`).

use super::{GroupLayout, SolidLayout, TangentLayout, V16};

pub const CARBON: SolidLayout = SolidLayout {
    used_by: "NFS: Carbon (PC)",
    group: GroupLayout {
        len: 144,
        num_vertices: 0x40,
        num_triangles: 0x60,
        first_index: 0x64,
        num_indices: 0x7C,
        ..V16.group
    },
    vertices_align: 0x10,
    tangents: TangentLayout { effects: &[1, 3], stride: 52, tangent: 36, second_uv: None },
    normal_last_effects: &[26],
    uv_first_effects: &[5, 25],
    // The world has none, so none are read as skin until they are checked.
    skinned_effects: &[],
    ..V16
};
