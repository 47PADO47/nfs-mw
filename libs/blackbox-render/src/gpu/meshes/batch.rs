//! A mesh keeps its own draw coordinates even when several share a GPU allocation.
use super::{MeshDesc, MeshHandle, Renderer, pad_indices};
use std::ops::Range;
use wgpu::util::DeviceExt;

// Subranges are part of the identity used by the static shadow cache.
#[derive(Hash)]
pub(in crate::gpu) struct Geometry {
    vertex_buffer: wgpu::Buffer,
    vertices: Range<u64>,
    index_buffer: wgpu::Buffer,
    indices: Range<u64>,
}

impl Geometry {
    pub(super) fn single(device: &wgpu::Device, desc: &MeshDesc<'_>) -> Self {
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(desc.label),
            contents: bytemuck::cast_slice(desc.vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(desc.label),
            contents: bytemuck::cast_slice(&pad_indices(desc.indices)),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self { vertices: 0..vertex_buffer.size(), indices: 0..index_buffer.size(), vertex_buffer, index_buffer }
    }

    pub(in crate::gpu) fn vertices(&self) -> wgpu::BufferSlice<'_> {
        self.vertex_buffer.slice(self.vertices.clone())
    }
    pub(in crate::gpu) fn indices(&self) -> wgpu::BufferSlice<'_> {
        self.index_buffer.slice(self.indices.clone())
    }
    pub(super) fn vertex_bytes(&self) -> u64 {
        self.vertices.end - self.vertices.start
    }
    pub(super) fn write_vertices(&self, queue: &wgpu::Queue, bytes: &[u8]) {
        queue.write_buffer(&self.vertex_buffer, self.vertices.start, bytes);
    }
}

fn bytes(mesh: &MeshDesc<'_>) -> usize {
    size_of_val(mesh.vertices) + size_of_val(mesh.indices).next_multiple_of(4)
}

fn write(copy: &mut impl FnMut(Range<usize>, &[u8]), offset: &mut usize, data: &[u8]) -> Range<u64> {
    let start = *offset;
    let end = start + data.len();
    *offset = end.next_multiple_of(4);
    copy(start..end, data);
    if end < *offset {
        copy(end..*offset, &[0; 3][..*offset - end]);
    }
    start as u64..*offset as u64
}

impl Renderer {
    pub(in crate::gpu) fn upload_meshes(&mut self, mut meshes: &[MeshDesc<'_>]) -> Vec<MeshHandle> {
        let mut handles = Vec::with_capacity(meshes.len());
        // Bound both the allocation and the memory retained by a single surviving handle.
        let limit = self.device.limits().max_buffer_size.min(4 << 20) as usize;
        while let Some(first) = meshes.first() {
            let mut size = 0;
            let mut count = 0;
            for mesh in meshes {
                if mesh.vertices.is_empty() || mesh.indices.is_empty() || bytes(mesh) > limit - size {
                    break;
                }
                size += bytes(mesh);
                count += 1;
            }
            if count < 2 {
                handles.push(self.create_mesh(first));
                meshes = &meshes[1..];
                continue;
            }
            let (batch, rest) = meshes.split_at(count);
            meshes = rest;
            let trace = blackbox_trace::scope("Renderer CPU: mesh buffers");
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mesh group"),
                size: size as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: true,
            });
            let mut mapped = buffer.slice(..).get_mapped_range_mut().expect("new mesh buffer mapped at creation");
            let mut copy = |range: Range<usize>, data: &[u8]| mapped.slice(range).copy_from_slice(data);
            let mut offset = 0;
            let mut ranges = Vec::with_capacity(count);
            for mesh in batch {
                let vertices = write(&mut copy, &mut offset, bytemuck::cast_slice(mesh.vertices));
                let indices = write(&mut copy, &mut offset, bytemuck::cast_slice(mesh.indices));
                ranges.push((vertices, indices));
            }
            drop(mapped);
            buffer.unmap();
            drop(trace);
            for (desc, (vertices, indices)) in batch.iter().zip(ranges) {
                let geometry =
                    Geometry { vertex_buffer: buffer.clone(), index_buffer: buffer.clone(), vertices, indices };
                handles.push(self.register_mesh(desc, geometry));
            }
        }
        handles
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grouped_meshes_pad_odd_index_counts_without_overwriting_the_next_vertex() {
        let mut data = [255; 20];
        let mut offset = 0;
        let mut copy = |range: Range<usize>, bytes: &[u8]| data[range].copy_from_slice(bytes);
        assert_eq!(write(&mut copy, &mut offset, &[1; 4]), 0..4);
        assert_eq!(write(&mut copy, &mut offset, &[2; 6]), 4..12);
        assert_eq!(write(&mut copy, &mut offset, &[3; 4]), 12..16);
        assert_eq!(write(&mut copy, &mut offset, &[4; 4]), 16..20);
        assert_eq!(data, [1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 0, 0, 3, 3, 3, 3, 4, 4, 4, 4]);
    }
}
