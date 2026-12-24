//! Texture upload and release.

use super::Renderer;
use crate::{PixelFormat, TextureDesc, TextureHandle};

impl Renderer {
    /// Upload a texture. BC formats need [`Self::supports_bc`] and a block-aligned size.
    pub fn create_texture(&mut self, desc: &TextureDesc<'_>) -> TextureHandle {
        let (format, block, block_bytes) = match desc.format {
            PixelFormat::Bc1 => (wgpu::TextureFormat::Bc1RgbaUnorm, 4, 8),
            PixelFormat::Bc2 => (wgpu::TextureFormat::Bc2RgbaUnorm, 4, 16),
            PixelFormat::Bc3 => (wgpu::TextureFormat::Bc3RgbaUnorm, 4, 16),
            PixelFormat::Rgba8 => (wgpu::TextureFormat::Rgba8Unorm, 1, 4),
        };
        let size = wgpu::Extent3d { width: desc.width, height: desc.height, depth_or_array_layers: 1 };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(desc.label),
            size,
            mip_level_count: desc.mips.len().max(1) as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            // Read by a resize (`texture_resize.rs`), which copies the levels it keeps.
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        for (level, data) in desc.mips.iter().enumerate() {
            let w = (desc.width >> level).max(1);
            let h = (desc.height >> level).max(1);
            let (blocks_w, blocks_h) = (w.div_ceil(block), h.div_ceil(block));
            let needed = (blocks_w * blocks_h * block_bytes) as usize;
            if data.len() < needed {
                log::warn!("{}: mip {level} is {} bytes, expected {needed}", desc.label, data.len());
                break;
            }
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &data[..needed],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(blocks_w * block_bytes),
                    rows_per_image: Some(blocks_h),
                },
                size.mip_level_size(level as u32, wgpu::TextureDimension::D2).physical_size(format),
            );
        }
        self.keep_texture(&texture)
    }

    /// Give `texture` a handle to draw it by.
    pub(super) fn keep_texture(&mut self, texture: &wgpu::Texture) -> TextureHandle {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.diffuse_group(&view, None, None);
        let slot = self.textures.insert(bind_group);
        self.texture_views.insert(slot, view);
        TextureHandle::from_raw(slot)
    }

    /// Free a texture. Draws that still reference it fall back to white.
    pub fn destroy_texture(&mut self, handle: TextureHandle) {
        if handle.raw() != 0 {
            self.planar_receivers.retain(|&receiver| receiver != handle.raw());
            self.textures.remove(handle.raw());
            self.texture_views.remove(&handle.raw());
            self.texture_scrolls.remove(&handle.raw());
            self.texture_params.remove(&handle.raw());
            self.redirects.forget(handle.raw());
            if let Some(rt) = &mut self.ray_reflections {
                rt.remove_texture(handle.raw());
            }
        }
    }

    /// Draw `to` wherever `from` is used, until changed (`None` restores `from`).
    /// Animated textures switch frames this way without touching meshes.
    pub fn redirect_texture(&mut self, from: TextureHandle, to: Option<TextureHandle>) {
        match to {
            Some(to) if to != from => {
                self.redirects.insert(from.raw(), to.raw());
            }
            _ => {
                self.redirects.remove(from.raw());
            }
        }
    }

    /// Overwrite `region` (`[x, y, width, height]`) of the base level of an RGBA texture; see `RenderBackend::update_texture`. One
    /// `write_texture` of the region's bytes: nothing is allocated and the bind group is kept.
    pub fn update_texture(&mut self, handle: TextureHandle, region: [u32; 4], rgba: &[u8]) -> bool {
        let Some(view) = self.texture_views.get(&handle.raw()) else { return false };
        let texture = view.texture();
        let [x, y, width, height] = region;
        let fits = texture.format() == wgpu::TextureFormat::Rgba8Unorm
            && width > 0
            && height > 0
            && x.checked_add(width).is_some_and(|end| end <= texture.width())
            && y.checked_add(height).is_some_and(|end| end <= texture.height());
        if !fits || rgba.len() != (width * height * 4) as usize {
            return false;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        true
    }

    /// Give a one-level RGBA texture another picture of the same size; see `RenderBackend::replace_texture`. The texture,
    /// its bind group and the meshes that draw it stay as they are.
    pub fn replace_texture(&mut self, handle: TextureHandle, [width, height]: [u32; 2], rgba: &[u8]) -> bool {
        let Some(view) = self.texture_views.get(&handle.raw()) else { return false };
        let texture = view.texture();
        if [texture.width(), texture.height(), texture.mip_level_count()] != [width, height, 1] {
            return false;
        }
        let replaced = self.update_texture(handle, [0, 0, width, height], rgba);
        if replaced && let Some(rt) = &mut self.ray_reflections {
            rt.repaint_texture(handle.raw());
        }
        replaced
    }

    pub fn set_texture_uv_offset(&mut self, handle: TextureHandle, offset: [f32; 2]) {
        self.write_texture_params(handle, |p| [p[0], p[1]] = offset);
    }

    /// How a tiled texture varies (`texture_scroll.z` in `scene.wgsl`, `texture_variation.wgsl`).
    pub fn set_texture_variation(&mut self, handle: TextureHandle, variation: blackbox_gfx::TextureVariation) {
        self.write_texture_params(handle, |p| [p[2], p[3]] = [variation.code(), variation.layer_code()]);
    }

    pub(super) fn mark_retroreflective(&mut self, handle: TextureHandle) {
        self.write_texture_params(handle, |p| p[3] = 1.0);
    }

    /// Change the per-texture uniform (UV offset in xy, variation code in z, layer code or retroreflection in w), creating it on first use.
    fn write_texture_params(&mut self, handle: TextureHandle, change: impl FnOnce(&mut [f32; 4])) {
        let Some(view) = self.texture_views.get(&handle.raw()) else { return };
        if !self.texture_scrolls.contains_key(&handle.raw()) {
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("texture UV offset"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let projected = self
                .projected
                .as_ref()
                .filter(|_| self.planar_receivers.contains(&handle.raw()))
                .map(|capture| (capture.output(), capture.receiver_matrix));
            let group = self.diffuse_group(view, projected, Some(&buffer));
            self.texture_scrolls.insert(handle.raw(), buffer);
            if let Some(slot) = self.textures.get_mut(handle.raw()) {
                *slot = group;
            }
        }
        let words = self.texture_params.entry(handle.raw()).or_default();
        change(words);
        self.queue.write_buffer(&self.texture_scrolls[&handle.raw()], 0, bytemuck::cast_slice(&words[..]));
    }
}
