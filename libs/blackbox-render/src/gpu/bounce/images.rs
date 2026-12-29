//! The images of the bounce light at one render size.

pub(super) struct Images {
    pub size: (u32, u32),
    /// Surface depth and normal per half-resolution cell: this frame's and the last one's.
    surfaces: [wgpu::TextureView; 2],
    /// The average kept from frame to frame: this frame's and the last one's.
    histories: [wgpu::TextureView; 2],
    current: usize,
    /// Working images of the blurs.
    pub work: [wgpu::TextureView; 2],
    /// The factor on the ambient light, at full resolution.
    pub output: wgpu::TextureView,
}

impl Images {
    /// The size of the traced image.
    pub fn half(size: (u32, u32)) -> (u32, u32) {
        (size.0.div_ceil(2), size.1.div_ceil(2))
    }

    pub fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let half = Self::half(size);
        let pair = |label| [0, 1].map(|_| image(device, label, half));
        Self {
            size,
            surfaces: pair("bounce light surfaces"),
            histories: pair("bounce light history"),
            current: 0,
            work: pair("bounce light blur"),
            output: image(device, "bounce light", size),
        }
    }

    pub fn surface(&self) -> &wgpu::TextureView {
        &self.surfaces[self.current]
    }
    pub fn last_surface(&self) -> &wgpu::TextureView {
        &self.surfaces[1 - self.current]
    }
    pub fn history(&self) -> &wgpu::TextureView {
        &self.histories[self.current]
    }
    pub fn last_history(&self) -> &wgpu::TextureView {
        &self.histories[1 - self.current]
    }

    /// This frame's images become the last frame's.
    pub fn swap(&mut self) {
        self.current = 1 - self.current;
    }
}

fn image(device: &wgpu::Device, label: &str, size: (u32, u32)) -> wgpu::TextureView {
    image_of(device, label, size, wgpu::TextureFormat::Rgba16Float)
}

pub(super) fn image_of(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    // R32Float cannot be drawn into on every backend, and nothing clears it.
    let attachment = match format {
        wgpu::TextureFormat::R32Float => wgpu::TextureUsages::empty(),
        _ => wgpu::TextureUsages::RENDER_ATTACHMENT,
    };
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: attachment
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// One empty pixel, which the materials take as "no bounce light".
pub(in crate::gpu) fn placeholder(device: &wgpu::Device) -> wgpu::TextureView {
    crate::gpu::surface::mask_with_format(device, (1, 1), "disabled bounce light", wgpu::TextureFormat::Rgba16Float)
}
