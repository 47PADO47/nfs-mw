//! The light cache: what arrives at the surfaces of the world, kept from frame to frame in the cells of a hash grid
//! (`light_cache.wgsl`). Paths of the frame bring samples, and [`LightCache::settle`] takes them into the averages.
use glam::Vec3;

/// A power of two: the shader masks with it.
const CELLS: u64 = 1 << 18;
/// `LightCell` in the shader (13 u32 fields).
const CELL: u64 = 52;
/// A frame whose sun or ambient light differs this much from the last one's is another time or weather, not a moment later.
const JUMP: f32 = 0.06;

pub(super) struct LightCache {
    pub cells: wgpu::Buffer,
    /// The sun, ambient and sky summary of the last frame.
    light: Option<[Vec3; 4]>,
}

fn cells(device: &wgpu::Device, count: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("light cache"),
        size: count * CELL,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

/// One free cell, for the binding while nothing uses the cache.
pub(in crate::gpu) fn placeholder(device: &wgpu::Device) -> wgpu::Buffer {
    cells(device, 1)
}

impl LightCache {
    pub fn new(device: &wgpu::Device) -> Self {
        Self { cells: cells(device, CELLS), light: None }
    }

    /// Prepare for a frame with this light and sky state. After a jump of either, the cells start afresh.
    pub fn follow(&mut self, encoder: &mut wgpu::CommandEncoder, light: [Vec3; 4]) {
        let jumped = |last: [Vec3; 4]| (0..4).any(|i| (light[i] - last[i]).abs().max_element() > JUMP);
        if self.light.replace(light).is_some_and(jumped) {
            encoder.clear_buffer(&self.cells, 0, None);
        }
    }

    pub fn groups() -> u32 {
        (CELLS / 64) as u32
    }
}
