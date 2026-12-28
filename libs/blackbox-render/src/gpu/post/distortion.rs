//! Sparse displacement quads on the completed scene, before display mapping and UI.
use super::{Extent, PassContext, PassIo, PostChain, PostPass, resolve::Resolve};
use blackbox_gfx::DistortionRegion;
use blackbox_gpu_passes::BindCache;
use std::collections::HashMap;

pub(super) const NAME: &str = "screen displacement";
/// Numbers in a vertex.
const FLOATS: usize = 13;
struct DistortionPass {
    copy: Resolve,
    view: Option<wgpu::TextureView>,
    vertices: Vec<[f32; FLOATS]>,
    buffer: wgpu::Buffer,
    capacity: usize,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    shader: wgpu::ShaderModule,
    pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    groups: BindCache<wgpu::TextureView, wgpu::BindGroup>,
    cache: Option<wgpu::PipelineCache>,
}
fn buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(NAME),
        size: (capacity * FLOATS * 4) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
impl DistortionPass {
    fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>) -> Self {
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(NAME),
            entries: &[
                texture(0),
                texture(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(NAME),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some(NAME),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(NAME),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/screen_distortion.wgsl").into()),
        });
        Self {
            copy: Resolve::new(device, cache),
            view: None,
            vertices: Vec::new(),
            buffer: buffer(device, 128),
            capacity: 128,
            layout,
            pipeline_layout,
            sampler,
            shader,
            pipelines: HashMap::new(),
            groups: BindCache::default(),
            cache: cache.cloned(),
        }
    }
}
impl PostPass for DistortionPass {
    fn name(&self) -> &'static str {
        NAME
    }
    fn extent(&self) -> Extent {
        Extent::Output
    }
    fn active(&self) -> bool {
        !self.vertices.is_empty()
    }
    fn set_distortion(&mut self, view: Option<&wgpu::TextureView>, regions: &[DistortionRegion]) {
        self.vertices.clear();
        self.view = view.cloned();
        if self.view.is_none() {
            return;
        }
        for region in regions {
            let [x, y, w, h] = region.rect;
            if ![x, y, w, h, region.opacity, region.brightness].iter().all(|v| v.is_finite())
                || w <= 0.0
                || h <= 0.0
                || !region.sample_transform.iter().all(|v| v.is_finite())
                || !region.uv_rect.iter().all(|v| v.is_finite())
            {
                continue;
            }
            let [a, b, c, d] = region.sample_transform;
            let [ux, uy, uw, uh] = region.uv_rect;
            // A stretch of zero is no water: it is never below one.
            let water = region.water.map_or([0.0; 3], |drop| [drop.shape, drop.stretch.max(1.0), drop.angle]);
            for [u, v] in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
                self.vertices.push([
                    (x + w * u) * 2.0 - 1.0,
                    1.0 - (y + h * v) * 2.0,
                    ux + uw * u,
                    uy + uh * v,
                    a,
                    b,
                    c,
                    d,
                    region.opacity,
                    region.brightness,
                    water[0],
                    water[1],
                    water[2],
                ]);
            }
        }
    }
    fn warm_distortion(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        self.pipelines.entry(format).or_insert_with(|| {
            blackbox_gpu_passes::compile::render(device, &wgpu::RenderPipelineDescriptor {
                label: Some(NAME),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: (FLOATS * 4) as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Float32x4,3=>Float32x2,4=>Float32x3],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: self.cache.as_ref(),
            })
        });
    }
    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        self.copy.encode(ctx, io, encoder);
        if self.vertices.is_empty() {
            return;
        }
        self.warm_distortion(ctx.device, io.output_format);
        if self.vertices.len() > self.capacity {
            self.capacity = self.vertices.len().next_power_of_two();
            self.buffer = buffer(ctx.device, self.capacity);
        }
        ctx.queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.vertices));
        let Some(view) = self.view.as_ref() else { return };
        let pipeline = &self.pipelines[&io.output_format];
        let group = self.groups.get_or_insert_with(io.input, view, || {
            ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(NAME),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(io.input) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            })
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(NAME),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: io.output,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..self.vertices.len() as u32, 0..1);
    }
}
impl PostChain {
    /// A drop can arrive after a long dry spell. Build its pipeline without a drop texture or a draw.
    /// The pass can write directly to the output, or to a scratch image before film or display mapping.
    pub(in crate::gpu) fn warm_distortion(&mut self, device: &wgpu::Device, formats: &[wgpu::TextureFormat]) {
        // Inserting even an inactive pass changes the chain signature and the lifetime of its
        // scratch images. Keep the pass apart until the first real droplet needs it.
        let pass = match self.passes.iter_mut().find(|pass| pass.name() == NAME) {
            Some(pass) => pass,
            None => self
                .dormant_distortion
                .get_or_insert_with(|| Box::new(DistortionPass::new(device, self.cache.as_ref()))),
        };
        for &format in formats {
            pass.warm_distortion(device, format);
        }
    }

    pub(in crate::gpu) fn set_distortion(
        &mut self,
        device: &wgpu::Device,
        view: Option<&wgpu::TextureView>,
        regions: &[DistortionRegion],
    ) {
        // Once built the pass stays in the chain: with no regions it has no vertices and sits out of every frame's
        // plan (see `PostPass::active`), so droplets coming back do not rebuild its shader, layouts and pipelines.
        let Some(view) = view.filter(|_| !regions.is_empty()) else {
            for pass in self.passes.iter_mut().filter(|pass| pass.name() == NAME) {
                pass.set_distortion(None, &[]);
            }
            return;
        };
        if !self.has(NAME) {
            let pass = self.dormant_distortion.take().unwrap_or_else(|| {
                let _trace = blackbox_trace::scope("Renderer CPU: lens distortion pass created");
                Box::new(DistortionPass::new(device, self.cache.as_ref()))
            });
            self.insert(usize::MAX, pass);
        }
        for pass in self.passes.iter_mut().filter(|pass| pass.name() == NAME) {
            pass.set_distortion(Some(view), regions);
        }
    }
}
