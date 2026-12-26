//! Shared RT scene bound once per car pass, never per material.
use super::*;
use crate::gpu::{
    cull::{FACES, Face},
    instances::INSTANCE_LAYOUT,
    parallel,
    pipelines::{BLEND_ORDER, VERTEX_ATTRIBUTES},
    resources::DEPTH_FORMAT,
    targets::write_mask,
};
use blackbox_gfx::{BlendMode, FrameParams, Vertex};
use std::collections::HashMap;

pub(in crate::gpu) struct RayPass {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    groups: [wgpu::BindGroup; 2],
    pipelines: HashMap<(wgpu::TextureFormat, u8, Face), wgpu::RenderPipeline>,
}
impl RayPass {
    fn new(
        device: &wgpu::Device,
        shared: &crate::gpu::resources::Shared,
        layouts: &Layouts,
        groups: &[wgpu::BindGroup; 2],
    ) -> Self {
        let [scene, uniforms] = crate::gpu::ray_reflections::layouts(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("car RT pipeline"),
            bind_group_layouts: &[
                Some(&scene),
                Some(&shared.bindings.texture_layout),
                Some(&layouts.scene),
                Some(&layouts.material),
                Some(&uniforms),
            ],
            immediate_size: 0,
        });
        let source = crate::gpu::ray_reflections::with_uniform_group(super::RAY_SHADER);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("car RT shader"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "enable wgpu_ray_query, wgpu_binding_array;\n{}\n{}\n{}\n{}",
                    source,
                    blackbox_gpu_passes::WEATHER_FOG_WGSL,
                    crate::shadow_receiver_source("3"),
                    include_str!("../../shaders/ray_reflection.wgsl")
                )
                .into(),
            ),
        });
        Self { shader, layout, groups: groups.clone(), pipelines: HashMap::new() }
    }
    pub fn set_scene(&mut self, groups: &[wgpu::BindGroup; 2]) {
        self.groups = groups.clone();
    }
    /// Bind the ray scene, which no material changes.
    pub fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        let [scene, uniforms] = &self.groups;
        pass.set_bind_group(crate::gpu::ray_reflections::SCENE_GROUP, scene, &[]);
        pass.set_bind_group(crate::gpu::ray_reflections::UNIFORM_GROUP, uniforms, &[]);
    }
    /// Build what `format` lacks, on worker threads: a cold driver cache spends up to a second on each.
    fn prepare(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        let missing: Vec<(BlendMode, Face)> = BLEND_ORDER
            .into_iter()
            .flat_map(|mode| FACES.map(|face| (mode, face)))
            .filter(|&(mode, face)| !self.pipelines.contains_key(&(format, mode as u8, face)))
            .collect();
        let built = parallel::build(&missing, |&(mode, face)| self.make(device, format, mode, face));
        for ((mode, face), pipeline) in missing.into_iter().zip(built) {
            self.pipelines.insert((format, mode as u8, face), pipeline);
        }
    }
    fn make(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        mode: BlendMode,
        face: Face,
    ) -> wgpu::RenderPipeline {
        let (entry, blend, write) = match mode {
            BlendMode::Opaque => ("fs_opaque", None, true),
            BlendMode::AlphaTest => ("fs_alpha_test", None, true),
            BlendMode::AlphaBlend | BlendMode::AlphaOverlay => {
                ("fs_blend", Some(wgpu::BlendState::ALPHA_BLENDING), false)
            }
            BlendMode::Subtractive => ("fs_blend", Some(crate::gpu::pipelines::SUBTRACTIVE), false),
            BlendMode::Additive => (
                "fs_blend",
                Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::SrcAlpha,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent::OVER,
                }),
                false,
            ),
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("car RT material"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &VERTEX_ATTRIBUTES,
                    }),
                    Some(INSTANCE_LAYOUT),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: write_mask(format) })],
            }),
            primitive: wgpu::PrimitiveState { cull_mode: face.cull_mode(), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(write),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    }
    pub fn get(&self, format: wgpu::TextureFormat, mode: BlendMode, face: Face) -> Option<&wgpu::RenderPipeline> {
        self.pipelines.get(&(format, mode as u8, face))
    }
}
impl Renderer {
    pub(in crate::gpu) fn ray_cars_active(&self, frame: &FrameParams) -> bool {
        self.experiments.ray_car_reflections
            && self.ray_reflections.is_some()
            && self.glossy.is_some()
            && self.screen_lighting_active(frame)
    }
    pub(in crate::gpu) fn prepare_ray_cars(&mut self, format: wgpu::TextureFormat) {
        let Some(rt) = &self.ray_reflections else { return };
        let Some(glossy) = &mut self.glossy else { return };
        let ray =
            glossy.ray.get_or_insert_with(|| RayPass::new(&self.device, &self.shared, &glossy.layouts, &rt.groups));
        ray.prepare(&self.device, format);
    }
}
