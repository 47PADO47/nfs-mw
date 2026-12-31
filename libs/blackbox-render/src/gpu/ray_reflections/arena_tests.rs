//! What the hit buffers hold after the arena outgrows them.
use super::*;
use crate::gpu::{ray_reflections::mesh, test_support};
use blackbox_gfx::{BlendMode, DrawRange, MeshDesc, Shading};

/// `count` separate triangles; every vertex carries its own number in `x`.
fn triangles(count: u16) -> mesh::Mesh {
    let vertices: Vec<_> = (0..count * 3)
        .map(|i| blackbox_gfx::Vertex {
            position: [f32::from(i), 0.0, 0.0],
            normal: [0.0, 0.0, 1.0],
            color_bgra: [255; 4],
            uv: [0.0; 2],
        })
        .collect();
    let indices: Vec<_> = (0..count * 3).collect();
    let draw = DrawRange {
        first_index: 0,
        index_count: u32::from(count) * 3,
        base_vertex: 0,
        texture: None,
        blend: BlendMode::Opaque,
        shading: Shading::Lit,
        two_sided: true,
    };
    let desc = MeshDesc {
        label: "arena test",
        vertices: &vertices,
        indices: &indices,
        draws: vec![draw],
        tangents: None,
        secondary_uvs: None,
    };
    mesh::Draft::new(&desc, &[Some(1)]).expect("triangles").finish()
}

fn read<T: bytemuck::Pod>(device: &wgpu::Device, queue: &wgpu::Queue, buffer: &wgpu::Buffer) -> Vec<T> {
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("arena test readback"),
        size: buffer.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(buffer, 0, &readback, 0, buffer.size());
    queue.submit([encoder.finish()]);
    readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    bytemuck::cast_slice(&readback.slice(..).get_mapped_range().unwrap()).to_vec()
}

#[test]
#[ignore = "needs a Vulkan ray query GPU"]
fn growth_keeps_the_meshes_that_were_there() {
    let _serial = test_support::serial();
    let Some(renderer) = test_support::headless((16, 16)) else { return };
    let (device, queue) = (&renderer.device, &renderer.queue);
    assert!(device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY), "run with BLACKBOX_RT_REFLECTIONS=1");
    let mut atlas = Atlas::new(device);
    let mut detail = Detail::new(device, atlas.resampler.clone(), 1);
    let mut bindings = Bindings::new(
        device,
        &atlas,
        detail.array().expect("a new array"),
        crate::gpu::bounce::cache_placeholder(device),
    );
    let mut arena = Arena::default();
    let meshes = [triangles(3), triangles(5), triangles(400)];
    for (id, mesh) in meshes.iter().enumerate() {
        let mut encoder = device.create_command_encoder(&Default::default());
        let tables = (&mut atlas, &mut detail, &Default::default());
        assert!(arena.ensure(id, mesh, device, &mut encoder, tables, &HashMap::new()));
        queue.submit([encoder.finish()]);
        assert!(arena.flush(device, queue, &mut bindings), "mesh {id} needs a larger buffer");
    }
    assert!(!arena.flush(device, queue, &mut bindings), "nothing joined");
    let vertices: Vec<Vertex> = read(device, queue, &bindings.vertices);
    let hits: Vec<[u32; 4]> = read(device, queue, &bindings.triangles);
    for (id, mesh) in meshes.iter().enumerate() {
        let first = arena.offset(id).unwrap() as usize;
        for (hit, source) in hits[first..].iter().zip(mesh.triangles.corners()) {
            for corner in 0..3 {
                assert_eq!(vertices[hit[corner] as usize], mesh.vertices[source[corner] as usize], "mesh {id}");
            }
        }
    }
}
