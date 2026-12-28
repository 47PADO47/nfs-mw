//! The world effect layer: reused vertex buffers and pipelines for surface overlays, particles, additive
//! streaks and glows, plus the textured effects and the depth-aware (soft) particles.
//!
//! Call order for one frame, inside the scene's own render pass (colour plus reverse-Z depth, group 0 set
//! to [`WorldBindings::globals_bind_group`] with a current [`Globals`](crate::Globals) block):
//! 1. [`Effects::upload`] with the frame's [`EffectLayer`] (before the pass; it only writes buffers);
//! 2. [`Effects::draw`] and [`Effects::draw_textured`] inside the pass;
//! 3. after the pass has ended, [`Effects::draw_soft`], which records its own pass over the finished
//!    colour image and samples the finished depth.
//!
//! The pipelines are built per target colour format; call [`Effects::use_format`] before drawing into a
//! new one.

use std::collections::HashMap;

use blackbox_gfx::{DEFAULT_SOFT_DISTANCE, EffectLayer, EffectVertex, TextureHandle};

use crate::batch::Batch;
use crate::soft_particles::SoftParticles;
use crate::textured_effects::TexturedEffects;
use crate::world::{DEPTH_FORMAT, EFFECT_VERTEX_ATTRIBUTES, WorldBindings, write_mask};
use crate::{EFFECTS_BASE_WGSL, EFFECTS_SHADOWED_WGSL, EFFECTS_UNSHADOWED_WGSL};

/// What [`Effects::draw_soft`] draws into and reads.
pub struct SoftDraw<'a> {
    /// The finished colour image, loaded and written back.
    pub target: &'a wgpu::TextureView,
    /// The finished reverse-Z depth image, sampled.
    pub depth: &'a wgpu::TextureView,
    /// Group 0 of the world passes ([`WorldBindings::globals_bind_group`], or the caller's own).
    pub globals: &'a wgpu::BindGroup,
    /// The inverse of the frame's view-projection, to rebuild world positions from depth.
    pub inverse_view_proj: glam::Mat4,
    /// Current camera position and whether previous-frame history is invalid.
    pub camera_position: glam::Vec3,
    pub camera_cut: bool,
    /// The lamps' and the sun's shadow maps, when the renderer supplies them.
    pub local_fog_shadows: Option<LocalFogShadows<'a>>,
}

pub struct LocalFogShadows<'a> {
    pub data: &'a wgpu::Buffer,
    pub cloud: &'a wgpu::TextureView,
    pub cascades: &'a wgpu::TextureView,
    pub detail: &'a wgpu::TextureView,
    pub map: &'a wgpu::TextureView,
    pub sampler: &'a wgpu::Sampler,
}

/// What lets the streaks and glows take the sun's shadow: the renderer's shadow receiver and the layout of its bind
/// group. The WGSL is `shadow_receiver.wgsl` with its group set to 1, and the bind group handed to [`Effects::draw`]
/// must match the layout. A vertex takes the shadow when its `detail.y` is set.
#[derive(Clone, Copy)]
pub struct ShadowReceiver<'a> {
    pub wgsl: &'a str,
    pub layout: &'a wgpu::BindGroupLayout,
}

pub struct Effects {
    flames: crate::flames::Flames,
    haze: crate::haze::Haze,
    rings: crate::marker_rings::MarkerRings,
    light_fog: crate::light_fog::LightFog,
    sun_shafts: crate::sun_shafts::Shafts,
    batches: [Batch; 4],
    light_lenses: Batch,
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    /// Per target format, built the first time the effects are drawn into it.
    pipelines: HashMap<wgpu::TextureFormat, [wgpu::RenderPipeline; 4]>,
    format: wgpu::TextureFormat,
    soft: SoftParticles,
    /// Built with a shadow receiver: group 1 is its bind group.
    shadowed: bool,
    detailed: bool,
    soft_distance: f32,
    textured: TexturedEffects,
    soft_textured: TexturedEffects,
    /// Used by the pipelines built per format.
    cache: Option<wgpu::PipelineCache>,
}

impl Effects {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        bindings: &WorldBindings,
        cache: Option<&wgpu::PipelineCache>,
    ) -> Self {
        Self::with_shadows(device, format, bindings, cache, None)
    }

    /// [`Self::new`], with the streaks and glows able to take the sun's shadow when `shadows` is given. [`Self::draw`]
    /// then needs the shadow bind group.
    pub fn with_shadows(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        bindings: &WorldBindings,
        cache: Option<&wgpu::PipelineCache>,
        shadows: Option<ShadowReceiver<'_>>,
    ) -> Self {
        let source = match &shadows {
            Some(receiver) => format!("{}\n{EFFECTS_BASE_WGSL}{EFFECTS_SHADOWED_WGSL}", receiver.wgsl),
            None => format!("{EFFECTS_BASE_WGSL}{EFFECTS_UNSHADOWED_WGSL}"),
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("world effects"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let groups = [Some(&bindings.globals_layout), shadows.map(|receiver| receiver.layout)];
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("world effects"),
            bind_group_layouts: &groups[..1 + usize::from(shadows.is_some())],
            immediate_size: 0,
        });
        let soft = SoftParticles::new(device, format, bindings, cache);
        let mut effects = Self {
            flames: crate::flames::Flames::new(device, bindings, cache),
            haze: crate::haze::Haze::new(device, bindings, cache),
            rings: crate::marker_rings::MarkerRings::new(device, bindings, cache),
            light_fog: crate::light_fog::LightFog::new(device, bindings, cache),
            sun_shafts: crate::sun_shafts::Shafts::new(device, bindings, cache),
            batches: std::array::from_fn(|_| Batch::new(device)),
            light_lenses: Batch::new(device),
            shader,
            layout,
            pipelines: HashMap::new(),
            shadowed: shadows.is_some(),
            format,
            soft_textured: TexturedEffects::soft(device, format, bindings, &soft, cache),
            soft,
            detailed: false,
            soft_distance: DEFAULT_SOFT_DISTANCE,
            textured: TexturedEffects::new(device, format, bindings, cache),
            cache: cache.cloned(),
        };
        effects.use_format(device, format);
        effects
    }

    /// Draw into `format` from now on, building its pipelines the first time.
    pub fn use_format(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        self.format = format;
        self.flames.use_format(device, format);
        self.haze.use_format(device, format);
        self.rings.use_format(device, format);
        self.light_fog.use_format(device, format);
        self.sun_shafts.use_format(format);
        self.soft.use_format(device, format);
        self.textured.use_format(device, format);
        self.soft_textured.use_format(device, format);
        if !self.pipelines.contains_key(&format) {
            let pipelines = self.build(device, format);
            self.pipelines.insert(format, pipelines);
        }
    }

    /// Builds the pipelines of every format in `formats` that has none yet, all at the same time.
    pub fn prepare_formats(&mut self, device: &wgpu::Device, formats: &[wgpu::TextureFormat]) {
        let mut missing = formats.to_vec();
        missing.retain(|format| !self.pipelines.contains_key(format));
        let this = &*self;
        let built: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> =
                missing.iter().map(|&format| scope.spawn(move || this.build(device, format))).collect();
            threads.into_iter().map(|thread| thread.join()).collect()
        });
        // One that failed is built again when it is drawn, which reports why.
        let built = missing.into_iter().zip(built).filter_map(|(format, built)| Some((format, built.ok()?)));
        self.pipelines.extend(built);
    }

    fn build(&self, device: &wgpu::Device, format: wgpu::TextureFormat) -> [wgpu::RenderPipeline; 4] {
        std::thread::scope(|scope| {
            [0, 1, 2, 3].map(|i| scope.spawn(move || self.build_one(device, format, i))).map(|thread| {
                match thread.join() {
                    Ok(pipeline) => pipeline,
                    Err(panic) => std::panic::resume_unwind(panic),
                }
            })
        })
    }

    fn build_one(&self, device: &wgpu::Device, format: wgpu::TextureFormat, i: usize) -> wgpu::RenderPipeline {
        let srgb = crate::world::is_srgb(format);
        let entry = match srgb {
            true => ["fs_surface_srgb", "fs_particle_srgb", "fs_streak_srgb", "fs_glow_srgb"][i],
            false => ["fs_surface", "fs_particle", "fs_streak", "fs_glow"][i],
        };
        let bias = match i {
            0 => wgpu::DepthBiasState { constant: 2, slope_scale: 1.0, clamp: 0.0 },
            _ => wgpu::DepthBiasState::default(),
        };
        let blend = match i {
            2 | 3 => wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            },
            _ => wgpu::BlendState::ALPHA_BLENDING,
        };
        crate::compile::render(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&self.layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<EffectVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &EFFECT_VERTEX_ATTRIBUTES,
                    })],
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias,
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend),
                        write_mask: write_mask(format),
                    })],
                }),
                multiview_mask: None,
                cache: self.cache.as_ref(),
            },
        )
    }

    /// Replace the layer drawn by every following [`Self::draw`], until replaced again.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layer: &EffectLayer) {
        self.flames.upload(device, queue, &layer.flames);
        self.haze.upload(device, queue, &layer.light_haze);
        self.light_fog.night_optics = layer.night_optics.clamp(0.0, 1.0);
        self.sun_shafts.mist = layer.light_fog[1];
        self.rings.upload(device, queue, &layer.marker_rings);
        self.detailed = layer.detailed_particles;
        self.soft_distance = layer.soft_distance;
        self.textured.upload(device, queue, &layer.textured);
        self.soft_textured.upload(device, queue, &layer.soft_textured);
        self.light_lenses.upload(device, queue, &layer.light_lenses);
        for (batch, vertices) in
            self.batches.iter_mut().zip([&layer.surfaces, &layer.particles, &layer.streaks, &layer.glows])
        {
            batch.upload(device, queue, vertices);
        }
    }

    /// Add shafts of sunlight to the completed scene, from the shadow maps in `draw`. Draws nothing without them.
    pub fn draw_sun_shafts(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        draw: &SoftDraw<'_>,
        shafts: crate::SunShafts,
    ) {
        self.sun_shafts.draw(device, queue, encoder, draw, shafts);
    }

    /// Supply the scene's local lights for the optional shared fog pass.
    pub fn upload_light_fog(
        &mut self,
        options: [f32; 2],
        shelters: &[blackbox_gfx::FogShelter],
        lights: &[blackbox_gfx::LocalLight],
        limit: usize,
        distance: f32,
        quality: u32,
    ) {
        self.light_fog.upload(options, shelters, lights, limit, distance, quality);
    }

    /// Draw the shared local-light fog of `view` against completed scene depth. Each [`FogView`](crate::FogView)
    /// keeps its own volume and history. Does nothing on devices without compute shaders.
    pub fn draw_light_fog(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        draw: &SoftDraw<'_>,
        view: crate::FogView,
    ) {
        self.light_fog.draw(device, queue, encoder, draw, view);
    }

    /// Whether this device can draw the shared light fog (it needs compute shaders and storage buffers).
    pub fn light_fog_supported(&self) -> bool {
        self.light_fog.supported()
    }

    /// GPU memory the light fog holds for its views, in bytes.
    pub fn light_fog_bytes(&self) -> u64 {
        self.light_fog.allocated_bytes()
    }

    /// Draw the actual lamp lenses before the scene is captured for reflections.
    pub fn draw_light_lenses(&self, pass: &mut wgpu::RenderPass<'_>, shadows: Option<&wgpu::BindGroup>) {
        let Some(pipelines) = self.pipelines.get(&self.format) else { return };
        if self.light_lenses.count() == 0 {
            return;
        }
        if self.shadowed {
            let Some(shadows) = shadows else { return };
            pass.set_bind_group(1, shadows, &[]);
        }
        pass.set_pipeline(&pipelines[3]);
        pass.set_vertex_buffer(0, self.light_lenses.buffer().slice(..));
        pass.draw(0..self.light_lenses.count(), 0..1);
    }

    /// Draw the surface overlays, particles, streaks and glows into a pass that has the world's colour and
    /// depth attached and the globals bound to group 0. Detailed particles are left to [`Self::draw_soft`].
    /// `shadows` is the bind group of the [`ShadowReceiver`] the effects were built with; effects built with one and
    /// drawn without it draw nothing, since their pipelines cannot run without the group.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, shadows: Option<&wgpu::BindGroup>) {
        let Some(pipelines) = self.pipelines.get(&self.format) else { return };
        if self.shadowed {
            let Some(shadows) = shadows else { return };
            pass.set_bind_group(1, shadows, &[]);
        }
        for (i, (batch, pipeline)) in self.batches.iter().zip(pipelines).enumerate() {
            if batch.count() == 0 || (i == 1 && self.detailed) {
                continue;
            }
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, batch.buffer().slice(..));
            pass.draw(0..batch.count(), 0..1);
        }
    }

    /// Draw the textured effects into the same pass as [`Self::draw`]. `texture` resolves a handle to a
    /// bind group made with [`WorldBindings::texture_layout`]; unresolved handles are skipped.
    pub fn draw_textured<'t>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        texture: impl Fn(TextureHandle) -> Option<&'t wgpu::BindGroup>,
    ) {
        self.textured.draw(pass, texture);
    }

    /// Draw the soft textured effects and then the detailed particles over the finished colour image, fading them where
    /// they meet the finished depth. Records its own render pass; does nothing when the layer has neither. Call it
    /// after the pass of [`Self::draw`] has ended. `texture` resolves handles as in [`Self::draw_textured`].
    pub fn draw_soft<'t>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        draw: &SoftDraw<'_>,
        texture: impl Fn(TextureHandle) -> Option<&'t wgpu::BindGroup>,
    ) {
        let particles = self.detailed && self.batches[1].count() > 0;
        if !particles && self.soft_textured.is_empty() {
            return;
        }
        self.soft.prepare(device, queue, draw.depth, draw.inverse_view_proj, self.soft_distance);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("soft particles"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: draw.target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.soft.bind(&mut pass, draw.globals);
        self.soft_textured.draw(&mut pass, texture);
        if !particles {
            return;
        }
        self.soft.bind(&mut pass, draw.globals);
        let batch = &self.batches[1];
        pass.set_vertex_buffer(0, batch.buffer().slice(..));
        pass.draw(0..batch.count(), 0..1);
    }

    /// Draw emissive volumes against completed scene depth, after the ordinary passes end.
    pub fn draw_flames<'t>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        draw: &SoftDraw<'_>,
        texture: impl Fn(TextureHandle) -> Option<&'t wgpu::BindGroup>,
    ) {
        self.flames.draw(device, queue, encoder, draw, texture);
    }

    /// Draw bounded light haze against completed scene depth.
    pub fn draw_light_haze(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        draw: &SoftDraw<'_>,
    ) {
        self.haze.draw(device, queue, encoder, draw);
    }

    /// Draw the glowing marker rings against completed scene depth.
    pub fn draw_marker_rings(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        draw: &SoftDraw<'_>,
    ) {
        self.rings.draw(device, queue, encoder, draw);
    }

    /// Allocated surface-overlay capacity in vertices.
    pub fn surface_capacity(&self) -> usize {
        self.batches[0].capacity()
    }

    /// Allocated particle capacity in vertices.
    pub fn particle_capacity(&self) -> usize {
        self.batches[1].capacity()
    }

    /// Allocated additive-streak capacity in vertices; retained when the streak layer is cleared.
    pub fn streak_capacity(&self) -> usize {
        self.batches[2].capacity()
    }
}
