//! A grouped upload must draw exactly like independent allocations.
use super::*;

#[test]
#[ignore = "needs a GPU"]
fn grouped_meshes_keep_separate_draws_updates_and_lifetimes() {
    let _gpu = test_support::serial();
    let mut r = renderer();
    let quad = |color_bgra| {
        [[-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, -1.0, 1.0]].map(|position| Vertex {
            position,
            normal: [0.0, 0.0, 1.0],
            color_bgra,
            uv: [0.5; 2],
        })
    };
    let red = quad([0, 0, 255, 255]);
    let green = quad([0, 255, 0, 255]);
    fn desc<'a>(vertices: &'a [Vertex], indices: &'a [u16]) -> MeshDesc<'a> {
        MeshDesc {
            label: "grouped geometry",
            vertices,
            indices,
            secondary_uvs: None,
            tangents: None,
            draws: vec![DrawRange {
                first_index: 0,
                index_count: indices.len() as u32,
                base_vertex: 0,
                texture: None,
                blend: BlendMode::Opaque,
                shading: Shading::Prelit,
                two_sided: true,
            }],
        }
    }
    let meshes = [desc(&red, &[0, 1, 2]), desc(&green, &[0, 1, 2, 0, 2, 3])];
    let packed = r.create_meshes(&meshes);
    let capture = |r: &mut Renderer, mesh| {
        r.render(&frame(), &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
        r.read_output().unwrap().unwrap().rgba
    };
    let reference = r.create_mesh(&meshes[1]);
    let original = capture(&mut r, reference);
    assert_eq!(capture(&mut r, packed[1]), original);
    let first = capture(&mut r, packed[0]);
    assert_ne!(first, original);
    let blue = quad([255, 0, 0, 255]);
    assert!(r.update_mesh_vertices(packed[1], &blue));
    assert_eq!(capture(&mut r, packed[0]), first);
    r.destroy_mesh(packed[0]);
    let expected = r.create_mesh(&desc(&blue, meshes[1].indices));
    let updated = capture(&mut r, packed[1]);
    assert_ne!(updated, original);
    assert_eq!(updated, capture(&mut r, expected));
}
