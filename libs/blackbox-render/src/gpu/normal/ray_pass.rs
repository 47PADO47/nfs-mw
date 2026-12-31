//! RT resources are shared once by the wet-road redraw, never by ordinary materials.
use super::super::pipelines::BLEND_ORDER;
use super::*;

pub(super) struct RayPass {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    guided: bool,
    pub enabled: bool,
    /// The ray scene and the uniforms, `SCENE_GROUP` and `UNIFORM_GROUP`.
    pub groups: Option<[wgpu::BindGroup; 2]>,
    /// By target format and whether hits are lit by path tracing.
    pipelines: HashMap<(wgpu::TextureFormat, bool), Variants>,
    /// Which of the two the frame draws with.
    pub paths: bool,
}
impl RayPass {
    pub fn new(
        device: &wgpu::Device,
        materials: &wgpu::BindGroupLayout,
        shadows: &wgpu::BindGroupLayout,
        instances: Option<&wgpu::BindGroupLayout>,
    ) -> Option<Self> {
        if !device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {
            return None;
        }
        let [scene, uniforms] = super::super::ray_reflections::reflection_layouts(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("wet-road RT pipeline"),
            bind_group_layouts: &[Some(&scene), Some(materials), Some(shadows), instances, Some(&uniforms)],
            immediate_size: 0,
        });
        let guide =
            super::super::ray_reflections::guide_source(device, include_str!("../../shaders/ray_guide_road.wgsl"));
        let shader = crate::gpu::ray_shader::module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("wet-road RT shader"),
                source: wgpu::ShaderSource::Wgsl(
                    format!(
                        "enable wgpu_ray_query, wgpu_binding_array;\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
                        super::super::ray_reflections::with_uniform_group(&instance_view::instance_source(
                            include_str!("../../shaders/normal.wgsl"),
                            instances.map(|_| 3)
                        )),
                        crate::shadow_receiver_source("2"),
                        include_str!("../../shaders/light_cache_key.wgsl"),
                        include_str!("../../shaders/rt_local_lights.wgsl"),
                        include_str!("../../shaders/ray_reflection.wgsl"),
                        include_str!("../../shaders/ray_paths.wgsl"),
                        include_str!("../../shaders/ray_road.wgsl"),
                        include_str!("../../shaders/road_probe.wgsl"),
                        include_str!("../../shaders/road_surface.wgsl"),
                        include_str!("../../shaders/wet_ground.wgsl"),
                        include_str!("../../shaders/road_variation.wgsl"),
                        crate::texture_variation_source(2, crate::LAYER_BINDING),
                        include_str!("../../shaders/normal_maps.wgsl"),
                        blackbox_gpu_passes::WEATHER_FOG_WGSL,
                        guide.as_deref().unwrap_or_default()
                    )
                    .into(),
                ),
            },
        );
        let (guided, pipelines) = (guide.is_some(), HashMap::new());
        Some(Self { enabled: true, guided, shader, layout, groups: None, pipelines, paths: false })
    }
    /// The redraw's pipelines for this frame.
    pub fn table(&self, format: wgpu::TextureFormat) -> Option<&Variants> {
        self.pipelines.get(&(format, self.paths))
    }
    /// Build the redraw's pipelines, once there is a ray scene for it to read.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        builder: &mut Builder,
        store: bool,
        cache: Option<&wgpu::PipelineCache>,
    ) {
        if self.groups.is_none() {
            return;
        }
        // The redraw covers the first blend modes only.
        let redrawn = |slot| slot % BLEND_ORDER.len() < water::REDRAWN_MODES;
        let rays = pipeline::Rays { guided: self.guided, paths: self.paths };
        self.pipelines.entry((format, self.paths)).or_insert_with(|| {
            let (shader, layout) = (self.shader.clone(), self.layout.clone());
            let (device, cache) = (device.clone(), cache.cloned());
            builder.table((Kind::Normal, When::Now), (SLOTS, redrawn), move |slot| {
                let key = variants::key(slot);
                pipeline::create(&device, &shader, &layout, format, key, true, store, false, Some(rays), cache.as_ref())
            })
        });
    }
}
