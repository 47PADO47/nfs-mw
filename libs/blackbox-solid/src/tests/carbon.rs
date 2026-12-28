use super::builder::{Group, solid_file_in, vertex_buffer};
use crate::layout::CARBON;
use crate::{read_solids, read_solids_as};

#[test]
fn the_water_has_the_normal_last() {
    let groups = [Group { effect: 26, vertices: 3, indices: vec![0, 1, 2], bone_table: None }];
    let mut water = vertex_buffer(3, 36, 0.0);
    for v in water.as_chunks_mut::<36>().0 {
        v[12..16].copy_from_slice(&[5, 6, 7, 8]);
        for (i, value) in [0.5_f32, 0.25, 0.0, 0.0, 1.0].into_iter().enumerate() {
            v[16 + i * 4..20 + i * 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    let file = solid_file_in(&CARBON, "WATER", &groups, &[water], &[]);
    let vertex = read_solids_as(&file, &CARBON).unwrap()[0].vertices[1];
    assert_eq!((vertex.color_bgra, vertex.uv, vertex.normal), ([5, 6, 7, 8], [0.5, 0.25], [0.0, 0.0, 1.0]));
}

#[test]
fn the_windows_and_the_backs_of_signs_have_the_uv_first() {
    let groups = [Group { effect: 5, vertices: 3, indices: vec![0, 1, 2], bone_table: None }];
    let mut back = vertex_buffer(3, 36, 0.0);
    for v in back.as_chunks_mut::<36>().0 {
        v[20..24].copy_from_slice(&[5, 6, 7, 8]);
        for (at, value) in [(12, 0.5_f32), (16, 0.25), (24, 0.0), (28, 1.0), (32, 0.0)] {
            v[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    let file = solid_file_in(&CARBON, "BACK", &groups, &[back], &[]);
    let vertex = read_solids_as(&file, &CARBON).unwrap()[0].vertices[1];
    assert_eq!((vertex.color_bgra, vertex.uv, vertex.normal), ([5, 6, 7, 8], [0.5, 0.25], [0.0, 1.0, 0.0]));
}

#[test]
fn a_carbon_solid_reads_in_its_own_layout_only() {
    let groups = [
        Group { effect: 0, vertices: 4, indices: vec![0, 1, 2, 0, 2, 3], bone_table: None },
        Group { effect: 3, vertices: 3, indices: vec![0, 1, 2], bone_table: None },
    ];
    let mut normal = vertex_buffer(3, 52, 10.0);
    for v in normal.as_chunks_mut::<52>().0 {
        for (i, value) in [0.0_f32, 1.0, 0.0, -1.0].into_iter().enumerate() {
            v[36 + i * 4..40 + i * 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    let file = solid_file_in(&CARBON, "ROAD", &groups, &[vertex_buffer(4, 36, 0.0), normal], &[]);
    let solid = &read_solids_as(&file, &CARBON).unwrap()[0];
    let strides: Vec<_> = solid.vertex_buffers.iter().map(|b| (b.stride, b.vertex_count)).collect();
    assert_eq!(strides, [(36, 4), (52, 3)]);
    assert_eq!((solid.groups[1].first_index, solid.groups[1].num_triangles), (6, 1));
    assert_eq!(solid.vertices[4].position[0], 10.0);
    assert_eq!(solid.tangent(4), [0.0, 1.0, 0.0, -1.0]);
    assert!(solid.secondary_uvs.is_none());
    assert!(read_solids(&file).is_err());
}
