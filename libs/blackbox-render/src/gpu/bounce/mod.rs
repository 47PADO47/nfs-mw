//! RT global illumination. Performance samples a rolling probe grid. Quality traces from visible surfaces.
//!
//! The scene's ambient light is one authored colour, the same under a bridge and on open ground. This pass measures
//! what reaches each surface instead. In Quality mode one ray per half-resolution pixel and frame is shaded like the
//! screen shows it (`bounce_trace.wgsl`). History and a few surface-aware blurs smooth it, and the result is written
//! at full resolution as a factor on the authored ambient light (`bounce_denoise.wgsl`): one in open surroundings,
//! below one where they block the sky, tinted and above one beside sunlit or lamp-lit surfaces. The materials read it
//! with `bounce_light` in `shadow_receiver.wgsl`.
mod images;
mod pipelines;
#[cfg(test)]
mod tests;

use blackbox_gfx::{BounceLightMode, FrameParams, Projection};
use glam::{Mat4, Vec3};

use super::Renderer;
use images::Images;
pub(super) use images::placeholder;
use pipelines::Pipelines;

/// How far a ray looks, in metres. Beyond it the surroundings count as open.
const REACH: f32 = 90.0;
/// How far a ray starts off its surface, in metres.
const BIAS: f32 = 0.015;
/// Rays per pixel of a picture that no history smooths.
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
}

/// The frame before, for reprojection.
#[derive(Clone, Copy)]
struct Previous {
    to_world: Mat4,
    near: f32,
}

pub(super) struct BounceLight {
    pipelines: Pipelines,
    params: wgpu::Buffer,
    images: Images,
    previous: Option<Previous>,
    /// Camera at the last successful grid update. Invalid after a break in the main view.
    grid_camera: Option<Vec3>,
    turn: u32,
}

impl Renderer {
    /// Drop the old field or history immediately, even when switching on a loading screen.
    pub(super) fn reset_bounce_if_changed(&mut self, previous: BounceLightMode) {
        if previous != self.experiments.bounce_light {
            self.bounce = None;
            self.bind_bounce_light(None);
        }
    }

    pub(super) fn bounce_light_active(&self, frame: &FrameParams) -> bool {
        self.experiments.bounce_light.enabled() && self.ray_reflections.is_some() && self.screen_lighting_active(frame)
    }

    /// Trace and smooth this frame's bounce light. `still` marks a picture drawn between the window's frames: it
    /// takes more rays in Quality and fills the entire grid in Performance.
    pub(super) fn encode_bounce_light(&mut self, encoder: &mut wgpu::CommandEncoder, frame: &FrameParams, still: bool) {
        let inputs = self.bounce_light_active(frame).then_some(self.surfaces.as_ref()).flatten();
        let (Some(surfaces), Projection::PerspectiveInfiniteReverse { near, fov_y, .. }) = (inputs, frame.projection)
        else {
            match self.screen_lighting_active(frame) {
                true => self.bounce = None,
                false => self.bounce.iter_mut().for_each(|pass| {
                    pass.previous = None;
                    pass.grid_camera = None;
                }),
            }
            self.bind_bounce_light(None);
            return;
        };
        let _scope = blackbox_trace::scope("Renderer CPU: bounce light");
        let targets = &surfaces.targets;
        let size = targets.size;
        let cache = self.pipeline_cache.as_ref();
        let grid = self.experiments.bounce_light == BounceLightMode::Performance;
        let mut pass = self.bounce.take().unwrap_or_else(|| BounceLight::new(&self.device, size, cache, grid));
        if pass.images.size != size {
            pass.images = Images::new(&self.device, size);
            pass.previous = None;
        }
        let motion = self.effect_motion.as_ref().filter(|m| m.can_reproject && !still);
        let previous = pass.previous.filter(|_| motion.is_some());
        let jitter = motion.map_or(glam::Vec2::ZERO, |m| m.jitter_delta);
        let clip_to_world = self.world_to_clip(frame).inverse();
        let sun = (-frame.light_dir).normalize_or_zero();
        let light = frame.surface_light;
        let ambient = light.map_or(Vec3::splat(0.35), |l| Vec3::from_array(l.ambient));
        let direct = light.map_or(Vec3::splat(0.65), |l| Vec3::from_array(l.diffuse));
        let night = Vec3::ONE.lerp(
            Vec3::new(0.30, 0.35, 0.45),
            self.night_blend.unwrap_or(f32::from(self.experiments.experimental_night)),
        );
        let half = Images::half(size);
        let rays = match still {
            true => STILL_RAYS,
            false => 1,
        };
        let rt = self.ray_reflections.as_ref().expect("active ray scene");
        let refill = match grid {
            true => pass.advance_grid(encoder, frame, still, rt.complete),
            false => {
                pass.turn = (pass.turn + 1) & 4095;
                false
            }
        };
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
            sampling: [jitter.x, jitter.y, pass.turn as f32, rays as f32],
        };
        self.queue.write_buffer(&pass.params, 0, bytemuck::bytes_of(&params));
        let sources = pipelines::Sources {
            params: &pass.params,
            surfaces: targets,
            motion: self.effect_motion.as_ref().map(|m| &m.view),
            images: &pass.images,
            shadows: &self.shared.shadows,
            refill,
        };
        pass.pipelines.encode(&self.device, encoder, &sources, rt);
        if !still {
            pass.images.swap();
            pass.previous = Some(Previous { to_world: clip_to_world, near });
        }
        let output = pass.images.output.clone();
        self.bounce = Some(pass);
        self.bind_bounce_light(Some(output));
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
    /// On a cut, fill all cells before lookup. During travel only newly exposed slabs need extra rays.
    /// Pause the probe clock while the ray scene is incomplete, keeping valid samples at their world addresses.
    fn advance_grid(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &FrameParams,
        still: bool,
        complete: bool,
    ) -> bool {
        let eye = frame.camera_position;
        let reset = still || frame.camera_cut || self.grid_camera.is_none_or(|old| eye.distance_squared(old) > 144.0);
        if reset {
            self.pipelines.cut(encoder);
            self.grid_camera = None;
        }
        if !complete {
            return false;
        }
        let refill = self.grid_camera.is_none_or(|old| {
            // Match the three levels and the fractional origin in bounce_grid.wgsl.
            [1.0, 3.0, 9.0].into_iter().any(|spacing| {
                let center = |p: Vec3| (p / spacing - Vec3::new(0.39, 0.23, 0.47)).floor();
                center(old) != center(eye)
            })
        });
        self.grid_camera = (!still).then_some(eye);
        self.turn = (self.turn + 1) % 12288;
        refill
    }

    fn new(device: &wgpu::Device, size: (u32, u32), cache: Option<&wgpu::PipelineCache>, grid: bool) -> Self {
        Self {
            pipelines: Pipelines::new(device, cache, grid),
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("bounce light"),
                size: size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            images: Images::new(device, size),
            previous: None,
            grid_camera: None,
            turn: 0,
        }
    }
}
