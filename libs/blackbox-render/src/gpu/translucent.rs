//! One translucent assembly over the resolved image. A private depth/stencil buffer
//! selects the front skin and blends it exactly once, including at overlapping seams.
use blackbox_gfx::{BlendMode, FrameParams, Instance, Shading};
use wgpu::util::DeviceExt;

use super::{Renderer, targets::SceneTargets};

#[derive(Default)]
pub(super) struct Layer {
    parts: Vec<Instance>,
    opacity: f32,
    pass: Option<Box<Pass>>,
}

impl Layer {
    pub fn set(&mut self, instances: &[Instance], opacity: f32) {
        self.parts.clear();
        self.parts.extend_from_slice(instances);
        self.opacity = opacity.clamp(0.0, 1.0);
        if instances.is_empty() {
            self.pass = None;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty() || self.opacity <= 0.0
    }
}

struct Pass {
    size: (u32, u32),
    format: wgpu::TextureFormat,
    depth: wgpu::TextureView,
    layout: wgpu::BindGroupLayout,
    pipelines: [wgpu::RenderPipeline; 2],
}

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;

impl Pass {
    fn new(renderer: &Renderer, format: wgpu::TextureFormat, size: (u32, u32)) -> Self {
        let device = &renderer.device;
        let depth = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("translucent model depth"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("translucent view"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("translucent model"),
            bind_group_layouts: &[Some(&layout), Some(&renderer.shared.bindings.texture_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("translucent model"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/translucent.wgsl").into()),
        });
        let pipelines = [true,false].map(|prepass| {
            let face = wgpu::StencilFaceState {
                compare:wgpu::CompareFunction::Equal, pass_op:wgpu::StencilOperation::IncrementClamp,
                ..Default::default()
            };
            let stencil = match prepass {
                true => Default::default(),
                false => wgpu::StencilState {front:face,back:face,read_mask:255,write_mask:255},
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label:Some("translucent model"),layout:Some(&pipeline),
                vertex:wgpu::VertexState {module:&shader,entry_point:Some("vertex"),compilation_options:Default::default(),
                    buffers:&[Some(wgpu::VertexBufferLayout {
                        array_stride:std::mem::size_of::<blackbox_gfx::Vertex>() as u64,
                        step_mode:wgpu::VertexStepMode::Vertex, attributes:&super::pipelines::VERTEX_ATTRIBUTES,
                    }),Some(wgpu::VertexBufferLayout {
                        array_stride:80,step_mode:wgpu::VertexStepMode::Instance,
                        attributes:&wgpu::vertex_attr_array![4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4,8=>Float32x4],
                    })]},
                primitive:Default::default(),
                depth_stencil:Some(wgpu::DepthStencilState {
                    format:DEPTH, depth_write_enabled:Some(prepass),
                    depth_compare:Some(if prepass {wgpu::CompareFunction::Greater} else {wgpu::CompareFunction::Equal}),
                    stencil,bias:Default::default(),
                }),
                multisample:Default::default(),
                fragment:Some(wgpu::FragmentState {
                    module:&shader,entry_point:Some("surface"),compilation_options:Default::default(),
                    targets:&[Some(wgpu::ColorTargetState {format,blend:Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask:if prepass {wgpu::ColorWrites::empty()} else {wgpu::ColorWrites::COLOR}})],
                }), multiview_mask:None,cache:renderer.pipeline_cache.as_ref(),
            })
        });
        Self { size, format, depth, layout, pipelines }
    }
}

impl Renderer {
    pub(super) fn encode_translucent(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &FrameParams,
        scene: Option<&SceneTargets>,
        output: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let format = output.texture().format();
        if self.translucent.pass.as_ref().is_none_or(|p| p.size != size || p.format != format) {
            self.translucent.pass = Some(Box::new(Pass::new(self, format, size)));
        }
        let Some(layer) = &self.translucent.pass else { return };
        let scene = scene.unwrap_or(&self.targets);
        let mut view = (frame.projection.matrix() * frame.view).to_cols_array().to_vec();
        view.extend(frame.camera_position.to_array());
        view.extend([
            self.translucent.opacity,
            scene.size().0 as f32 / size.0 as f32,
            scene.size().1 as f32 / size.1 as f32,
            0.,
            0.,
        ]);
        let uniform = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("translucent view"),
            contents: bytemuck::cast_slice(&view),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let globals = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("translucent view"),
            layout: &layer.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(scene.depth_view()) },
            ],
        });
        let mut data = Vec::new();
        let mut draws = Vec::new();
        for part in &self.translucent.parts {
            let Some(mesh) = self.meshes.get(part.mesh.raw()) else { continue };
            for draw in &mesh.draws {
                let slot = draw.texture.map_or(0, |t| self.redirects.resolve(t.raw()));
                let Some(texture) = self.textures.get(slot).or_else(|| self.textures.get(0)) else { continue };
                let mut tint = match draw.shading {
                    Shading::Glossy(h) => self.glossy.as_ref().and_then(|g| g.diffuse(h)).unwrap_or([1.; 4]),
                    _ => [1.; 4],
                };
                tint[3] = match draw.blend {
                    BlendMode::AlphaTest => 0.5,
                    BlendMode::AlphaBlend | BlendMode::AlphaOverlay => 0.05,
                    _ => 0.,
                };
                data.extend(part.transform.to_cols_array());
                data.extend(tint);
                draws.push((mesh, texture, draw));
            }
        }
        if draws.is_empty() {
            return;
        }
        let parts = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("translucent parts"),
            contents: bytemuck::cast_slice(&data),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("translucent model"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &layer.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.), store: wgpu::StoreOp::Discard }),
                stencil_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0), store: wgpu::StoreOp::Discard }),
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &globals, &[]);
        pass.set_vertex_buffer(1, parts.slice(..));
        for pipeline in &layer.pipelines {
            pass.set_pipeline(pipeline);
            for (index, &(mesh, texture, draw)) in draws.iter().enumerate() {
                let i = index as u32;
                pass.set_bind_group(1, texture, &[]);
                pass.set_vertex_buffer(0, mesh.geometry.vertices());
                pass.set_index_buffer(mesh.geometry.indices(), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(draw.first_index..draw.first_index + draw.index_count, draw.base_vertex, i..i + 1);
            }
        }
    }
}
