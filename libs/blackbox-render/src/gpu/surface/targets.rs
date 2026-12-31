//! Scene-resolution depth and world normals. No previous-frame data.
// UNORM8 cannot represent an encoded zero component (0.5) exactly; its decoded
// tilt makes long AO samples falsely self-occlude flat surfaces.
pub(super) const NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub(super) const MATERIAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub(in crate::gpu) const MIRROR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(in crate::gpu) struct Targets {
    pub size: (u32, u32),
    pub depth: wgpu::TextureView,
    pub normals: wgpu::TextureView,
    /// Surface colour and roughness, only while DLSS Ray Reconstruction needs them.
    pub material: Option<wgpu::TextureView>,
    /// What the reflection rays of the colour pass tell Ray Reconstruction (`ray_guide.wgsl`).
    pub mirror: Option<wgpu::TextureView>,
}

impl Targets {
    pub(in crate::gpu) fn with_depth(
        device: &wgpu::Device,
        size: (u32, u32),
        depth: wgpu::TextureView,
        material: bool,
    ) -> Self {
        let make = |format, label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let material = material.then(|| make(MATERIAL_FORMAT, "surface colour and roughness"));
        Self { size, depth, normals: make(NORMAL_FORMAT, "surface normals"), material, mirror: None }
    }
    /// Make or drop the image of the reflection rays, and empty it for this frame.
    pub(super) fn take_mirror(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, wanted: bool) {
        if !wanted {
            self.mirror = None;
            return;
        }
        let size = self.size;
        let view = self.mirror.get_or_insert_with(|| mirror(device, size));
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("empty reflection guide"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    #[cfg(test)]
    pub(in crate::gpu) fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        Self::with_depth(device, size, crate::gpu::resources::create_depth(device, size.0, size.1), false)
    }
}

/// An image the reflection rays write (`ray_guide.wgsl`).
pub(in crate::gpu) fn mirror(device: &wgpu::Device, size: (u32, u32)) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("reflection guide"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: MIRROR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}
