//! Shared RT scene bound once per car pass, never per material.
use super::*;
use crate::gpu::{
    cull::Face,
    instances::INSTANCE_LAYOUT,
    pipelines::VERTEX_ATTRIBUTES,
    resources::DEPTH_FORMAT,
    targets::write_mask,
    variants::{self, Builder, Kind, SLOTS, Variants, When},
};
use blackbox_gfx::{BlendMode, FrameParams, Vertex};
use std::collections::HashMap;

pub(in crate::gpu) struct RayPass {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    guided: bool,
    groups: [wgpu::BindGroup; 2],
    /// By target format and whether hits are lit by path tracing.
    pipelines: HashMap<(wgpu::TextureFormat, bool), Variants>,
    /// Which of the two the frame draws with.
    paths: bool,
}
impl RayPass {
    fn new(
        device: &wgpu::Device,
        shared: &crate::gpu::resources::Shared,
        layouts: &Layouts,
        groups: &[wgpu::BindGroup; 2],
    ) -> Self {
        let [scene, uniforms] = crate::gpu::ray_reflections::reflection_layouts(device);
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
        let guide = crate::gpu::ray_reflections::guide_source(device, include_str!("../../shaders/ray_guide_car.wgsl"));
        let shader = crate::gpu::ray_shader::module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("car RT shader"),
                source: wgpu::ShaderSource::Wgsl(
                    format!(
                        "enable wgpu_ray_query, wgpu_binding_array;\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
                        source,
                        blackbox_gpu_passes::WEATHER_FOG_WGSL,
                        crate::shadow_receiver_source("3"),
                        include_str!("../../shaders/light_cache_key.wgsl"),
                        include_str!("../../shaders/rt_local_lights.wgsl"),
                        include_str!("../../shaders/ray_reflection.wgsl"),
                        include_str!("../../shaders/ray_paths.wgsl"),
                        guide.as_deref().unwrap_or_default()
                    )
                    .into(),
                ),
            },
        );
        Self {
            shader,
            layout,
            guided: guide.is_some(),
            groups: groups.clone(),
            pipelines: HashMap::new(),
            paths: false,
        }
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
    /// The table of `format`, which `builder` fills, for this frame's kind of light.
    fn prepare(
        &mut self,
        device: &wgpu::Device,
        (format, paths): (wgpu::TextureFormat, bool),
        builder: &mut Builder,
        cache: Option<&wgpu::PipelineCache>,
    ) {
        self.paths = paths;
        self.pipelines.entry((format, paths)).or_insert_with(|| {
            let (shader, layout) = (self.shader.clone(), self.layout.clone());
            let (device, cache, guided) = (device.clone(), cache.cloned(), self.guided);
            builder.table((Kind::Glossy, When::Now), (SLOTS, variants::used_slot), move |slot| {
                make(&device, (&shader, &layout), (format, paths), (variants::key(slot), guided), cache.as_ref())
            })
        });
    }
    pub fn get(&self, format: wgpu::TextureFormat, mode: BlendMode, face: Face) -> Option<&wgpu::RenderPipeline> {
        Some(self.pipelines.get(&(format, self.paths))?.get(variants::slot(mode, face)))
    }
}
fn make(
    device: &wgpu::Device,
    (shader, layout): (&wgpu::ShaderModule, &wgpu::PipelineLayout),
    (format, paths): (wgpu::TextureFormat, bool),
    ((mode, face), guided): ((BlendMode, Face), bool),
    cache: Option<&wgpu::PipelineCache>,
) -> wgpu::RenderPipeline {
    let (entry, blend, write) = match mode {
        BlendMode::Opaque if guided => ("fs_opaque_guided", None, true),
        BlendMode::Opaque => ("fs_opaque", None, true),
        BlendMode::AlphaTest => ("fs_alpha_test", None, true),
        BlendMode::AlphaBlend | BlendMode::AlphaOverlay => ("fs_blend", Some(wgpu::BlendState::ALPHA_BLENDING), false),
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
    let constants = [("PATHS", f64::from(u8::from(paths)))];
    blackbox_gpu_passes::compile::render(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("car RT material"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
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
                module: shader,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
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
            cache,
        },
    )
}
impl Renderer {
    pub(in crate::gpu) fn ray_cars_active(&self, frame: &FrameParams) -> bool {
        self.experiments.ray_car_reflections
            && self.ray_reflections.is_some()
            && self.glossy.is_some()
            && self.screen_lighting_active(frame)
    }
    pub(in crate::gpu) fn prepare_ray_cars(&mut self, format: wgpu::TextureFormat, paths: bool) {
        let Some(rt) = &self.ray_reflections else { return };
        let Some(glossy) = &mut self.glossy else { return };
        let ray = glossy
            .ray
            .get_or_insert_with(|| RayPass::new(&self.device, &self.shared, &glossy.layouts, &rt.reflection_groups));
        ray.prepare(&self.device, (format, paths), &mut self.builder, self.pipeline_cache.as_ref());
    }
}
