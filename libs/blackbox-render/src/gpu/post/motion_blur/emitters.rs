//! Keep already exposed streaks sharp. Reduce the exposure of hot gas only close to its
//! nozzle. The underlying scene keeps both its depth and its velocity.
use blackbox_gfx::{EffectLayer, EffectVertex, FlameVolume};
use glam::Vec3;

use crate::gpu::instances::InstanceBuffer;

pub(super) struct Emitters {
    vertices: Vec<EffectVertex>,
    buffer: InstanceBuffer,
    pipeline: wgpu::RenderPipeline,
}

impl Emitters {
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        cache: Option<&wgpu::PipelineCache>,
    ) -> Self {
        let vertices = wgpu::VertexBufferLayout {
            array_stride: size_of::<EffectVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32x2, 3 => Float32x2],
        };
        let dx12 = device.adapter_info().backend == wgpu::Backend::Dx12;
        let pipeline = blackbox_gpu_passes::compile::render(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("emitter velocities"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_emitter"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertices)],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs_emitter"),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &[("DX12_POSITION_W", f64::from(u8::from(dx12)))],
                        ..Default::default()
                    },
                    targets: &[Some(wgpu::ColorTargetState {
                        format: super::FORMAT,
                        // Overlapping footprints use the shortest exposure. Never replace the road vector.
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent::REPLACE,
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Min,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::ALPHA,
                    })],
                }),
                multiview_mask: None,
                cache,
            },
        );
        Self { vertices: Vec::new(), buffer: InstanceBuffer::new(device), pipeline }
    }

    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layer: &EffectLayer) {
        self.vertices.clear();
        for flame in &layer.flames {
            jet(&mut self.vertices, flame);
        }
        let mut start = 0;
        for range in &layer.drifting_streaks {
            if range.start < start || range.end > layer.streaks.len() || range.is_empty() {
                continue;
            }
            self.streaks(&layer.streaks[start..range.start]);
            start = range.end;
        }
        self.streaks(&layer.streaks[start..]);
        self.buffer.upload(device, queue, &self.vertices);
    }

    fn streaks(&mut self, vertices: &[EffectVertex]) {
        self.vertices.extend(vertices.iter().map(|v| EffectVertex { detail: [0.0; 2], ..*v }));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.vertices.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.buffer.buffer.slice(..));
        pass.draw(0..self.vertices.len() as u32, 0..1);
    }
}

// Follow only the first part of the jet, where the flow is still attached to the pipe.
// Further out the gas and its embers take the same exposure as the passing scene.
fn jet(vertices: &mut Vec<EffectVertex>, volume: &FlameVolume) {
    let a = &volume.appearance;
    if !volume.blue || volume.intensity <= 0.0 || a.billow.is_some() {
        return;
    }
    let world = volume.to_world;
    for i in 0..12 {
        let t = i as f32 / 24.0;
        let (point, radius) = match a.fireball {
            Some(ball) => {
                if t < ball.back || t > ball.front {
                    continue;
                }
                let spread = (t * 1.6).min(1.0);
                (ball.nozzle + ball.along(t), ball.nozzle_radius + (ball.radius - ball.nozzle_radius) * spread)
            }
            None => {
                let bend = ((t - 0.35) / 0.65).max(0.0);
                let centre = Vec3::Y * (t - 0.5) + a.bend * bend * bend;
                (world.transform_point3(centre), world.x_axis.length() * 0.28 / a.radial_scale.max(1.0))
            }
        };
        EffectLayer::particle_quad(vertices, [point; 4], [255; 4], [radius, t]);
    }
}
