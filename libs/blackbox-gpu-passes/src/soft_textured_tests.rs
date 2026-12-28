//! GPU checks of the soft textured effects: the look of the ordinary ones, with a fade at the scene in place of a cut.

use blackbox_gfx::{BlendMode, EffectLayer, TextureHandle, TexturedEffect};
use glam::Vec3;

use crate::test_support::{Gpu, serial};
use crate::{Effects, Globals, SoftDraw, WorldBindings, create_depth};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[test]
#[ignore = "needs a Vulkan GPU"]
fn soft_textured_particles_vulkan() {
    let _lock = serial();
    let mut bench = Bench::new(wgpu::Backends::VULKAN);
    let large = 1.5;
    let size = [64, 64];
    for blend in [BlendMode::AlphaBlend, BlendMode::Additive] {
        let hard = bench.sample(blend, None, 20.0, size);
        let far = bench.sample(blend, Some(large), 20.0, size);
        assert!(hard[0] > 40 && hard[0].abs_diff(far[0]) <= 1, "{blend:?}: clear of the scene it looks the same");
        let near = bench.sample(blend, Some(large), 5.3, size);
        assert!(near[0] > 2 && near[0] < hard[0] / 2, "{blend:?}: {near:?} fades before it meets the scene");
        assert_eq!(bench.sample(blend, Some(large), 5.0, size)[0], 0, "{blend:?}: gone where it meets it");
        assert_eq!(bench.sample(blend, Some(large), 4.0, size)[0], 0, "{blend:?}: hidden behind it");
        let small = bench.sample(blend, Some(0.05), 5.06, size);
        assert!(small[0].abs_diff(hard[0]) <= 1, "{blend:?}: a small particle stays whole close to the ground");
        for other in [[32, 32], [128, 128], [200, 50], [50, 200]] {
            let resized = bench.sample(blend, Some(large), 5.3, other);
            assert!(resized[0].abs_diff(near[0]) <= 3, "{blend:?} {other:?}: {resized:?} for {near:?}");
        }
    }
}

struct Bench {
    gpu: Gpu,
    bindings: WorldBindings,
    effects: Effects,
    texture: wgpu::BindGroup,
}

impl Bench {
    fn new(backend: wgpu::Backends) -> Self {
        let gpu = Gpu::new(backend);
        let bindings = WorldBindings::new(&gpu.device);
        let effects = Effects::new(&gpu.device, FORMAT, &bindings, None);
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dust"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            texture.as_image_copy(),
            &[100, 80, 60, 100],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
            texture.size(),
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let texture = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dust"),
            layout: &bindings.texture_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&bindings.sampler) },
            ],
        });
        Self { gpu, bindings, effects, texture }
    }

    /// The middle of a picture of a particle 5 m away before a wall at `wall` metres. Without a `fade` distance the
    /// particle is an ordinary textured one.
    fn sample(&mut self, blend: BlendMode, fade: Option<f32>, wall: f32, [width, height]: [u32; 2]) -> [u8; 4] {
        let Gpu { device, queue } = &self.gpu;
        let aspect = width as f32 / height as f32;
        let projection = glam::camera::rh::proj::directx::perspective_infinite_reverse(1.0, aspect, 0.1);
        let globals = Globals {
            view_proj: projection.to_cols_array_2d(),
            camera_pos: [0.0, 0.0, 0.0, 1.0],
            light_dir: [0.0; 4],
            fog_color: [0.0; 4],
            fog_range: [f32::MAX, f32::MAX, 0.0, 0.0],
            scatter_rayleigh: [0.0; 4],
            scatter_mie: [0.0; 4],
            to_sun: [0.0; 4],
            surface_ambient: [0.0; 4],
            surface_diffuse: [0.0; 4],
            camera_right: [0.0; 4],
            clip_plane: [0.0; 4],
            water: [0.0; 4],
            air: [0.0; 4],
        };
        queue.write_buffer(&self.bindings.globals, 0, bytemuck::bytes_of(&globals));
        let mut layer = EffectLayer::default();
        let mut vertices = Vec::new();
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Vec3::new(x, y, -5.0));
        EffectLayer::particle_quad(&mut vertices, corners, [255; 4], [2.0, fade.unwrap_or(0.0)]);
        let effect = TexturedEffect { texture: TextureHandle::from_raw(0), blend, vertices };
        match fade {
            Some(_) => layer.soft_textured.push(effect),
            None => layer.textured.push(effect),
        }
        self.effects.upload(device, queue, &layer);

        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("soft textured target"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let depth = create_depth(device, width, height);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("wall and ordinary effects"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(projection.project_point3(Vec3::new(0.0, 0.0, -wall)).z),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bindings.globals_bind_group, &[]);
            self.effects.draw_textured(&mut pass, |_| Some(&self.texture));
        }
        let draw = SoftDraw {
            target: &view,
            depth: &depth,
            globals: &self.bindings.globals_bind_group,
            inverse_view_proj: projection.inverse(),
            camera_position: Vec3::ZERO,
            camera_cut: false,
            local_fog_shadows: None,
        };
        self.effects.draw_soft(device, queue, &mut encoder, &draw, |_| Some(&self.texture));
        let rgba = self.gpu.finish(encoder, &target);
        let middle = ((height / 2 * width + width / 2) * 4) as usize;
        rgba[middle..middle + 4].try_into().unwrap()
    }
}
