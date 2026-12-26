//! Fireballs are not blended into the picture one by one: the thin edge of one stream would dim the bright core of its
//! neighbour and leave an outline between them. All of them first add up in a picture of their own, which is then
//! toned, refracted and laid over the scene once.
use std::collections::HashMap;

use crate::world::{is_srgb, write_mask};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(super) struct Gather {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    /// Adds one fireball to the picture.
    pub add: wgpu::RenderPipeline,
    /// Lays the picture over the scene, by the format of the scene.
    lay: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    fire: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}

const ADD: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One,
    dst_factor: wgpu::BlendFactor::One,
    operation: wgpu::BlendOperation::Add,
};

/// What is seen through two layers of gas is seen through both.
const COVER: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One,
    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
    operation: wgpu::BlendOperation::Add,
};

impl Gather {
    pub fn new(
        device: &wgpu::Device,
        globals: &wgpu::BindGroupLayout,
        view: &wgpu::BindGroupLayout,
        add: wgpu::RenderPipeline,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gathered fire"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("gathered fire"),
            bind_group_layouts: &[Some(globals), Some(&layout), Some(view)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gathered fire"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/fire_blend.wgsl").into()),
        });
        Self { layout, pipeline_layout, shader, add, lay: HashMap::new(), fire: None }
    }

    /// The target and blending of the pipeline that adds a fireball.
    pub fn target() -> wgpu::ColorTargetState {
        wgpu::ColorTargetState {
            format: FORMAT,
            blend: Some(wgpu::BlendState { color: ADD, alpha: COVER }),
            write_mask: wgpu::ColorWrites::ALL,
        }
    }

    pub fn use_format(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        cache: Option<&wgpu::PipelineCache>,
    ) {
        if self.lay.contains_key(&format) {
            return;
        }
        let pipeline = crate::compile::render(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("gathered fire"),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(match is_srgb(format) {
                        true => "fs_main_srgb",
                        false => "fs_main",
                    }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(super::OVER),
                        write_mask: write_mask(format),
                    })],
                }),
                multiview_mask: None,
                cache,
            },
        );
        self.lay.insert(format, pipeline);
    }

    /// The cleared picture for `region`, to add fireballs to. It is kept across frames and only grows.
    pub fn begin<'e>(
        &mut self,
        device: &wgpu::Device,
        encoder: &'e mut wgpu::CommandEncoder,
        [_, _, width, height]: [u32; 4],
    ) -> wgpu::RenderPass<'e> {
        let old = self.fire.as_ref().map(|(view, _)| view.texture().size());
        if old.is_none_or(|size| size.width < width || size.height < height) {
            let size = super::backdrop::grown(device, old, width, height);
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("gathered fire"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("gathered fire"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
            });
            self.fire = Some((view, group));
        }
        let view = self.fire.as_ref().map(|(view, _)| view);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("gather fire"),
            color_attachments: &[view.map(|view| wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
        pass.set_scissor_rect(0, 0, width, height);
        pass
    }

    /// Lays the picture over the scene. The caller has bound the globals and the view.
    pub fn end(&self, pass: &mut wgpu::RenderPass<'_>, format: wgpu::TextureFormat, [x, y, width, height]: [u32; 4]) {
        let (Some((_, group)), Some(pipeline)) = (&self.fire, self.lay.get(&format)) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, group, &[]);
        pass.set_scissor_rect(x, y, width, height);
        pass.draw(0..3, 0..1);
    }
}
