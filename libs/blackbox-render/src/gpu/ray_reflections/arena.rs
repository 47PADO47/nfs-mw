//! Stable hit-data addresses, partial updates and rare capacity growth.
//!
//! The buffers hold the only copy of the whole arena. A mesh's data waits in [`Upload`] from the moment it joins until
//! the frame's [`Arena::flush`], and growth copies the old buffer over on the GPU.
use super::{FastMap, atlas::Atlas, bindings::Bindings, detail::Detail, mesh::Mesh, ranges::Ranges, vertex::Vertex};
use std::{collections::HashMap, ops::Range};
struct Record {
    vertices: Range<usize>,
    triangles: Range<usize>,
}
/// The hit data of a mesh that joined, with the arena's texture layers, and where it goes.
struct Upload {
    first_vertex: usize,
    vertices: Vec<Vertex>,
    first_triangle: usize,
    triangles: Vec<[u32; 4]>,
}
#[derive(Default)]
pub(super) struct Arena {
    records: FastMap<usize, Record>,
    vertex_ranges: Ranges,
    triangle_ranges: Ranges,
    uploads: Vec<Upload>,
}
impl Arena {
    pub fn len(&self) -> usize {
        self.records.len()
    }
    pub fn ids(&self) -> impl Iterator<Item = &usize> {
        self.records.keys()
    }
    pub fn contains(&self, id: usize) -> bool {
        self.records.contains_key(&id)
    }
    pub fn offset(&self, id: usize) -> Option<u32> {
        self.records.get(&id).map(|r| r.triangles.start as u32)
    }
    pub fn remove(&mut self, id: usize) {
        if let Some(record) = self.records.remove(&id) {
            self.vertex_ranges.release(record.vertices);
            self.triangle_ranges.release(record.triangles);
        }
    }
    pub fn retain(&mut self, ids: &[usize]) {
        let remove: Vec<_> = self.records.keys().copied().filter(|id| ids.binary_search(id).is_err()).collect();
        for id in remove {
            self.remove(id);
        }
    }
    pub fn ensure(
        &mut self,
        id: usize,
        mesh: &Mesh,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        (atlas, detail, detail_textures): (&mut Atlas, &mut Detail, &std::collections::HashSet<usize>),
        views: &HashMap<usize, wgpu::TextureView>,
    ) -> bool {
        if self.records.contains_key(&id) {
            return true;
        }
        let limit = device.limits().max_storage_buffer_binding_size as usize;
        if !self.vertex_ranges.fits(mesh.vertices.len(), limit / size_of::<Vertex>())
            || !self.triangle_ranges.fits(mesh.triangles.len(), limit / 16)
        {
            return false;
        }
        let vertices = self.vertex_ranges.allocate(mesh.vertices.len());
        let triangles = self.triangle_ranges.allocate(mesh.triangles.len());
        let white = views.get(&0).and_then(|v| atlas.layer(device, encoder, 0, v)).unwrap_or(0);
        // Runs of vertices and triangles share a texture: the last one's layer is kept, not looked up again.
        let mut last = None;
        let mut layer_of = |handle: usize| match last {
            Some((kept, layer)) if kept == handle => layer,
            _ => {
                let layer = views.get(&handle).and_then(|view| {
                    if detail_textures.contains(&handle) && detail.can_fit(handle) {
                        return detail.slot(device, encoder, handle, view).map(|slot| slot | 32768);
                    }
                    atlas.layer(device, encoder, handle, view)
                });
                last = Some((handle, layer));
                layer
            }
        };
        let mut placed = mesh.vertices.to_vec();
        for vertex in &mut placed {
            if let Some(handle) = vertex.normal_map() {
                vertex.set_normal_map(layer_of(handle).map(|layer| layer as usize));
            }
        }
        let base = vertices.start as u32;
        let hits = mesh.triangles.corners().zip(mesh.triangles.flags()).map(|([a, b, c], flags)| {
            let layer = layer_of((flags & 65535) as usize).unwrap_or(white);
            [a + base, b + base, c + base, (flags & !65535) | layer]
        });
        self.uploads.push(Upload {
            first_vertex: vertices.start,
            vertices: placed,
            first_triangle: triangles.start,
            triangles: hits.collect(),
        });
        self.records.insert(id, Record { vertices, triangles });
        true
    }
    /// Write the meshes that joined since the last flush. True when a buffer was replaced by a larger one.
    pub fn flush(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bindings: &mut Bindings) -> bool {
        let limit = device.limits().max_storage_buffer_binding_size;
        let mut copies = None;
        let mut grow = |buffer: &mut wgpu::Buffer, bytes: usize, label| {
            if bytes as u64 <= buffer.size() {
                return false;
            }
            let larger = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes as u64).next_power_of_two().min(limit),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let encoder = copies.get_or_insert_with(|| device.create_command_encoder(&Default::default()));
            encoder.copy_buffer_to_buffer(buffer, 0, &larger, 0, buffer.size());
            *buffer = larger;
            true
        };
        let vertex_bytes = self.vertex_ranges.end * size_of::<Vertex>();
        let triangle_bytes = self.triangle_ranges.end * size_of::<[u32; 4]>();
        let vertices_grew = grow(&mut bindings.vertices, vertex_bytes, "RT shading vertex arena");
        let triangles_grew = grow(&mut bindings.triangles, triangle_bytes, "RT shading triangle arena");
        let grew = vertices_grew || triangles_grew;
        if let Some(encoder) = copies {
            // Before the writes below, which would otherwise be applied first and then copied over.
            queue.submit([encoder.finish()]);
        }
        let mut bytes = 0;
        for upload in self.uploads.drain(..) {
            let vertices: &[u8] = bytemuck::cast_slice(&upload.vertices);
            let triangles: &[u8] = bytemuck::cast_slice(&upload.triangles);
            queue.write_buffer(&bindings.vertices, (upload.first_vertex * size_of::<Vertex>()) as u64, vertices);
            queue.write_buffer(&bindings.triangles, (upload.first_triangle * size_of::<[u32; 4]>()) as u64, triangles);
            bytes += vertices.len() + triangles.len();
        }
        blackbox_trace::global()
            .counter("Vulkan RT hit-data uploads", &[("bytes", bytes as f64), ("buffer_grows", u8::from(grew) as f64)]);
        grew
    }
}
#[cfg(test)]
#[path = "arena_tests.rs"]
mod tests;
