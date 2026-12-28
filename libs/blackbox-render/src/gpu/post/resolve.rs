//! The built-in copy of the chain's last image to the output with a plain clamp. It runs only when the last
//! pass cannot write the output itself ([`super::plan::needs_resolve`]): with no pass at all it takes the scene
//! to the output, and when the sizes differ it scales the image bilinearly.

use std::collections::HashMap;

use blackbox_gpu_passes::BindCache;

use super::{PassContext, PassIo, PostPass};

/// Which fragment entry point a pipeline uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Mode {
    /// Input and output have the same size: copy texels exactly.
    Copy,
    /// Different sizes: bilinear filtering.
    Scaled,
    CopyHdr,
    ScaledHdr,
}

impl Mode {
    fn entry(self) -> &'static str {
        match self {
            Self::Copy => "fs_copy",
            Self::Scaled => "fs_scaled",
            Self::CopyHdr => "fs_copy_hdr",
            Self::ScaledHdr => "fs_scaled_hdr",
        }
    }
}

pub(in crate::gpu) struct Resolve {
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    pipelines: HashMap<(Mode, wgpu::TextureFormat), wgpu::RenderPipeline>,
    /// Bind groups per input view: the sampler and the layout never change.
    bind_groups: BindCache<wgpu::TextureView, wgpu::BindGroup>,
    /// Used by the pipelines built per mode and format.
    cache: Option<wgpu::PipelineCache>,
}

impl Resolve {
    pub(in crate::gpu) fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("resolve"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/resolve.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("resolve"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("resolve"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("resolve"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            shader,
            layout,
            pipeline_layout,
            sampler,
            pipelines: HashMap::new(),
            bind_groups: BindCache::default(),
            cache: cache.cloned(),
        }
    }
}

/// The pipeline of one mode writing `format`.
fn build_pipeline(
    device: &wgpu::Device,
    cache: Option<&wgpu::PipelineCache>,
    shader: &wgpu::ShaderModule,
    pipeline_layout: &wgpu::PipelineLayout,
    mode: Mode,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    blackbox_gpu_passes::compile::render(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("resolve"),
            layout: Some(pipeline_layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(mode.entry()),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache,
        },
    )
}

impl PostPass for Resolve {
    fn name(&self) -> &'static str {
        "resolve"
    }

    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        let mode = match (io.input_size == io.output_size, io.output_format == wgpu::TextureFormat::Rgba16Float) {
            (true, true) => Mode::CopyHdr,
            (false, true) => Mode::ScaledHdr,
            (true, false) => Mode::Copy,
            (false, false) => Mode::Scaled,
        };
        // One input: the same view is the cache key twice.
        let bind_group = self.bind_groups.get_or_insert_with(io.input, io.input, || {
            ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("resolve"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(io.input) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            })
        });
        let pipeline = self.pipelines.entry((mode, io.output_format)).or_insert_with(|| {
            build_pipeline(ctx.device, self.cache.as_ref(), &self.shader, &self.pipeline_layout, mode, io.output_format)
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("resolve"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: io.output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
