//! AMD Ray Regeneration in place of the history and the blurs: a small pass makes its inputs from what the trace
//! wrote.
use super::images::{self, Images};
use crate::gpu::ffx::{Camera, Denoiser, DenoiserRuntime, Images as Views};
use crate::gpu::pending::PendingCommands;

const COMMON: &str = include_str!("../../shaders/bounce_common.wgsl");

pub(super) struct Regenerated {
    denoiser: Denoiser,
    prepare: wgpu::ComputePipeline,
    linear_depth: wgpu::TextureView,
    motion: wgpu::TextureView,
    normals: wgpu::TextureView,
    /// White for the diffuse albedo and black for the specular: the signal is light without any.
    albedo: [wgpu::TextureView; 2],
}

/// What the inputs are made from.
pub(super) struct Sources<'a> {
    pub params: &'a wgpu::Buffer,
    pub motion: &'a wgpu::TextureView,
    pub images: &'a Images,
}

impl Regenerated {
    pub fn new(
        runtime: &DenoiserRuntime,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: Option<&wgpu::PipelineCache>,
        encoder: &mut wgpu::CommandEncoder,
        images: &Images,
    ) -> Result<Self, String> {
        let size = Images::half(images.size);
        let denoiser = Denoiser::new(runtime, device, queue, size)?;
        let shader = include_str!("../../shaders/bounce_regeneration.wgsl");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bounce light regeneration inputs"),
            source: wgpu::ShaderSource::Wgsl(format!("{COMMON}\n{shader}").into()),
        });
        let prepare = blackbox_gpu_passes::compile::compute(
            device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("prepare"),
                layout: None,
                module: &module,
                entry_point: Some("prepare"),
                compilation_options: Default::default(),
                cache,
            },
        );
        let image = |label, format| images::image_of(device, label, size, format);
        let albedo = [(wgpu::Color::WHITE, "diffuse"), (wgpu::Color::BLACK, "specular")].map(|(colour, label)| {
            let view = image(label, wgpu::TextureFormat::Rgba8Unorm);
            clear(encoder, &view, colour);
            view
        });
        // The DLL writes it unseen by wgpu, which would otherwise zero it just before it is read.
        clear(encoder, &images.work[0], wgpu::Color::BLACK);
        Ok(Self {
            denoiser,
            prepare,
            linear_depth: image("bounce light linear depth", wgpu::TextureFormat::R32Float),
            motion: image("bounce light motion", wgpu::TextureFormat::Rgba16Float),
            normals: image("bounce light normals", wgpu::TextureFormat::Rgba16Float),
            albedo,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        self.denoiser.size()
    }

    #[cfg(test)]
    pub fn frames(&self) -> u32 {
        self.denoiser.frames()
    }

    /// Denoise the second working image, which the trace wrote, into the first. `encoder` is submitted on the way.
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pending: &PendingCommands,
        sources: &Sources<'_>,
        camera: &Camera,
    ) -> Result<(), String> {
        let Sources { params, motion, images } = *sources;
        let size = self.denoiser.size();
        let texture =
            |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bounce light regeneration inputs"),
            layout: &self.prepare.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() },
                texture(1, images.surface()),
                texture(2, motion),
                texture(3, &self.linear_depth),
                texture(4, &self.motion),
                texture(5, &self.normals),
            ],
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bounce light regeneration inputs"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.prepare);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(size.0.div_ceil(8), size.1.div_ceil(8), 1);
        }
        let [output, signal] = &images.work;
        let [diffuse, specular] = &self.albedo;
        let views = Views {
            linear_depth: &self.linear_depth,
            motion: &self.motion,
            normals: &self.normals,
            specular_albedo: specular,
            diffuse_albedo: diffuse,
            signal,
            output,
        };
        self.denoiser.dispatch(queue, encoder, pending, &views, camera)
    }
}

fn clear(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, colour: wgpu::Color) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("bounce light regeneration"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(colour), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}
