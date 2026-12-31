//! The wgpu implementation of the renderer (Vulkan, Direct3D 12, OpenGL).

mod acquire;
mod activity;
mod adapters;
#[cfg(windows)]
mod antilag;
pub(crate) mod ao;
mod backend_impl;
mod bounce;
mod capture;
mod clip_variant;
mod contact;
mod cull;
#[cfg(test)]
mod cull_tests;
mod display;
mod display_power;
#[cfg(all(windows, feature = "streamline", streamline_sdk))]
mod dlss;
mod draw_list;
mod draw_mask;
mod dx12_compiler;
#[cfg(test)]
mod effect_shadow_tests;
mod effects;
mod errors;
#[cfg(windows)]
mod ffx;
mod filtering;
#[cfg(test)]
mod flame_tests;
mod frame;
mod frame_globals;
mod glossy;
#[cfg(test)]
mod haze_tests;
#[cfg(test)]
mod hdr_tests;
#[cfg(test)]
mod headless_tests;
mod init;
mod instances;
mod lamp_glare;
#[cfg(test)]
mod lean_tests;
#[cfg(test)]
mod light_fog_view_tests;
mod memory_report;
mod meshes;
mod normal;
mod output;
mod parallel;
#[cfg(test)]
mod parity;
mod pending;
mod pipeline_cache;
mod pipelines;
mod planar;
#[cfg(test)]
mod planar_tests;
mod post;
mod prewarm;
#[cfg(test)]
mod prewarm_bench;
#[cfg(test)]
mod prewarm_tests;
mod projected;
mod queued;
mod ray_reflections;
mod ray_shader;
mod ray_shadows;
mod redirects;
mod reflection_queue;
mod reflection_store;
#[cfg(test)]
mod reflection_store_tests;
#[cfg(test)]
mod reflection_tests;
mod reflections;
mod resources;
mod reuse;
mod scene_pass;
mod shadow_resolve;
mod shadows;
mod sized;
mod sky;
mod slots;
mod spare_output;
mod spatial_aa;
mod sun_glare;
#[cfg(test)]
mod sun_shaft_tests;
pub(crate) mod surface;
pub(crate) mod surface_layers;
mod targets;
mod temporal;
#[cfg(test)]
mod temporal_tests;
#[cfg(test)]
mod test_support;
mod texture_resize;
mod textures;
mod thread_priority;
mod timing;
mod ui;
mod upscale;
mod variants;
mod view_capture;
#[cfg(test)]
mod view_capture_tests;
mod window;
mod world_light;
#[cfg(test)]
mod world_material_tests;

pub use adapters::available_apis;
pub use errors::{on_out_of_memory, simulate_out_of_memory};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::{RenderError, RendererOptions, clamp_render_scale, scaled_size};
use targets::{HDR_FORMAT, SceneInputs, SceneTargets};

pub struct Renderer {
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    dlss: Option<dlss::Runtime>,
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    presentation: dlss::presentation::Presentation,
    adapter: wgpu::Adapter,
    display: display::Display,
    output: output::Output,
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_info: wgpu::AdapterInfo,
    supports_bc: bool,
    /// Who this renderer is and what it can run, for the [`RenderBackend`](blackbox_gfx::RenderBackend) impl.
    info: blackbox_gfx::BackendInfo,
    caps: blackbox_gfx::Capabilities,
    /// The effective settings as last returned by `apply_graphics`.
    graphics: blackbox_gfx::GraphicsSettings,
    /// Finished captures nobody has polled for yet.
    captures: capture::Captures,
    /// The rear-view mirror's off-screen picture and its readback, kept for the next capture of the same size.
    view_capture: Option<view_capture::ViewCapture>,
    /// What the scene is drawn into: the surface itself, or an offscreen image at the internal render size.
    targets: SceneTargets,
    /// The format of the offscreen image when a pass needs HDR: `Rgba16Float`, or the surface format.
    hdr_format: wgpu::TextureFormat,
    post: post::PostChain,
    reflections: Option<reflections::ReflectionCapture>,
    pending_reflections: Option<reflection_queue::Pending>,
    projected: Option<projected::ProjectedCapture>,
    planar_receivers: Vec<usize>,
    surface_water: blackbox_gfx::SurfaceWater,
    experiments: blackbox_gfx::RenderExperiments,
    road_looks: [blackbox_gfx::RoadLook; blackbox_gfx::MAX_ROAD_LOOKS],
    sheltered_roads: Vec<blackbox_gfx::ShelteredRoad>,
    experiment_stats: blackbox_gfx::ExperimentStats,
    shadows: Option<shadows::Shadows>,
    local_shadows: Option<shadows::local::Local>,
    local_lights: Vec<blackbox_gfx::LocalLight>,
    night_blend: Option<f32>,
    smaa: Option<spatial_aa::SpatialAa>,
    shadow_casters: Option<Vec<blackbox_gfx::Instance>>,
    ao: Option<ao::AmbientOcclusion>,
    effect_motion: Option<temporal::EffectMotion>,
    contact: Option<contact::Contact>,
    ray_shadows: Option<ray_shadows::RayShadows>,
    bounce: Option<bounce::BounceLight>,
    cascade_resolve: Option<shadow_resolve::Resolve>,
    lamp_glare: lamp_glare::Pass,
    sun_glare: Option<sun_glare::Pass>,
    sun_glare_state: Option<blackbox_gfx::SunGlare>,
    surfaces: Option<surface::Surfaces>,
    /// The surfaces while the screen shows no camera view.
    resting_surfaces: Option<surface::Surfaces>,
    reuse_prepass_depth: bool,
    timing: Option<timing::Timing>,
    performance: blackbox_gfx::FramePerformance,
    activity: activity::Monitor,
    render_scale: f32,
    upscale: upscale::Upscale,
    /// The jitter, motion vectors and history of the temporal upscaler (FSR 3).
    temporal: temporal::Temporal,
    /// AMD's FidelityFX upscaler, where this adapter and this folder have it.
    #[cfg(windows)]
    ffx: Option<ffx::Runtime>,
    /// AMD Ray Regeneration for the bounced light, looked up when first asked for.
    #[cfg(windows)]
    regeneration: ffx::Regeneration,
    /// AMD Anti-Lag 2, where the driver has it.
    #[cfg(windows)]
    anti_lag: Option<antilag::AntiLag>,
    shared: resources::Shared,
    pipelines: pipelines::Pipelines,
    /// Builds the pipelines of the scene's shaders, on threads of its own for those that may wait.
    builder: variants::Builder,
    /// Texture bind groups. Slot 0 is the white fallback.
    textures: slots::Slots<wgpu::BindGroup>,
    texture_views: std::collections::HashMap<usize, wgpu::TextureView>,
    texture_scrolls: std::collections::HashMap<usize, wgpu::Buffer>,
    /// The values in `texture_scrolls`: UV offset and variation code.
    texture_params: std::collections::HashMap<usize, [f32; 4]>,
    meshes: slots::Slots<meshes::GpuMesh>,
    instances: instances::InstanceBuffer,
    effects: effects::Effects,
    /// The falling rain, drawn over the upscaled picture.
    rain: blackbox_gpu_passes::RainPass,
    /// Whose light-fog state the colour view being recorded uses; `None` draws no light fog (the GPU mirror).
    fog_view: Option<blackbox_gpu_passes::FogView>,
    /// Created by the first glossy call, so a renderer that never shades anything glossy pays nothing.
    glossy: Option<glossy::Glossy>,
    sky: Option<sky::Sky>,
    normal: Option<normal::Normal>,
    ray_reflections: Option<ray_reflections::Scene>,
    window: Option<window::Window>,
    ui: ui::Ui,
    /// Texture slot -> slot drawn in its place (animated textures).
    redirects: redirects::Redirects,
    /// The colour pass's draws, bucketed by pipeline. Rebuilt by each scene pass; kept for its capacity.
    draw_list: draw_list::DrawList,
    /// The driver's pipeline cache (Vulkan), which every pipeline built by this renderer takes.
    pipeline_cache: Option<wgpu::PipelineCache>,
    /// The file `pipeline_cache` is saved to, when `RendererOptions::pipeline_cache_dir` gave a directory.
    pipeline_cache_path: Option<std::path::PathBuf>,
    /// The save that runs beside the frames, if one was started.
    pipeline_cache_save: Option<std::thread::JoinHandle<()>>,
    /// Frames drawn so far. The pipeline cache is saved once the first ones have built their pipelines.
    frames: u32,
    /// What the last [`Renderer::prewarm`] built for, so asking again with nothing changed does nothing.
    prewarmed: Option<prewarm::Warmed>,
    /// The glossy screen-reflection control is known to hold "off" (set by the scene views that draw without
    /// screen reflections), so they skip rewriting it. A screen-reflection capture clears this.
    screen_control_off: bool,
    /// Captures recorded before the frame that go out in its submission (see `queued.rs`).
    queued_captures: queued::QueuedCaptures,
    /// The window had no image for the last frame (minimised, resized): the next one acquires before recording.
    surface_missed: bool,
    /// Where frames go while the display is off.
    spare_output: Option<spare_output::SpareOutput>,
    /// The kept scene image a still frame shows again (`reuse.rs`).
    reuse: reuse::Reuse,
}

impl Renderer {
    /// Reuse the AO/contact prepass depth in the colour pass (enabled by default).
    /// Disabling provides a reference render path for image comparisons and profiling.
    pub fn set_prepass_depth_reuse(&mut self, enabled: bool) {
        self.reuse_prepass_depth = enabled;
    }
    /// Create a renderer drawing into `window`, which is `size` pixels (width, height) now.
    ///
    /// `window` is anything with raw window and display handles, such as a winit window in an
    /// `Arc`. `display` is the event loop's display handle (needed by OpenGL on Wayland/X11); pass
    /// the window itself if there is nothing better.
    pub fn new<W>(
        window: W,
        size: (u32, u32),
        display: impl HasDisplayHandle + std::fmt::Debug + Send + Sync + 'static,
        options: RendererOptions,
    ) -> Result<Self, RenderError>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        init::create(window, size, display, options)
    }

    /// Create a renderer with no window or surface: frames are drawn into an off-screen texture of `size`
    /// pixels (width, height), so tests and tools run on a machine without a display. Everything but
    /// presenting works as in [`Self::new`]: [`Self::render`] draws into that texture and
    /// [`Self::capture`] (or `request_capture`) reads a frame back. The texture's format is
    /// `Rgba8Unorm`. Set [`RendererOptions::force_fallback_adapter`] to pick a software adapter such
    /// as lavapipe.
    /// DLSS is not offered offscreen: Streamline requires swapchain presentation on every frame.
    pub fn headless(size: (u32, u32), options: RendererOptions) -> Result<Self, RenderError> {
        init::create_headless(size, options)
    }

    /// "GPU name (backend)" for logs and the window title.
    pub fn adapter_summary(&self) -> String {
        format!("{} ({:?})", self.adapter_info.name, self.adapter_info.backend)
    }

    /// Whether DXT (BC1â€“3) textures can be uploaded without CPU decoding.
    pub fn supports_bc(&self) -> bool {
        self.supports_bc
    }

    /// Follow a new surface size: the surface and the scene targets (at the current render scale)
    /// are recreated.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.suspend(&self.device);
        }
        self.output.resize(&self.device, (width, height));
        self.refresh_display(true);
        self.refresh_targets();
    }

    /// Draw the scene at `scale` times the surface size per axis (clamped to
    /// [`MIN_RENDER_SCALE`](crate::MIN_RENDER_SCALE)..=[`MAX_RENDER_SCALE`](crate::MAX_RENDER_SCALE);
    /// 1.0 is native) and resolve it to the surface. The UI always draws at surface resolution.
    pub fn set_render_scale(&mut self, scale: f32) {
        let scale = clamp_render_scale(scale);
        if scale == self.render_scale {
            return;
        }
        self.render_scale = scale;
        self.sync_upscale_passes();
    }

    /// What shortens the latency now, for the reports of the game.
    fn latency_note(&self) -> &'static str {
        #[cfg(windows)]
        if self.anti_lag.as_ref().is_some_and(|anti_lag| anti_lag.on) {
            return "AMD Anti-Lag 2 is on";
        }
        ""
    }

    /// The current render scale (after clamping).
    pub fn render_scale(&self) -> f32 {
        self.render_scale
    }

    /// The internal size (width, height) the scene is drawn at: the surface size times the render scale.
    pub fn render_size(&self) -> (u32, u32) {
        self.targets.size()
    }

    /// The size (width, height) of the surface the frame is presented to.
    pub fn surface_size(&self) -> (u32, u32) {
        self.output.size()
    }

    /// Whether the scene uses a 16-bit float target (effects or HDR output).
    /// This alone does not establish HDR presentation; use [`Self::display_status`].
    pub fn is_hdr(&self) -> bool {
        self.targets.color_format() == HDR_FORMAT
    }

    /// Whether the scene is drawn straight into the surface. That is the case while no post effect or
    /// upscaler runs and the render scale gives the surface's own size: there is then no offscreen colour
    /// image and no resolve copy, only a depth buffer.
    pub fn draws_directly(&self) -> bool {
        self.targets.offscreen().is_none()
    }

    /// The post-process passes that run each frame, in order. The last one writes the output; the built-in
    /// output copy that follows them is not listed. They only run while the scene is drawn offscreen
    /// ([`Self::draws_directly`] is false).
    pub fn post_passes(&self) -> Vec<&'static str> {
        self.post.names()
    }

    /// Where a scene for an `output`-sized image is drawn, given the render scale and the passes in the chain.
    /// `onscreen` is false for a capture, which a temporal upscaler cannot work on (no history): it is drawn at
    /// the output size and goes through the other passes alone.
    fn scene_plan(&self, output: (u32, u32), onscreen: bool) -> targets::ScenePlan {
        self.scene_plan_for_format(output, onscreen, self.output.format())
    }

    fn scene_plan_for_format(
        &self,
        output: (u32, u32),
        onscreen: bool,
        format: wgpu::TextureFormat,
    ) -> targets::ScenePlan {
        let temporal = self.post.has_temporal() && onscreen;
        let render = match self.post.has_temporal() && !onscreen {
            true => output,
            false => scaled_size(output, self.render_scale),
        };
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        let render = match temporal && self.upscaler() == crate::Upscaler::Dlss {
            true => {
                dlss::render_size(self.graphics.upscale_quality, output, self.graphics.dlss_model).unwrap_or(render)
            }
            false => render,
        };
        targets::plan_scene(&SceneInputs {
            output,
            render,
            passes: self.post.has_passes()
                || self.experiments.screen_reflections
                || self.experiments.enhanced_wet_surfaces,
            hdr: self.post.effect_settings().needs_hdr() || self.post.display.is_some(),
            temporal,
            motion_blur: self.post.has_motion_blur() && onscreen,
            surface_format: format,
            hdr_format: self.hdr_format,
        })
    }

    /// Recreate the scene targets when the surface size, the render scale or the passes in the chain
    /// ask for different ones, and free the post chain's images when the scene goes straight to the surface.
    fn refresh_targets(&mut self) {
        // A resize, a new chain or new settings: whatever image was kept no longer shows what a frame would draw.
        self.touch_scene();
        let plan = self.scene_plan(self.surface_size(), true);
        if self.targets.matches(&plan) {
            return;
        }
        // Streamline may still use the old depth and motion images during asynchronous present.
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.suspend(&self.device);
        }
        self.targets = SceneTargets::new(&self.device, &plan);
        self.temporal.stop();
        if plan.direct {
            self.post.release_scratch();
        }
    }

    /// Turn vertical sync on or off without recreating the renderer.
    pub fn set_vsync(&mut self, vsync: bool) {
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.suspend(&self.device);
        }
        self.output.set_vsync(&self.device, vsync);
    }

    pub fn aspect_ratio(&self) -> f32 {
        let (width, height) = self.output.size();
        width as f32 / height.max(1) as f32
    }

    /// Live meshes and textures (for stats overlays and leak checks).
    pub fn resource_counts(&self) -> (usize, usize) {
        (self.meshes.len(), self.textures.len())
    }

    fn resource_stats(&self) -> blackbox_gfx::RenderStats {
        blackbox_gfx::RenderStats {
            meshes: self.meshes.len(),
            textures: self.textures.len(),
            effect_capacities: self.effect_capacities(),
            streak_capacity: self.streak_capacity(),
        }
    }
}
