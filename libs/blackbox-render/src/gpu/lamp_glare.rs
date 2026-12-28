//! Depth-tested lens response for point sources in the main view.
use super::Renderer;
use blackbox_gfx::{FrameParams, Projection, effects::FlareSource};
use glam::Vec3;
use wgpu::util::DeviceExt;

#[derive(Default)]
pub(super) struct Pass {
    pub sources: Vec<FlareSource>,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    visible: Vec<Sprite>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Sprite {
    centre: [f32; 4],
    colour: [f32; 4],
}

fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("point light optics"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/lamp_glare.wgsl").into()),
    });
    blackbox_gpu_passes::compile::render(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("point light optics"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Sprite>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::REPLACE,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        },
    )
}

impl Renderer {
    pub(super) fn encode_lamp_glare(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &FrameParams,
    ) {
        let Projection::PerspectiveInfiniteReverse { fov_y, .. } = frame.projection else { return };
        let night = self.night_blend.unwrap_or(f32::from(self.experiments.experimental_night));
        let headlights = self.experiments.vehicle_glare && night > 0.0;
        if self.lamp_glare.sources.is_empty() && !headlights {
            return;
        }
        let matrix = self.world_to_clip(frame);
        let optics = &mut self.lamp_glare;
        optics.visible.clear();
        let focal = 0.5 / (0.5 * fov_y).tan().max(0.01);
        let mut add = |source: &FlareSource| {
            let clip = matrix * source.position.extend(1.0);
            if !clip.is_finite() || clip.w <= 1.0 || clip.w >= 180.0 || source.gain <= 0.0 {
                return;
            }
            let p = clip.truncate() / clip.w;
            let edge = p.x.abs().max(p.y.abs());
            if edge >= 1.0 {
                return;
            }
            let fade = ((1.0 - edge) * 12.0).min(1.0) * ((180.0 - clip.w) / 70.0).min(1.0);
            let gain = source.gain.min(2.0) * fade / (1.0 + 0.013 * clip.w);
            // Allow the depth of the glass itself. Reject foreground occluders.
            let z = clip.z / (clip.w - 0.32);
            let radius = (0.21 * focal / clip.w).clamp(0.001, 0.023);
            optics
                .visible
                .push(Sprite { centre: [p.x, p.y, z, radius], colour: source.colour.extend(gain).to_array() });
        };
        for source in &optics.sources {
            add(source);
        }
        if headlights {
            for light in self.local_lights.iter().filter(|l| l.upper_plane.is_some()) {
                let position = Vec3::from_array(light.position);
                let eye = (frame.camera_position - position).normalize_or_zero();
                let facing = eye.dot(Vec3::from_array(light.direction).normalize_or_zero());
                if facing < 0.7 {
                    continue;
                }
                let colour = Vec3::from_array(light.color);
                let peak = colour.max_element().max(0.01);
                add(&FlareSource {
                    position,
                    colour: colour / peak,
                    gain: night * peak.min(1.6) * ((facing - 0.7) / 0.3).powi(2),
                });
            }
        }
        if optics.visible.is_empty() {
            return;
        }
        let format = target.texture().format();
        if optics.pipeline.as_ref().is_none_or(|(f, _)| *f != format) {
            optics.pipeline = Some((format, pipeline(&self.device, format)));
        }
        let Some((_, pipe)) = &optics.pipeline else { return };
        let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("projected lamps"),
            contents: bytemuck::cast_slice(&optics.visible),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lamp depth"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(depth) }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("point light optics"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..12, 0..optics.visible.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use crate::gpu::test_support;
    use blackbox_gfx::*;
    use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
    use glam::{Mat4, Vec3};

    #[test]
    #[ignore = "needs a native GPU"]
    fn lens_ghost_tracks_the_source_and_respects_depth() {
        let _gpu = test_support::serial();
        let mut r = test_support::headless((320, 200)).expect("native GPU");
        let frame = FrameParams {
            view: glam::camera::rh::view::look_at_mat4(Vec3::ZERO, Vec3::Y, Vec3::Z),
            projection: Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 1.6, near: 0.1 },
            camera_position: Vec3::ZERO,
            light_dir: -Vec3::Z,
            clear_color: [0.0; 3],
            fog: None,
            scattering: None,
            surface_light: None,
            camera_cut: false,
            shadow_tuning: None,
        };

        let mut layer = EffectLayer::default();
        layer.flares.push(effects::FlareSource { position: Vec3::new(6., 10., 0.), colour: Vec3::ONE, gain: 1.6 });
        let peak = |image: &[u8], start: usize, end: usize| {
            image
                .as_chunks::<1280>()
                .0
                .iter()
                .flat_map(|row| row[4 * start..4 * end].as_chunks::<4>().0.iter())
                .map(|rgb| rgb[1])
                .max()
                .unwrap()
        };
        r.set_effects(&layer);
        let image = r.capture(320, 200, &frame, &[]).unwrap();
        assert!(peak(&image, 250, 290) > 25 && peak(&image, 70, 100) > 1, "source and ghost must both show");
        layer.flares[0].position.x = -6.;
        r.set_effects(&layer);
        let moved = r.capture(320, 200, &frame, &[]).unwrap();
        assert!(peak(&moved, 220, 250) > 1 && peak(&moved, 70, 100) == 0, "reflection must cross the optical centre");
        let mut m = MeshBuilder::new();
        m.state(None, BlendMode::Opaque, Shading::Prelit);
        m.cuboid(Vec3::new(-3.3, 4.99, -0.4), Vec3::new(-2.7, 5.01, 0.4), prelit([0.; 3], 1.0));
        let wall = Instance::new(m.finish().upload(&mut r, "point light blocker"), Mat4::IDENTITY);
        let hidden = r.capture(320, 200, &frame, &[wall]).unwrap();
        assert_eq!(peak(&hidden, 220, 250), 0);
        layer.clear();
        r.set_effects(&layer);
        assert_eq!(peak(&r.capture(320, 200, &frame, &[]).unwrap(), 0, 320), 0);
    }
}
