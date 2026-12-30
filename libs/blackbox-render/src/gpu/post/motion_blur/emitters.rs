//! Streaks have already integrated their exposure. Jets follow the emitter instead of the road.
//! Rasterise their footprints into the velocity pass only, leaving the upscaler's vectors alone.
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
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: super::FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache,
            },
        );
        Self { vertices: Vec::new(), buffer: InstanceBuffer::new(device), pipeline }
    }

    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layer: &EffectLayer,
        car: Option<blackbox_gfx::SharpCar>,
    ) {
        self.vertices.clear();
        if let Some(car) = car.filter(|_| !layer.flames.is_empty()) {
            let local = car.to_world.inverse();
            for flame in &layer.flames {
                let nozzle = match flame.appearance.fireball {
                    Some(ball) => ball.nozzle,
                    None => flame.to_world.transform_point3(Vec3::NEG_Y * 0.5),
                };
                if local.transform_point3(nozzle).abs().cmple(car.half).all() {
                    jet(&mut self.vertices, flame);
                }
            }
        }
        // Already exposed streaks win over a jet if the two cross.
        for v in &layer.streaks {
            self.vertices.push(EffectVertex { detail: [0.0, v.detail[1]], ..*v });
        }
        self.buffer.upload(device, queue, &self.vertices);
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

// Cover the bright stream with overlapping discs along its centreline. The whole bounding box
// would leave a sharp rectangle of road around the much narrower, bending jet.
fn jet(vertices: &mut Vec<EffectVertex>, volume: &FlameVolume) {
    let a = &volume.appearance;
    if !volume.blue || volume.intensity <= 0.0 || a.billow.is_some() {
        return;
    }
    let world = volume.to_world;
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let (point, radius) = match a.fireball {
            Some(ball) => {
                if t < ball.back || t > ball.front {
                    continue;
                }
                let spread = (t * 3.0).min(1.0);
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
