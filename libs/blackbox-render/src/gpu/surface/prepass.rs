//! Camera-space depth and world normals, excluding sky and blended surfaces.
use super::static_depth::{self, StaticDepth};
use super::targets::{MATERIAL_FORMAT, NORMAL_FORMAT, Targets};
use crate::gpu::cull::{FACES, Face};
use crate::gpu::draw_list::{instance_store, instance_view, run};
use crate::gpu::meshes::GpuMesh;
use crate::gpu::surface_layers::{self, Views};
use crate::gpu::{Renderer, pipelines::VERTEX_ATTRIBUTES};
use blackbox_gfx::{BlendMode, DrawRange, FrameParams, Instance, Shading};

/// Roughness of scenery, vehicle materials and windows as DLSS Ray Reconstruction is told. No material of the scene
/// carries one, so each class has a value of its own.
const SCENERY: f64 = 0.85;
const VEHICLE: f64 = 0.2;
const WINDOW: f64 = 0.1;

const OUTPUT_BEGIN: &str = "// surface output: begin";
const OUTPUT_END: &str = "// surface output: end";

/// The prepass shader with a second target for the surface colour and roughness.
pub(crate) fn material_source(source: &str) -> String {
    let (before, rest) = source.split_once(OUTPUT_BEGIN).expect("surface output block");
    let (_, after) = rest.split_once(OUTPUT_END).expect("surface output block end");
    let layers = crate::texture_variation_source(0, 1);
    format!("{before}{}{after}\n{layers}", include_str!("../../shaders/surface_material.wgsl"))
}

pub(super) struct Prepass {
    /// Draws the surface colour and roughness as well.
    pub(super) material: bool,
    /// One per face setting, in `FACES` order: the colour pass's `Equal` test needs the same faces.
    opaque: [wgpu::RenderPipeline; 3],
    vehicle: [wgpu::RenderPipeline; 3],
    cutout: wgpu::RenderPipeline,
    glossy_cutout: wgpu::RenderPipeline,
    window_cutout: wgpu::RenderPipeline,
    world_cutout: wgpu::RenderPipeline,
    tree_cutout: wgpu::RenderPipeline,
    prelit_cutout: wgpu::RenderPipeline,
    matrix: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    /// The surface layers `group` was made with (only while `material`).
    layers: Option<Views>,
    /// Instances are read from the instance store, bound at group 2.
    store: bool,
}

impl Prepass {
    pub(super) fn new(
        device: &wgpu::Device,
        textures: &wgpu::BindGroupLayout,
        material: bool,
        cache: Option<&wgpu::PipelineCache>,
    ) -> Self {
        let [maps, pictures, list] = surface_layers::layout(1);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("contact camera matrix"),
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
                maps,
                pictures,
                list,
            ][..if material { 4 } else { 1 }],
        });
        let matrix = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("contact camera matrix"),
            size: 96,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layers = material.then(|| Views::empty(device));
        let group = camera_group(device, &layout, &matrix, layers.as_ref());
        let store = instance_store::supported(device);
        let instances = store.then(|| instance_store::layout(device));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("contact prepass"),
            bind_group_layouts: &[Some(&layout), Some(textures), instances.as_ref()][..2 + usize::from(store)],
            immediate_size: 0,
        });
        let source =
            instance_view::instance_source(include_str!("../../shaders/contact_prepass.wgsl"), store.then_some(2));
        let source = match material {
            true => material_source(&source),
            false => source,
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("contact prepass"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let formats = [NORMAL_FORMAT, MATERIAL_FORMAT]
            .map(|format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL }));
        let make = |entry, face: Face, roughness: f64| {
            let constants = [("roughness", roughness)];
            blackbox_gpu_passes::compile::render(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[
                            Some(wgpu::VertexBufferLayout {
                                array_stride: size_of::<crate::Vertex>() as u64,
                                step_mode: wgpu::VertexStepMode::Vertex,
                                attributes: &VERTEX_ATTRIBUTES,
                            }),
                            Some(instance_view::instance_layout(store)),
                        ],
                    },
                    primitive: wgpu::PrimitiveState { cull_mode: face.cull_mode(), ..Default::default() },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: wgpu::PipelineCompilationOptions {
                            constants: &constants[..usize::from(material)],
                            ..Default::default()
                        },
                        targets: &formats[..1 + usize::from(material)],
                    }),
                    multiview_mask: None,
                    cache,
                },
            )
        };
        Self {
            material,
            opaque: FACES.map(|face| make("fs_opaque", face, SCENERY)),
            vehicle: FACES.map(|face| make("fs_opaque", face, VEHICLE)),
            cutout: make("fs_cutout", Face::Both, SCENERY),
            glossy_cutout: make("fs_glossy_cutout", Face::Both, VEHICLE),
            window_cutout: make("fs_window_cutout", Face::Both, WINDOW),
            world_cutout: make("fs_world_cutout", Face::Both, SCENERY),
            tree_cutout: make("fs_tree_cutout", Face::Both, SCENERY),
            prelit_cutout: make("fs_prelit_cutout", Face::Both, SCENERY),
            matrix,
            layout,
            group,
            layers,
            store,
        }
    }

    /// Draw the camera depth and normals. With `snapshot`, the static scene is drawn first, its depth is copied,
    /// and the dynamic models ([`static_depth::dynamic`]) are drawn over it in a second pass.
    pub(super) fn encode(
        &mut self,
        renderer: &Renderer,
        encoder: &mut wgpu::CommandEncoder,
        targets: &Targets,
        (frame, mip_bias): (&FrameParams, f32),
        instances: &[Instance],
        snapshot: Option<&mut StaticDepth>,
    ) {
        if self.layers.as_ref().is_some_and(|bound| *bound != renderer.shared.shadows.surface) {
            self.layers = Some(renderer.shared.shadows.surface.clone());
            self.group = camera_group(&renderer.device, &self.layout, &self.matrix, self.layers.as_ref());
        }
        let mut camera = [0.0f32; 24];
        camera[..16].copy_from_slice(&renderer.world_to_clip(frame).to_cols_array());
        camera[16] = mip_bias;
        camera[17..20].copy_from_slice(&frame.camera_position.to_array());
        camera[20] = renderer.experiments.surface_layer_switches();
        renderer.queue.write_buffer(&self.matrix, 0, bytemuck::cast_slice(&camera));
        let only = snapshot.is_some().then_some(false);
        let mut dynamic_runs = Vec::new();
        {
            let mut pass = self.begin(renderer, encoder, targets, true);
            let mut binder = Binder::default();
            let mut first = 0;
            while first < instances.len() {
                let mesh = renderer.meshes.get(instances[first].mesh.raw());
                let (end, mirrored) = run(instances, first, mesh.is_some_and(|m| m.draws.iter().any(|d| !d.two_sided)));
                if let Some(mesh) = mesh
                    && self.draw_run(&mut pass, &mut binder, (renderer, frame), (first, end, mirrored), mesh, only)
                {
                    dynamic_runs.push((first, end, mirrored));
                }
                first = end;
            }
        }
        let Some(snapshot) = snapshot else { return };
        if dynamic_runs.is_empty() {
            snapshot.invalidate();
            return;
        }
        snapshot.capture(&renderer.device, encoder, &targets.depth, targets.size);
        {
            let mut pass = self.begin(renderer, encoder, targets, false);
            let mut binder = Binder::default();
            for (first, end, mirrored) in dynamic_runs {
                let Some(mesh) = renderer.meshes.get(instances[first].mesh.raw()) else { continue };
                self.draw_run(&mut pass, &mut binder, (renderer, frame), (first, end, mirrored), mesh, Some(true));
            }
        }
        snapshot.mark(&renderer.device, encoder, &targets.depth);
    }

    /// A prepass over the targets: cleared for the first, loaded for the dynamic models drawn after the snapshot.
    fn begin<'e>(
        &self,
        renderer: &Renderer,
        encoder: &'e mut wgpu::CommandEncoder,
        targets: &Targets,
        clear: bool,
    ) -> wgpu::RenderPass<'e> {
        let (normals, depth) = match clear {
            true => (wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), wgpu::LoadOp::Clear(0.0)),
            false => (wgpu::LoadOp::Load, wgpu::LoadOp::Load),
        };
        let attachments = [Some(&targets.normals), targets.material.as_ref()].map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view: view?,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: normals, store: wgpu::StoreOp::Store },
            })
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(match clear {
                true => "contact depth normal prepass",
                false => "contact depth normal prepass (dynamic models)",
            }),
            color_attachments: &attachments[..1 + usize::from(self.material)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations { load: depth, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.group, &[]);
        let store = &renderer.draw_list.store;
        if let Some(instances) = store.bind_group().filter(|_| self.store) {
            pass.set_bind_group(2, instances, &[]);
        }
        pass.set_vertex_buffer(1, renderer.instances.buffer.slice(store.main_offset()..));
        pass
    }

    /// Draw the depth-writing draws of one run of instances of `mesh`. With `only`, just the draws whose
    /// [`static_depth::dynamic`] equals it. Returns whether a dynamic draw was left out.
    fn draw_run<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'_>,
        binder: &mut Binder<'a>,
        (renderer, frame): (&'a Renderer, &FrameParams),
        (first, end, mirrored): (usize, usize, bool),
        mesh: &GpuMesh,
        only: Option<bool>,
    ) -> bool {
        let mut skipped = false;
        let mut bound_mesh = false;
        for draw in &mesh.draws {
            if matches!(draw.shading, Shading::Sky | Shading::SkyLayer(_))
                || !matches!(draw.blend, BlendMode::Opaque | BlendMode::AlphaTest)
            {
                continue;
            }
            if let Shading::Glossy(material) = draw.shading
                && renderer.glossy.as_ref().is_none_or(|g| !g.has_material(material))
            {
                continue;
            }
            // Original cutouts test the composed vertex-ramp alpha. The
            // texture-only prepass cannot reproduce that material-dependent value.
            if draw.blend == BlendMode::AlphaTest
                && let Shading::Glossy(material) = draw.shading
                && renderer.glossy.as_ref().is_some_and(|g| g.original_material(material))
            {
                continue;
            }
            let dynamic = static_depth::dynamic(draw.shading);
            if only.is_some_and(|wanted| wanted != dynamic) {
                skipped |= dynamic;
                continue;
            }
            let pipeline = self.pipeline(renderer, frame, draw, mirrored);
            if binder.pipeline.is_none_or(|bound| !std::ptr::eq(bound, pipeline)) {
                pass.set_pipeline(pipeline);
                binder.pipeline = Some(pipeline);
            }
            // All variants need group 1 bound. Only cutouts and the reconstruction guides sample it.
            if binder.texture.is_none() || self.material || draw.blend == BlendMode::AlphaTest {
                let slot = draw.texture.map(|t| renderer.redirects.resolve(t.raw()));
                let Some(texture) = slot.and_then(|s| renderer.textures.get(s)).or(renderer.textures.get(0)) else {
                    continue;
                };
                if binder.texture.is_none_or(|bound| !std::ptr::eq(bound, texture)) {
                    pass.set_bind_group(1, texture, &[]);
                    binder.texture = Some(texture);
                }
            }
            if !bound_mesh {
                pass.set_vertex_buffer(0, mesh.geometry.vertices());
                pass.set_index_buffer(mesh.geometry.indices(), wgpu::IndexFormat::Uint16);
                bound_mesh = true;
            }
            pass.draw_indexed(
                draw.first_index..draw.first_index + draw.index_count,
                draw.base_vertex,
                first as u32..end as u32,
            );
        }
        skipped
    }

    fn pipeline(
        &self,
        renderer: &Renderer,
        frame: &FrameParams,
        draw: &DrawRange,
        mirrored: bool,
    ) -> &wgpu::RenderPipeline {
        let original = renderer.experiments.original_world_materials;
        match draw.blend {
            BlendMode::AlphaTest if renderer.reflective_surface(draw.shading) => {
                &self.opaque[Face::of(draw, mirrored).seen(frame.mirrored_view()).index()]
            }
            BlendMode::AlphaTest if matches!(draw.shading, Shading::Glossy(_)) => &self.glossy_cutout,
            BlendMode::AlphaTest if original && draw.shading == Shading::Tree => &self.tree_cutout,
            BlendMode::AlphaTest if original && matches!(draw.shading, Shading::WorldWindow(_)) => &self.window_cutout,
            BlendMode::AlphaTest if original && draw.shading == Shading::WorldPrelit => &self.prelit_cutout,
            BlendMode::AlphaTest
                if matches!(
                    draw.shading,
                    Shading::World
                        | Shading::WorldFoliage
                        | Shading::WorldDistant
                        | Shading::WorldNoFog
                        | Shading::WorldPrelit
                ) =>
            {
                &self.world_cutout
            }
            BlendMode::AlphaTest => &self.cutout,
            _ if self.material && matches!(draw.shading, Shading::Glossy(_)) => {
                &self.vehicle[Face::of(draw, mirrored).seen(frame.mirrored_view()).index()]
            }
            _ => &self.opaque[Face::of(draw, mirrored).seen(frame.mirrored_view()).index()],
        }
    }
}

/// The pipeline and texture bound last in a prepass, so repeated ones are not set again.
#[derive(Default)]
struct Binder<'a> {
    pipeline: Option<&'a wgpu::RenderPipeline>,
    texture: Option<&'a wgpu::BindGroup>,
}

/// Group 0: the camera, and the surface layers when the surface colour is drawn.
fn camera_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    matrix: &wgpu::Buffer,
    layers: Option<&Views>,
) -> wgpu::BindGroup {
    let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: matrix.as_entire_binding() }];
    entries.extend(layers.into_iter().flat_map(|layers| layers.entries(1)));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("contact camera matrix"),
        layout,
        entries: &entries,
    })
}
