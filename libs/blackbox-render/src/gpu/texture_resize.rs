//! Changing how many levels a texture has while it is drawn (texture streaming): the caller begins a texture of the new size, which
//! takes over the levels both have on the GPU, writes the levels that are new, over several frames if it likes, and then has it take
//! the place of the old one.

use super::Renderer;
use crate::TextureHandle;

/// Where the levels that `old` (width, height and levels) and a texture of size `new` share start in each, and how many levels the new
/// one has; `None` when the two are not levels of one picture.
fn shared_levels(old: [u32; 3], new: [u32; 2]) -> Option<(u32, u32, u32)> {
    let (first_old, first_new) = match new[0] >= old[0] {
        true => (0, (new[0] / old[0]).ilog2()),
        false => ((old[0] / new[0]).ilog2(), 0),
    };
    let same_size = (0..2).all(|axis| (old[axis] >> first_old).max(1) == (new[axis] >> first_new).max(1));
    (same_size && old[2] > first_old).then(|| (first_old, first_new, old[2] - first_old + first_new))
}

impl Renderer {
    /// See `RenderBackend::begin_texture_resize`.
    pub fn begin_texture_resize(&mut self, handle: TextureHandle, size: [u32; 2]) -> Option<TextureHandle> {
        let old = self.texture_views.get(&handle.raw())?.texture().clone();
        let old_shape = [old.width(), old.height(), old.mip_level_count()];
        if size.contains(&0) {
            return None;
        }
        let (first_old, first_new, levels) = shared_levels(old_shape, size)?;
        let format = old.format();
        let extent = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
        let (block, _) = format.block_dimensions();
        if !size.iter().all(|side| side.is_multiple_of(block)) {
            return None;
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("streamed texture"),
            size: extent,
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: old.usage(),
            view_formats: &[],
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("streamed texture's kept levels") });
        for level in 0..levels - first_new {
            let at = |texture, mip_level| wgpu::TexelCopyTextureInfo {
                texture,
                mip_level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            };
            let part = extent.mip_level_size(first_new + level, wgpu::TextureDimension::D2).physical_size(format);
            encoder.copy_texture_to_texture(at(&old, first_old + level), at(&texture, first_new + level), part);
        }
        self.queue.submit([encoder.finish()]);
        Some(self.keep_texture(&texture))
    }

    /// See `RenderBackend::write_texture_rows`.
    pub fn write_texture_rows(&mut self, handle: TextureHandle, level: u32, first_row: u32, bytes: &[u8]) -> bool {
        let Some(view) = self.texture_views.get(&handle.raw()) else { return false };
        let texture = view.texture();
        if level >= texture.mip_level_count() {
            return false;
        }
        let format = texture.format();
        let (block, _) = format.block_dimensions();
        let Some(block_bytes) = format.block_copy_size(None) else { return false };
        let size = texture.size().mip_level_size(level, wgpu::TextureDimension::D2).physical_size(format);
        let row_bytes = size.width / block * block_bytes;
        let rows = bytes.len() as u32 / row_bytes * block;
        if rows == 0 || !first_row.is_multiple_of(block) || first_row + rows > size.height {
            return false;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin: wgpu::Origin3d { x: 0, y: first_row, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &bytes[..(rows / block * row_bytes) as usize],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes),
                rows_per_image: Some(rows / block),
            },
            wgpu::Extent3d { width: size.width, height: rows, depth_or_array_layers: 1 },
        );
        true
    }

    /// See `RenderBackend::finish_texture_resize`.
    pub fn finish_texture_resize(&mut self, handle: TextureHandle, resized: TextureHandle) -> bool {
        let Some(new) = self.texture_views.get(&resized.raw()).cloned() else { return false };
        let Some(old) = self.texture_views.get(&handle.raw()).cloned() else {
            self.destroy_texture(resized);
            return false;
        };
        // Nothing draws it yet, so there is nothing else to undo.
        self.textures.remove(resized.raw());
        self.texture_views.remove(&resized.raw());
        let projected = self
            .projected
            .as_ref()
            .filter(|_| self.planar_receivers.contains(&handle.raw()))
            .map(|capture| (capture.output(), capture.receiver_matrix));
        let group = self.diffuse_group(&new, projected, self.texture_scrolls.get(&handle.raw()));
        if let Some(slot) = self.textures.get_mut(handle.raw()) {
            *slot = group;
        }
        if let Some(normal) = &mut self.normal {
            normal.show_in_place(&self.device, &old, &new);
        }
        if let Some(window) = &mut self.window {
            window.show_in_place(&self.device, &self.shared.bindings.sampler, &old, &new);
        }
        self.texture_views.insert(handle.raw(), new);
        if let Some(rt) = &mut self.ray_reflections {
            rt.resize_texture(handle.raw());
        }
        true
    }
}

#[cfg(test)]
#[path = "texture_resize_tests.rs"]
mod tests;
