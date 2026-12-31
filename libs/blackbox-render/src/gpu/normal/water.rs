//! Current-frame road reflection snapshot and selective receiver redraw.
use super::*;
use crate::gpu::{
    glossy::{screen::Screen, screen_draw::resume},
    pipelines::BLEND_ORDER,
    ray_reflections,
};

/// The blend modes of the pooled-road redraw: the first of `BLEND_ORDER`, opaque and alpha-tested.
pub(super) const REDRAWN_MODES: usize = 2;

pub(super) struct Water {
    pub screen: Screen,
    pub disabled: wgpu::Buffer,
    pub environment: wgpu::TextureView,
    pub filtered_environment: wgpu::TextureView,
    pub base_environment: wgpu::TextureView,
    pub probe_depth: wgpu::TextureView,
    pub base_probe_depth: wgpu::TextureView,
    pub probe_origin: wgpu::Buffer,
    pub sky: wgpu::Buffer,
    pub sampler: wgpu::Sampler,
}
impl Water {
    pub fn new(device: &wgpu::Device) -> Self {
        let environment = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("absent road environment"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 6 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::Cube),
                ..Default::default()
            });
        let disabled = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("base road pass: rays disabled"),
            contents: bytemuck::cast_slice(&[0.0f32; 4]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let probe_depth = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("absent road probe depth"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 6 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
        Self {
            screen: Screen::new(device),
            disabled: disabled.clone(),
            base_environment: environment.clone(),
            filtered_environment: environment.clone(),
            environment,
            base_probe_depth: probe_depth.clone(),
            probe_depth,
            probe_origin: disabled.clone(),
            sky: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("absent road background colours"),
                contents: bytemuck::cast_slice(&[0.0_f32; 24]),
                usage: wgpu::BufferUsages::UNIFORM,
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("road reflection clamp"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
        }
    }
}
impl Normal {
    /// Only this path can leave the unpooled film to the base draw. In particular a request
    /// for RT on a device without a bound RT pipeline still needs the screen-space redraw.
    pub(super) fn pooled_rays(&self, options: &blackbox_gfx::RenderExperiments) -> bool {
        options.puddle_ripples && options.ray_road_reflections && self.ray.as_ref().is_some_and(|r| r.groups.is_some())
    }

    pub(super) fn rebind_water(&mut self, device: &wgpu::Device) {
        for m in self.materials.iter_mut() {
            m.bind_group = material_group(
                device,
                &self.material_layout,
                &self.sampler,
                &self.lighting,
                &m.views,
                &m.offset,
                &self.water,
                false,
            );
            m.water_group = None;
        }
    }
}
impl Renderer {
    /// Whether the rays of the wet road scatter with its roughness, which only Ray Reconstruction can resolve.
    fn film_rays(&self, frame: &FrameParams) -> bool {
        let parts = self.experiments.ray_parts;
        parts.road
            && parts.distance
            && self.reconstructing(frame)
            && self.device.features().contains(ray_reflections::GUIDE_FEATURE)
    }
    pub(in crate::gpu) fn road_reflections_active(&self, frame: &FrameParams, capture: bool) -> bool {
        let Some(normal) = &self.normal else { return false };
        if capture || !self.experiments.original_world_materials || !self.experiments.enhanced_wet_surfaces {
            return false;
        }
        if self.surface_water.dampness <= 0.0 || frame.surface_light.is_none_or(|l| l.reflection_scale <= 0.0) {
            return false;
        }
        // Between rain starting and the first pools, and after they drain, no pixel can take
        // a geometry reflection. Leave the film on the road and avoid a full-frame snapshot.
        if normal.pooled_rays(&self.experiments)
            && !self.film_rays(frame)
            && self.surface_water.puddle_threshold(self.experiments.puddle_coverage).is_none()
        {
            return false;
        }
        self.screen_lighting_active(frame)
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::gpu) fn encode_material_reflections(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &FrameParams,
        _instances: &[blackbox_gfx::Instance],
        (cars, capture): (bool, bool),
    ) {
        if cars {
            self.encode_screen_glossy(encoder, target, depth, frame);
        }
        self.encode_road_reflections(encoder, target, depth, frame, capture);
    }
    pub(in crate::gpu) fn encode_road_reflections(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &FrameParams,
        capture: bool,
    ) {
        if !self.road_reflections_active(frame, capture) {
            return;
        }
        let blackbox_gfx::Projection::PerspectiveInfiniteReverse { near, .. } = frame.projection else { return };
        let Some(normal) = &mut self.normal else { return };
        // The draw list sorts the projected-reading draws into their own lists at its next build; until it has, the
        // pass walks the full normal lists below.
        let projected = normal.materials.iter_indexed().filter(|(_, m)| m.uses_projected).map(|(slot, _)| slot);
        self.draw_list.set_projected(projected);
        if let Some(ray) = &mut normal.ray {
            ray.enabled = self.experiments.ray_road_reflections;
        }
        if let Some(timing) = &mut self.timing {
            timing.open(encoder, super::super::timing::pair::ROAD);
        }
        let ray = normal.ray.as_ref().filter(|r| r.enabled && r.groups.is_some());
        if ray.is_none() || self.experiments.ray_road_screen_reuse > 0.0 {
            let previous = normal.water.screen.color.clone();
            normal.water.screen.capture(&self.device, encoder, target, depth);
            if normal.water.screen.color != previous {
                normal.rebind_water(&self.device);
            }
        }
        // The base draw binds the static environment, never the cube being captured.
        normal.water.screen.enable(
            &self.queue,
            [1.0, near, self.experiments.road_reflection_range, self.experiments.road_reflection_fade],
        );
        for m in normal.materials.iter_mut().filter(|m| m.uses_projected && m.water_group.is_none()) {
            m.water_group = Some(material_group(
                &self.device,
                &normal.material_layout,
                &normal.sampler,
                &normal.lighting,
                &m.views,
                &m.offset,
                &normal.water,
                true,
            ));
        }
        let format = target.texture().format();
        let store = self.draw_list.store.bind_group();
        let mut pass = resume(encoder, target, depth);
        match normal.ray.as_ref().filter(|ray| ray.enabled).and_then(|ray| ray.groups.as_ref()) {
            Some([scene, uniforms]) => {
                pass.set_bind_group(ray_reflections::SCENE_GROUP, scene, &[]);
                pass.set_bind_group(ray_reflections::UNIFORM_GROUP, uniforms, &[]);
            }
            None => pass.set_bind_group(0, &self.shared.bindings.globals_bind_group, &[]),
        }
        // Scenery reads u32 slots after the glossy matrix prefix, exactly as the base draw does.
        pass.set_vertex_buffer(1, self.instances.buffer.slice(self.draw_list.store.main_offset()..));
        for (index, mode) in BLEND_ORDER.into_iter().take(REDRAWN_MODES).enumerate() {
            let list = self.draw_list.water(index).unwrap_or_else(|| self.draw_list.normal(index));
            normal.draw(
                &mut pass,
                format,
                (mode, frame.mirrored_view(), true),
                &self.meshes,
                list,
                &self.shared.shadows.fallback,
                store,
            );
        }
        drop(pass);
        if let Some(timing) = &mut self.timing {
            timing.close(encoder, super::super::timing::pair::ROAD);
        }
    }
}
