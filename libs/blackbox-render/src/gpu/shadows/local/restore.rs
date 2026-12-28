//! Putting a lamp's kept depth back only where moving casters were drawn over it.
//!
//! An atlas layer holds a lamp's kept image with the moving casters of its last draw on top. The rest of the layer
//! still is the kept image, so the next draw needs back only the rectangle those casters covered. Depth cannot be
//! copied in part, and copying whole layers cost more than drawing the casters: a pass writes the texels instead.
use glam::{Mat4, Vec3, Vec4};

/// Texels of a layer: left, top, width and height.
pub(super) type Area = [u32; 4];

/// A kept depth image, and the group a restoring pass reads it through.
#[derive(Clone)]
pub(super) struct Image {
    pub view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

pub(super) struct Restore {
    pipeline: wgpu::RenderPipeline,
}

impl Restore {
    pub fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("restore lamp depth"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/shadow_restore.wgsl").into()),
        });
        let pipeline = blackbox_gpu_passes::compile::render(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("restore lamp depth"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                multiview_mask: None,
                cache,
            },
        );
        Self { pipeline }
    }

    /// A new kept image of `resolution` texels a side.
    pub fn image(&self, device: &wgpu::Device, resolution: u32) -> Image {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kept static lamp depth"),
            size: wgpu::Extent3d { width: resolution, height: resolution, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kept static lamp depth"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
        });
        Image { view, group }
    }

    /// Write `area` of `image` into `layer`.
    pub fn record(&self, encoder: &mut wgpu::CommandEncoder, image: &Image, layer: &wgpu::TextureView, area: Area) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("restore lamp depth"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: layer,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &image.group, &[]);
        pass.set_scissor_rect(area[0], area[1], area[2], area[3]);
        pass.draw(0..3, 0..1);
    }
}

/// The texels of a layer that a caster inside this sphere can cover, `None` for no texel.
pub(super) fn covered(matrix: Mat4, resolution: u32, (center, radius): (Vec3, f32)) -> Option<Area> {
    let corners: [Vec4; 8] = std::array::from_fn(|corner| {
        let side = |bit: usize| if corner >> bit & 1 == 0 { -radius } else { radius };
        matrix * (center + Vec3::new(side(0), side(1), side(2))).extend(1.0)
    });
    let size = resolution as f32;
    let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    let mut take = |clip: Vec4| {
        let texel = [(clip.x / clip.w * 0.5 + 0.5) * size, (0.5 - clip.y / clip.w * 0.5) * size];
        for axis in 0..2 {
            low[axis] = low[axis].min(texel[axis]);
            high[axis] = high[axis].max(texel[axis]);
        }
    };
    for (index, &corner) in corners.iter().enumerate() {
        if corner.w >= NEAR {
            take(corner);
        }
        // The part of the box in front of the lamp ends where its edges cross the near plane.
        for other in [1, 2, 4].map(|bit| index ^ bit).into_iter().filter(|&other| other > index) {
            let other = corners[other];
            if (corner.w < NEAR) != (other.w < NEAR) {
                take(corner.lerp(other, (NEAR - corner.w) / (other.w - corner.w)));
            }
        }
    }
    // One texel of margin for the rounding of the projection.
    let low = low.map(|v| (v - 1.0).floor().max(0.0) as u32);
    let high = high.map(|v| (v + 1.0).ceil().clamp(0.0, size) as u32);
    (low[0] < high[0] && low[1] < high[1]).then(|| [low[0], low[1], high[0] - low[0], high[1] - low[1]])
}

/// Just nearer than the near plane of a lamp's projection (`local.rs`), which clips every caster.
const NEAR: f32 = 0.149;

#[cfg(test)]
mod tests {
    use super::covered;
    use glam::{Mat4, Vec3};

    fn lamp() -> Mat4 {
        glam::camera::rh::proj::directx::perspective(1.0, 1.0, 0.15, 20.0)
            * glam::camera::rh::view::look_at_mat4(Vec3::Z * 5.0, Vec3::ZERO, Vec3::Y)
    }

    #[test]
    fn the_covered_area_holds_every_point_of_the_caster_and_little_more() {
        // The last one reaches past the lamp, at its side: only a strip of the map can show it.
        for (center, radius, share) in [
            (Vec3::new(0.5, 0.2, 0.0), 0.5, 0.1),
            (Vec3::new(1.0, -0.4, 1.0), 0.3, 0.05),
            (Vec3::new(2.0, 0.0, 3.5), 1.6, 0.45),
        ] {
            let area = covered(lamp(), 256, (center, radius)).unwrap();
            for step in 0..4096 {
                let (turn, rise) = (step as f32 * 0.7, (step as f32 * 0.37).sin());
                let flat = (1.0 - rise * rise).sqrt();
                let clip =
                    lamp() * (center + Vec3::new(turn.cos() * flat, turn.sin() * flat, rise) * radius).extend(1.0);
                let point = clip / clip.w;
                if clip.w < 0.15 || point.x.abs() > 1.0 || point.y.abs() > 1.0 {
                    continue;
                }
                let texel = [(point.x * 0.5 + 0.5) * 256.0, (0.5 - point.y * 0.5) * 256.0];
                for axis in 0..2 {
                    let start = area[axis] as f32;
                    assert!(texel[axis] >= start && texel[axis] <= start + area[axis + 2] as f32, "{center} {area:?}");
                }
            }
            assert!((area[2] * area[3]) as f32 <= 256.0 * 256.0 * share, "{center} {area:?}");
        }
    }

    #[test]
    fn a_caster_beside_or_behind_the_map_covers_nothing() {
        assert_eq!(covered(lamp(), 256, (Vec3::X * 30.0, 0.5)), None);
        assert_eq!(covered(lamp(), 256, (Vec3::Z * 9.0, 0.5)), None);
    }
}
