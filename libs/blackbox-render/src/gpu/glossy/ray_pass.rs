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
    scene_layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    detail: wgpu::BindGroup,
    pipelines: HashMap<(wgpu::TextureFormat, u8, Face), wgpu::RenderPipeline>,
}
impl RayPass {
    fn new(
        device: &wgpu::Device,
        shared: &crate::gpu::resources::Shared,
        layouts: &Layouts,
        bindings: &crate::gpu::ray_reflections::Bindings,
    ) -> Self {
        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("car RT scene"),
            entries: &crate::gpu::ray_reflections::layout_entries(),
        });
        let group = Self::group(device, &scene_layout, bindings, &shared.bindings.globals);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("car RT pipeline"),
            bind_group_layouts: &[
                Some(&crate::gpu::ray_reflections::detail_layout(device)),
                Some(&shared.bindings.texture_layout),
                Some(&layouts.scene),
                Some(&layouts.material),
                Some(&scene_layout),
            ],
            immediate_size: 0,
        });
        let source = crate::gpu::ray_reflections::with_scene_group(super::RAY_SHADER);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("car RT shader"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "enable wgpu_ray_query, wgpu_binding_array;\n{}\n{}\n{}",
                    source,
                    crate::shadow_receiver_source("3"),
                    include_str!("../../shaders/ray_reflection.wgsl")
                )
                .into(),
            ),
        });
        Self { shader, layout, scene_layout, group, detail: bindings.detail.clone(), pipelines: HashMap::new() }
    }
    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        bindings: &crate::gpu::ray_reflections::Bindings,
        globals: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shared car RT scene"),
            layout,
            entries: &bindings.entries(globals),
        })
    }
    pub fn set_scene(
        &mut self,
        device: &wgpu::Device,
        bindings: &crate::gpu::ray_reflections::Bindings,
        globals: &wgpu::Buffer,
    ) {
        self.group = Self::group(device, &self.scene_layout, bindings, globals);
        self.detail = bindings.detail.clone();
    }
    /// Bind the ray scene, which no material changes.
    pub fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(crate::gpu::ray_reflections::DETAIL_GROUP, &self.detail, &[]);
        pass.set_bind_group(crate::gpu::ray_reflections::SCENE_GROUP, &self.group, &[]);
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
            glossy.ray.get_or_insert_with(|| RayPass::new(&self.device, &self.shared, &glossy.layouts, &rt.bindings));
        ray.prepare(&self.device, format);
    }
}
