//! Retained tangent-space scenery materials; per-frame light data is shared.

mod bindings;
mod detail;
pub(super) mod pipeline;
mod ray_pass;
#[cfg(test)]
mod reflect_tests;
#[cfg(test)]
mod road_probe_tests;
#[cfg(test)]
mod road_surface_tests;
#[cfg(test)]
mod surface_boundary_tests;
#[cfg(test)]
mod tests;
mod water;

use super::draw_list::{instance_store, instance_view};
use super::{Renderer, cull::Face, draw_list::LayerCmd, meshes::GpuMesh, pipelines::BLEND_ORDER, slots::Slots};
use bindings::material_group;
use blackbox_gfx::{BlendMode, FrameParams, NormalMaterialDesc, NormalMaterialHandle};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

/// Rows of the shared lighting uniform (`Light` in `normal.wgsl`).
const LIGHTING_ROWS: usize = 9;

/// The road surface rows of the lighting uniform (`road_surface.wgsl`): the detail (strength, zero when off;
/// repeats per metre; fade distance; on), the paint (on; retroreflection) and the variation (strength, zero when off;
/// 1 / scale; flags: 1 wheel paths, 2 paint wear, 4 stains, 8 leaves; on). The paint row's third value is the markers.
fn road_rows(options: &blackbox_gfx::RenderExperiments) -> [[f32; 4]; 3] {
    let detail = match options.road_detail && options.road_detail_strength > 0.0 {
        true => {
            [options.road_detail_strength, 1.0 / options.road_detail_scale.max(0.01), options.road_detail_distance, 1.0]
        }
        false => [0.0; 4],
    };
    let paint = match options.road_paint {
        true => [1.0, options.road_paint_retroreflection, f32::from(u8::from(options.road_paint_markers)), 0.0],
        false => [0.0; 4],
    };
    let variation = match options.road_variation && options.road_variation_strength > 0.0 {
        true => [
            options.road_variation_strength,
            1.0 / options.road_variation_scale.max(1.0),
            f32::from(
                u8::from(options.road_variation_wheel_paths)
                    + 2 * u8::from(options.road_variation_paint)
                    + 4 * u8::from(options.road_variation_stains)
                    + 8 * u8::from(options.road_variation_leaves),
            ),
            1.0,
        ],
        false => [0.0; 4],
    };
    [detail, paint, variation]
}

struct Material {
    bind_group: wgpu::BindGroup,
    water_group: Option<wgpu::BindGroup>,
    model: blackbox_gfx::NormalModel,
    /// Diffuse, normal, specular, reflection and the road surface detail field.
    views: [wgpu::TextureView; 5],
    offset: wgpu::Buffer,
    uses_projected: bool,
    diffuse: blackbox_gfx::TextureHandle,
    hit_surface: NormalMaterialDesc,
}

pub(super) struct Normal {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    material_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    lighting: wgpu::Buffer,
    /// What `lighting` holds as of the last queued write, so views of one frame with the same data write it once.
    written_lighting: Option<[[f32; 4]; LIGHTING_ROWS]>,
    black_reflection: wgpu::TextureView,
    /// The road surface detail field every material binds (`detail.rs`); flat until one is given.
    detail: wgpu::TextureView,
    projected: Option<wgpu::TextureView>,
    materials: Slots<Material>,
    /// Per target format and whether the variant discards fragments behind the clip plane (`(format, clip)`).
    pipelines: HashMap<(wgpu::TextureFormat, bool), pipeline::FaceSets>,
    /// Pick and build the clip-plane variants (a planar-reflection capture); the main view leaves it off.
    clip: bool,
    /// Instances are read from the instance store, bound at group 3.
    store: bool,
    water: water::Water,
    ray: Option<ray_pass::RayPass>,
}

impl Normal {
    pub(super) fn set_ray_bindings(
        &mut self,
        device: &wgpu::Device,
        rt: super::ray_reflections::Bindings,
        globals: &wgpu::Buffer,
    ) {
        if let Some(ray) = &mut self.ray {
            ray.set_scene(device, &rt, globals);
        }
    }
    fn new(
        device: &wgpu::Device,
        globals: &wgpu::BindGroupLayout,
        shadows: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) -> Self {
        let material_layout = pipeline::material_layout(device);
        let store = instance_store::supported(device);
        let instances = store.then(|| instance_store::layout(device));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("normal scenery"),
            bind_group_layouts: &[Some(globals), Some(&material_layout), Some(shadows), instances.as_ref()]
                [..3 + usize::from(store)],
            immediate_size: 0,
        });
        let ray = ray_pass::RayPass::new(device, &material_layout, shadows, instances.as_ref());
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("normal scenery shader"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
                    instance_view::instance_source(include_str!("../../shaders/normal.wgsl"), store.then_some(3)),
                    crate::shadow_receiver_source("2"),
                    include_str!("../../shaders/road_reflection.wgsl"),
                    include_str!("../../shaders/road_probe.wgsl"),
                    include_str!("../../shaders/road_surface.wgsl"),
                    include_str!("../../shaders/road_variation.wgsl"),
                    crate::texture_variation_source(2, crate::LAYER_BINDING),
                    include_str!("../../shaders/normal_maps.wgsl")
                )
                .into(),
            ),
        });
        let sampler = sampler.clone();
        let lighting = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("normal scenery shared specular"),
            contents: bytemuck::cast_slice(&[[0.0_f32; 4]; LIGHTING_ROWS]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        // WebGPU initializes new textures to zero. Absence of a projected view adds no light.
        let black_reflection = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("absent projected reflection"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let detail = detail::flat(device);
        Self {
            shader,
            layout,
            material_layout,
            sampler,
            lighting,
            written_lighting: None,
            black_reflection,
            detail,
            projected: None,
            materials: Slots::new(),
            pipelines: HashMap::new(),
            clip: false,
            store,
            water: water::Water::new(device),
            ray,
        }
    }

    /// Pick (and from the next [`Self::prepare`] on, build) the variants that discard fragments behind the clip plane.
    pub(super) fn use_clip(&mut self, clip: bool) {
        self.clip = clip;
    }
    #[cfg(test)]
    pub(super) fn has_clip_variants(&self) -> bool {
        self.pipelines.keys().any(|&(_, clip)| clip)
    }

    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (format, culled, redrawn): (wgpu::TextureFormat, bool, bool),
        frame: &FrameParams,
        cache: Option<&wgpu::PipelineCache>,
        water: (blackbox_gfx::SurfaceWater, blackbox_gfx::RenderExperiments),
    ) {
        let (store, shader, layout, clip) = (self.store, &self.shader, &self.layout, self.clip);
        pipeline::fill_faces(self.pipelines.entry((format, clip)).or_default(), culled, &BLEND_ORDER, |mode, face| {
            pipeline::create(device, shader, layout, format, (mode, face), true, store, clip, cache)
        });
        if redrawn && let Some(ray) = &mut self.ray {
            ray.prepare(device, format, culled, store, cache);
        }
        let specular = frame
            .surface_light
            .map_or([0.0, 0.0, 0.0, 1.0], |l| [l.specular[0], l.specular[1], l.specular[2], l.specular_power]);
        let reflection = frame.surface_light.map_or(0.0, |l| l.reflection_scale);
        let highlight_scale = frame.surface_light.map_or(1.0, |l| l.reflective_specular_scale);
        let mut road = road_rows(&water.1);
        // A live probe means RT film uses the sky colours instead of projecting the car's
        // immediate surroundings onto the road. Static skies already bind the correct cube.
        road[1][3] = f32::from(self.pooled_rays(&water.1) && self.water.environment != self.water.base_environment);
        let lighting = [
            specular,
            [
                reflection,
                highlight_scale,
                u8::from(
                    water.1.enhanced_wet_surfaces
                        && matches!(frame.projection, blackbox_gfx::Projection::PerspectiveInfiniteReverse { .. }),
                ) as f32,
                u8::from(water.1.puddle_ripples) as f32,
            ],
            [water.0.dampness, water.0.pooling, water.0.time, water.0.rain],
            [
                // Wet mode 0 is off, 1 uses the uniform field, 2 adds strip drainage.
                match (water.1.enhanced_wet_surfaces, water.1.road_drainage) {
                    (false, _) => 0.0,
                    (true, false) => 1.0,
                    (true, true) => 2.0,
                },
                water.0.puddle_threshold(water.1.puddle_coverage).unwrap_or(-1.0),
                water.1.puddle_scale,
                water.1.water_ripples,
            ],
            // Parallax: depth in metres (0 off), most samples, fade distance (`normal.wgsl`).
            match water.1.parallax {
                true => [water.1.parallax_depth / 100.0, water.1.parallax_steps as f32, water.1.parallax_distance, 0.0],
                false => [0.0; 4],
            },
            [
                u8::from(water.1.world_specular && water.1.shadow_projection.is_none()) as f32,
                u8::from(water.1.world_specular_aa) as f32,
                water.1.wet_sheen,
                water.1.wet_light_strength,
            ],
            road[0],
            road[1],
            road[2],
        ];
        if self.written_lighting == Some(lighting) {
            return;
        }
        queue.write_buffer(&self.lighting, 0, bytemuck::cast_slice(&lighting));
        self.written_lighting = Some(lighting);
    }

    /// Draw the normal-map scenery of blend mode `mode`: `list` holds only those draws, in the order they were
    /// given. The material and the mesh's buffers are bound only when they change. `instances` is the instance
    /// store's bind group, when the renderer has one.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        format: wgpu::TextureFormat,
        (mode, mirrored_view, water_pass): (BlendMode, bool, bool),
        meshes: &'a Slots<GpuMesh>,
        list: &[LayerCmd],
        shadows: &'a wgpu::BindGroup,
        instances: Option<&wgpu::BindGroup>,
    ) {
        if list.is_empty() {
            return;
        }
        let pipelines = match (water_pass, &self.ray) {
            (true, Some(ray)) if ray.enabled && ray.group.is_some() => ray.pipelines.get(&format),
            _ => self.pipelines.get(&(format, self.clip)),
        };
        let Some(pipelines) = pipelines else { return };
        let index = BLEND_ORDER.iter().position(|m| *m == mode).expect("known blend mode");
        let Some(two_sided) = pipeline::pick(pipelines, index, Face::Both) else { return };
        pass.set_pipeline(two_sided);
        let mut bound_face = Face::Both;
        pass.set_bind_group(2, shadows, &[]);
        if let Some(instances) = instances.filter(|_| self.store) {
            pass.set_bind_group(3, instances, &[]);
        }
        let mut bound_mesh = None;
        let mut bound_material = None;
        for cmd in list {
            let Some(mesh) = meshes.get(cmd.mesh) else { continue };
            let Some(draw) = mesh.draws.get(cmd.draw as usize) else { continue };
            let blackbox_gfx::Shading::WorldNormal(handle) = draw.shading else { continue };
            let Some(material) = self.materials.get(handle.raw()) else { continue };
            if water_pass && !material.uses_projected {
                continue;
            }
            let Some(tangents) = &mesh.tangents else { continue };
            if bound_material != Some(handle.raw()) {
                pass.set_bind_group(
                    1,
                    match water_pass {
                        true => material.water_group.as_ref().unwrap_or(&material.bind_group),
                        false => &material.bind_group,
                    },
                    &[],
                );
                bound_material = Some(handle.raw());
            }
            let face = cmd.face.seen(mirrored_view);
            if face != bound_face
                && let Some(p) = pipeline::pick(pipelines, index, face)
            {
                pass.set_pipeline(p);
                bound_face = face;
            }
            if bound_mesh != Some(cmd.mesh) {
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_vertex_buffer(2, tangents.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
                bound_mesh = Some(cmd.mesh);
            }
            pass.draw_indexed(
                draw.first_index..draw.first_index + draw.index_count,
                draw.base_vertex,
                cmd.instances.0..cmd.instances.1,
            );
        }
    }

    pub(super) fn reflective_material(&self, handle: NormalMaterialHandle) -> bool {
        self.materials.get(handle.raw()).is_some_and(|m| m.model == blackbox_gfx::NormalModel::Reflective)
    }
}

impl Renderer {
    /// `redrawn`: the view's pooled roads are drawn again with ray-traced reflections, which only the main view does.
    pub(super) fn prepare_normal(
        &mut self,
        frame: &FrameParams,
        (format, culled, redrawn): (wgpu::TextureFormat, bool, bool),
    ) {
        if self.experiments.enhanced_wet_surfaces {
            self.ensure_glossy();
        }
        let environment = self.glossy.as_ref().map(|g| g.road_environment());
        let Some(normal) = &mut self.normal else { return };
        if let Some(([environment, base, filtered, depth], [origin, sky])) = environment {
            if normal.water.base_environment != base || normal.water.sky != sky {
                normal.water.base_environment = base;
                normal.water.sky = sky;
                normal.rebind_water(&self.device);
            }
            if normal.water.environment != environment
                || normal.water.filtered_environment != filtered
                || normal.water.probe_depth != depth
                || normal.water.probe_origin != origin
            {
                normal.water.environment = environment;
                normal.water.filtered_environment = filtered;
                normal.water.probe_depth = depth;
                normal.water.probe_origin = origin;
                for material in normal.materials.iter_mut() {
                    material.water_group = None;
                }
            }
        }
        normal.prepare(
            &self.device,
            &self.queue,
            (format, culled, redrawn),
            frame,
            self.pipeline_cache.as_ref(),
            (self.surface_water, self.experiments),
        );
    }

    pub(super) fn reflective_surface(&self, shading: blackbox_gfx::Shading) -> bool {
        if !self.experiments.original_world_materials {
            return false;
        }
        let blackbox_gfx::Shading::WorldNormal(handle) = shading else { return false };
        self.normal.as_ref().is_some_and(|normal| normal.reflective_material(handle))
    }

    pub fn create_normal_material(&mut self, desc: &NormalMaterialDesc) -> Option<NormalMaterialHandle> {
        let diffuse = self.texture_views.get(&desc.diffuse.raw())?;
        let normal_map = self.texture_views.get(&desc.normal.raw())?;
        let specular = self.texture_views.get(&desc.specular.raw())?;
        let normal = self.normal.get_or_insert_with(|| {
            Normal::new(
                &self.device,
                &self.shared.bindings.globals_layout,
                &self.shared.glossy.material,
                &self.shared.bindings.sampler,
            )
        });
        if normal.ray.as_ref().is_some_and(|ray| ray.group.is_none())
            && let Some(rt) = &self.ray_reflections
        {
            normal.set_ray_bindings(&self.device, rt.bindings.clone(), &self.shared.bindings.globals);
        }
        normal.set_projected(&self.device, self.projected.as_ref().map(|p| p.output()));
        let reflection = match desc.reflection {
            Some(texture) => self.texture_views.get(&texture.raw())?,
            None if desc.model == blackbox_gfx::NormalModel::Reflective => {
                normal.projected.as_ref().unwrap_or(&normal.black_reflection)
            }
            None => &normal.black_reflection,
        };
        let offset = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("normal scenery UV offset"),
            contents: bytemuck::cast_slice(&[
                desc.uv_offset[0],
                desc.uv_offset[1],
                u8::from(desc.model == blackbox_gfx::NormalModel::Reflective) as f32,
                u8::from(desc.reflection.is_none()) as f32,
                desc.roughness.filter(|v| v.is_finite()).unwrap_or(0.78).clamp(0.45, 1.0),
                desc.surface.code(),
                self.texture_params.get(&desc.diffuse.raw()).map_or(0.0, |params| params[2]),
                self.texture_params.get(&desc.diffuse.raw()).map_or(0.0, |params| params[3].min(0.0)),
            ]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let views = [diffuse.clone(), normal_map.clone(), specular.clone(), reflection.clone(), normal.detail.clone()];
        let bind_group = material_group(
            &self.device,
            &normal.material_layout,
            &normal.sampler,
            &normal.lighting,
            &views,
            &offset,
            &normal.water,
            false,
        );
        Some(NormalMaterialHandle::from_raw(normal.materials.insert(Material {
            bind_group,
            water_group: None,
            model: desc.model,
            uses_projected: desc.reflection.is_none() && desc.model == blackbox_gfx::NormalModel::Reflective,
            diffuse: desc.diffuse,
            hit_surface: *desc,
            views,
            offset,
        })))
    }

    pub fn destroy_normal_material(&mut self, handle: NormalMaterialHandle) {
        if let Some(normal) = &mut self.normal {
            normal.materials.remove(handle.raw());
        }
    }
}
