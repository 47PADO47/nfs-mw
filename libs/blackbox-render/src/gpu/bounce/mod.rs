//! Light that bounces off the surroundings, traced per pixel ("Bounce light" in the F8 menu, Vulkan ray tracing).
//!
//! The scene's ambient light is one authored colour, the same under a bridge and on open ground. This pass measures
//! what reaches each surface instead: one ray per half-resolution pixel and frame, whose hit is shaded like the
//! screen shows it (`bounce_trace.wgsl`). History and a few surface-aware blurs smooth it, and the result is written
//! at full resolution as a factor on the authored ambient light (`bounce_denoise.wgsl`): one in open surroundings,
//! below one where they block the sky, tinted and above one beside sunlit or lamp-lit surfaces. The materials read it
//! with `bounce_light` in `shadow_receiver.wgsl`.
//!
//! With more than one bounce ("Path tracing") the light is followed from surface to surface (`diffuse_path.wgsl`), and
//! places remember what reached them (`cache.rs`). On a Radeon under Direct3D 12, AMD Ray Regeneration can take the
//! place of the history and the blurs (`regeneration.rs`).
mod cache;
#[cfg(test)]
mod glass_tests;
mod images;
#[cfg(test)]
mod night_tests;
mod pipelines;
#[cfg(test)]
mod reflection_tests;
#[cfg(windows)]
mod regeneration;
#[cfg(test)]
mod review_tests;
mod sky;
#[cfg(test)]
mod sky_tests;
#[cfg(test)]
mod specular_tests;
#[cfg(test)]
mod tests;

use blackbox_gfx::{FrameParams, Projection};
use glam::{Mat4, Vec3};

use super::Renderer;
use cache::LightCache;
pub(super) use cache::placeholder as cache_placeholder;
use images::Images;
pub(super) use images::placeholder;
use pipelines::Pipelines;

/// How far a ray looks, in metres. Beyond it the surroundings count as open.
const REACH: f32 = 90.0;
/// How far a ray starts off its surface, in metres.
const BIAS: f32 = 0.015;
/// Rays per pixel of a picture that no history smooths, shared out over the bounces: a path of three surfaces costs
/// about three rays, and too long a dispatch is reset by the driver.
const STILL_RAYS: u32 = 24;
/// Blurs after the history, each twice as wide as the one before.
pub(super) const BLURS: usize = 4;

/// Matches `Bounce` in `bounce_common.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Params {
    clip_to_world: [f32; 16],
    previous_to_world: [f32; 16],
    camera: [f32; 4],
    sun: [f32; 4],
    ambient: [f32; 4],
    direct: [f32; 4],
    night: [f32; 4],
    size: [f32; 4],
    view: [f32; 4],
    sampling: [f32; 4],
    path: [u32; 4],
    sky: sky::SkyUniforms,
}

/// The frame before, for reprojection.
#[derive(Clone, Copy)]
struct Previous {
    to_world: Mat4,
    near: f32,
    /// Only Ray Regeneration asks how far the camera moved.
    #[cfg_attr(not(windows), expect(dead_code, reason = "Ray Regeneration runs on Windows only"))]
    camera: Vec3,
    path: [u32; 4],
}

/// Set in `path.w`: the trace writes the length of its rays for Ray Regeneration.
#[cfg(windows)]
const RAY_LENGTHS: u32 = 4;
/// Set in `path.w`: miss rays sample the rendered directional sky (`sky.rs`).
const SKY_MISS: u32 = 8;
/// Set in `path.w`: enhanced night window glow is active (`rt_local_lights.wgsl`).
const ENHANCED_WINDOWS: u32 = 16;

pub(super) struct BounceLight {
    pipelines: Pipelines,
    params: wgpu::Buffer,
    images: Images,
    sky: sky::SkyResources,
    previous: Option<Previous>,
    turn: u32,
    /// Made when paths first use it, let go when they no longer do.
    cache: Option<LightCache>,
    no_cells: wgpu::Buffer,
    #[cfg(windows)]
    regeneration: Option<regeneration::Regenerated>,
}

impl Renderer {
    pub(super) fn bounce_light_active(&self, frame: &FrameParams) -> bool {
        self.experiments.bounce_light && self.ray_reflections.is_some() && self.screen_lighting_active(frame)
    }

    /// Whether this frame's light, reflections included, is followed over several surfaces.
    pub(super) fn paths_active(&self, frame: &FrameParams) -> bool {
        self.experiments.diffuse_bounces > 1 && self.bounce_light_active(frame)
    }

    /// Trace and smooth this frame's bounce light. `still` marks a picture drawn between the window's frames: it
    /// takes more rays and leaves the history alone.
    pub(super) fn encode_bounce_light(&mut self, encoder: &mut wgpu::CommandEncoder, frame: &FrameParams, still: bool) {
        let inputs = self.bounce_light_active(frame).then_some(self.surfaces.as_ref()).flatten();
        let (Some(surfaces), Projection::PerspectiveInfiniteReverse { near, fov_y, .. }) = (inputs, frame.projection)
        else {
            match self.screen_lighting_active(frame) {
                true => self.bounce = None,
                false => self.bounce.iter_mut().for_each(|pass| pass.previous = None),
            }
            self.bind_bounce_light(None);
            self.sync_reflection_light_cache(None, 0, [0.0; 4]);
            return;
        };
        let _scope = blackbox_trace::scope("Renderer CPU: bounce light");
        let size = surfaces.targets.size;
        // A single bounce shows the scene as it did before path tracing: no rendered sky on its misses.
        let paths = self.experiments.diffuse_bounces > 1;
        if paths && self.sky.as_ref().is_some_and(|sky| sky.lighting_state().enhanced) {
            let globals = self.scene_globals(frame, None, false, still);
            self.queue.write_buffer(&self.shared.bindings.globals, 0, bytemuck::bytes_of(&globals));
            let format = self.targets.color_format();
            if let Some(sky) = &mut self.sky {
                sky.prepare(&self.device, &self.queue, format, self.pipeline_cache.as_ref());
                sky.prepare_clouds(
                    &self.device,
                    encoder,
                    &self.shared.bindings.globals_layout,
                    &self.shared.bindings.globals_bind_group,
                    // Rebuild immediately after jumps or on the first frame; regular wind bands still march once in `prepare_view`.
                    (&globals, false),
                    self.timing.as_mut(),
                );
            }
        }
        let sky_state = self.sky.as_ref().filter(|_| paths).map(super::sky::Sky::lighting_state);
        let cloud_view = self.sky.as_ref().and_then(super::sky::Sky::cloud_map_ready).cloned();
        let mut sky_uniforms = sky::uniforms(frame, sky_state, cloud_view.is_some());
        let sky_active = sky_uniforms.sky_flags[0] > 0.5;
        let targets = &self.surfaces.as_ref().expect("active surfaces").targets;
        let cache = self.pipeline_cache.as_ref();
        let mut pass = self.bounce.take().unwrap_or_else(|| BounceLight::new(&self.device, &self.queue, size, cache));
        if pass.images.size != size {
            pass.images = Images::new(&self.device, size);
            pass.previous = None;
            // The new images can have the same half size: the denoiser's state is made with them, so it goes too.
            #[cfg(windows)]
            {
                pass.regeneration = None;
            }
        }
        let motion = self.effect_motion.as_ref().filter(|m| m.can_reproject && !still);
        let bounces = self.experiments.diffuse_bounces.clamp(1, 3);
        let samples = match bounces {
            1 => 1,
            _ => self.experiments.diffuse_paths.clamp(1, 8),
        };
        // A picture between the frames may use what the places remember, but adds nothing to it.
        let caches = bounces > 1 && self.experiments.diffuse_cache;
        let settles = caches && !still;
        let cache_use = u32::from(caches) | u32::from(settles) << 1;
        // Pictures between the frames keep the present filter: the denoiser's history is the live frames'.
        #[cfg(windows)]
        let regeneration = match self.experiments.diffuse_regeneration && motion.is_some() {
            true => self.regeneration.runtime(&self.adapter, &self.device),
            false => None,
        };
        #[cfg(windows)]
        {
            match &regeneration {
                Some(runtime) if pass.regeneration.as_ref().is_none_or(|r| r.size() != Images::half(size)) => {
                    pass.regeneration = None;
                    match regeneration::Regenerated::new(
                        runtime,
                        &self.device,
                        &self.queue,
                        cache,
                        encoder,
                        &pass.images,
                    ) {
                        Ok(made) => pass.regeneration = Some(made),
                        Err(error) => runtime.fail(&error),
                    }
                }
                None if !self.experiments.diffuse_regeneration => pass.regeneration = None,
                _ => {}
            }
        }
        #[cfg(windows)]
        let regeneration = regeneration.filter(|_| pass.regeneration.is_some());
        #[cfg(windows)]
        let lengths = if regeneration.is_some() { RAY_LENGTHS } else { 0 };
        #[cfg(not(windows))]
        let lengths = 0;
        let sky_flag = if sky_active { SKY_MISS } else { 0 };
        let window_flag = if self.experiments.enhanced_windows { ENHANCED_WINDOWS } else { 0 };
        let path = [
            bounces,
            u32::from(self.experiments.diffuse_artistic),
            samples,
            cache_use | lengths | sky_flag | window_flag,
        ];
        let previous = pass.previous.filter(|p| motion.is_some() && p.path == path);
        let jitter = motion.map_or(glam::Vec2::ZERO, |m| m.jitter_delta);
        let clip_to_world = self.world_to_clip(frame).inverse();
        let sun = (-frame.light_dir).normalize_or_zero();
        let light = frame.surface_light;
        let ambient = light.map_or(Vec3::splat(0.35), |l| Vec3::from_array(l.ambient));
        let direct = light.map_or(Vec3::splat(0.65), |l| Vec3::from_array(l.diffuse));
        let night_blend = self.night_blend.unwrap_or(f32::from(self.experiments.experimental_night));
        let night = Vec3::ONE.lerp(Vec3::new(0.30, 0.35, 0.45), night_blend);
        // The materials drop their own skylight only where the factor holds the traced one: not while the ray scene
        // loads, and not at no strength.
        let traced_sky = sky_active
            && self.experiments.bounce_light_strength > 0.0
            && self.ray_reflections.as_ref().is_some_and(|rt| rt.complete);
        sky_uniforms.sky_flags[3] = f32::from(u8::from(traced_sky));
        match (caches, still) {
            (true, false) => {
                let cache = pass.cache.get_or_insert_with(|| LightCache::new(&self.device));
                let [sky_a, sky_b] = sky::cache_key(&sky_uniforms);
                cache.follow(encoder, [direct * night, ambient * night, sky_a, sky_b]);
            }
            (false, false) => pass.cache = None,
            _ => {}
        }
        let half = Images::half(size);
        let rays = match still {
            true => STILL_RAYS / bounces,
            false => samples,
        };
        pass.turn = pass.turn.wrapping_add(1) & 4095;
        let params = Params {
            clip_to_world: clip_to_world.to_cols_array(),
            previous_to_world: previous.map_or(Mat4::IDENTITY, |p| p.to_world).to_cols_array(),
            camera: frame.camera_position.extend(REACH).to_array(),
            sun: sun.extend(BIAS).to_array(),
            ambient: ambient.extend(self.experiments.bounce_light_strength).to_array(),
            direct: direct.extend(self.experiments.bounce_light_floor).to_array(),
            night: night.extend(self.experiments.bounce_light_sun).to_array(),
            size: [size.0 as f32, size.1 as f32, half.0 as f32, half.1 as f32],
            view: [
                near,
                previous.map_or(near, |p| p.near),
                2.0 * (fov_y * 0.5).tan() / size.1 as f32,
                f32::from(u8::from(previous.is_some())),
            ],
            path,
            sampling: [jitter.x, jitter.y, pass.turn as f32, rays as f32],
            sky: sky_uniforms,
        };
        self.queue.write_buffer(&pass.params, 0, bytemuck::bytes_of(&params));
        let rt = self.ray_reflections.as_ref().expect("active ray scene");
        let sources = pipelines::Sources {
            params: &pass.params,
            surfaces: targets,
            motion: self.effect_motion.as_ref().map(|m| &m.view),
            images: &pass.images,
            shadows: &self.shared.shadows,
            cells: pass.cache.as_ref().map_or(&pass.no_cells, |cache| &cache.cells),
            settles,
            sky_clouds: cloud_view.as_ref().unwrap_or(&pass.sky.placeholder),
            sky_sampler: &pass.sky.sampler,
            sky_scale: &pass.sky.scale,
            sky_active,
        };
        let [first, second] = &pass.images.work;
        let noisy = if lengths == 0 { first } else { second };
        pass.pipelines.trace(&self.device, encoder, &sources, rt, (noisy, paths));
        #[cfg(windows)]
        let light = match (&regeneration, &mut pass.regeneration, sources.motion) {
            (Some(runtime), Some(regenerated), Some(motion)) => {
                let camera = crate::gpu::ffx::Camera {
                    view: frame.view,
                    projection: frame.view_proj() * frame.view.inverse(),
                    moved: previous.map_or(Vec3::ZERO, |p| p.camera - frame.camera_position),
                    jitter: self.temporal.current().map_or(glam::Vec2::ZERO, |t| t.jitter * 0.5),
                    reset: previous.is_none(),
                };
                let inputs = regeneration::Sources { params: &pass.params, motion, images: &pass.images };
                let pending = &self.queued_captures.commands;
                match regenerated.encode(&self.device, &self.queue, encoder, pending, &inputs, &camera) {
                    Ok(()) => first,
                    Err(error) => {
                        // This frame shows the rays as they are; the present filter is back with the next.
                        runtime.fail(&error);
                        second
                    }
                }
            }
            _ => {
                pass.pipelines.filter(&self.device, encoder, &sources);
                first
            }
        };
        #[cfg(not(windows))]
        let light = {
            pass.pipelines.filter(&self.device, encoder, &sources);
            first
        };
        pass.pipelines.resolve(&self.device, encoder, &sources, light);
        if !still {
            pass.images.swap();
            let camera = frame.camera_position;
            pass.previous = Some(Previous { to_world: clip_to_world, near, camera, path });
        }
        let output = pass.images.output.clone();
        let reflection_cells = pass.cache.as_ref().filter(|_| caches).map(|c| c.cells.clone());
        let reflection_flags = u32::from(reflection_cells.is_some()) << 1
            | u32::from(self.experiments.enhanced_windows) << 2
            | (bounces << 8);
        let reflection_bounce = [
            self.experiments.bounce_light_strength,
            self.experiments.bounce_light_floor,
            self.experiments.bounce_light_sun,
            night_blend,
        ];
        self.bounce = Some(pass);
        self.bind_bounce_light(Some(output));
        self.sync_reflection_light_cache(reflection_cells.as_ref(), reflection_flags, reflection_bounce);
    }

    /// Empty the light cache and the history: what they hold belongs to places of a world that is gone.
    pub(super) fn forget_world_light(&mut self) {
        let Some(pass) = &mut self.bounce else { return };
        pass.cache = None;
        pass.previous = None;
        self.sync_reflection_light_cache(None, 0, [0.0; 4]);
    }

    /// Give the materials `output`, or the placeholder that changes nothing.
    fn bind_bounce_light(&mut self, output: Option<wgpu::TextureView>) {
        let bound = &self.shared.shadows.bounce;
        let same = match &output {
            Some(output) => bound == output,
            None => bound.texture().width() == 1,
        };
        if same {
            return;
        }
        let view = output.unwrap_or_else(|| placeholder(&self.device));
        self.shared.shadows.set_bounce(&self.device, &self.shared.glossy.material, view);
        if let Some(glossy) = &mut self.glossy {
            glossy.rebind_shadows(&self.device, &self.shared.shadows);
        }
    }
}

impl BounceLight {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32), cache: Option<&wgpu::PipelineCache>) -> Self {
        Self {
            pipelines: Pipelines::new(device, cache),
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("bounce light"),
                size: size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            images: Images::new(device, size),
            sky: sky::SkyResources::new(device, queue),
            previous: None,
            turn: 0,
            cache: None,
            no_cells: cache::placeholder(device),
            #[cfg(windows)]
            regeneration: None,
        }
    }
}
