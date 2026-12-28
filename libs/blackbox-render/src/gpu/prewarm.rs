//! Building the pipelines ahead of the first frame that needs them.
//!
//! Pipelines, shader modules and the glossy resources are created lazily, inside the frame that first draws with
//! them, so the first frames of a scene (and the first frame after a settings change) stall for hundreds of
//! milliseconds. [`Renderer::prewarm`] runs the frame's own code once over an empty scene, into a throw-away image
//! of the output's format and size. Every lazy cache the frame fills (scene pipelines per colour format, the sky,
//! normal and window families, the effect layer, the shadow, depth-prepass, AO, contact and screen-reflection
//! passes, the post chain, the upscaler, SMAA, the UI) is then filled exactly as a real frame would fill it, with
//! no second code path to keep in step. The environment cube capture is warmed the same way.
//!
//! Most of that work, with a cold driver cache, is compiling the scene, glossy, normal and window pipelines for each
//! format a scene pass draws into: up to two seconds per variant. Those that the meshes made so far use are built first,
//! on every core, so the frame that follows finds them built. A window's renderer leaves the others to threads that
//! yield to the game (see [`super::variants`]), and so are those of a mesh that is made later.
//!
//! What it cannot know: pipelines for outputs it is never asked to draw (the rear-view mirror's RGBA8 picture
//! with its own post chain, screenshots, the projected-reflection blur) and anything that depends on resources
//! created after the call; call it again then, it only does the missing work.

use std::time::Instant;

use blackbox_gfx::{
    Fog, FrameParams, GraphicsSettings, Instance, Projection, ReflectionQuality, ReflectionScene, RenderExperiments,
    reflection::ALL_FACES,
};
use glam::{Mat4, Vec3};

use super::{Renderer, output::Output};

/// The format the reflection and projected captures draw into.
const CAPTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// What a prewarm was done for. A second call with the same state has nothing left to build.
#[derive(PartialEq)]
pub(super) struct Warmed {
    graphics: GraphicsSettings,
    experiments: RenderExperiments,
    output_format: wgpu::TextureFormat,
    scene_format: wgpu::TextureFormat,
    /// Whether the glossy state, the sky, the normal and the window families exist: each adds pipelines.
    families: [bool; 4],
}

impl Renderer {
    /// Build ahead of time what the next frames would build on first use, for the current effective settings,
    /// experiments and the resources created so far. Idempotent: with nothing changed since the last call it
    /// returns at once. It also creates the glossy state (see [`Self::glossy_in_use`]), which a scene that shades
    /// cars glossy needs anyway.
    pub fn prewarm(&mut self) {
        if self.prewarmed.as_ref() == Some(&self.warm_key()) {
            self.builder.build_marked();
            return;
        }
        let _trace = blackbox_trace::scope("Renderer: prewarm pipelines");
        let started = Instant::now();
        self.ensure_glossy();
        self.ui.use_format(&self.device, self.output.format());
        let frame = self.warm_params();
        let formats = self.scene_formats();
        if let Output::Window { .. } = &self.output {
            super::pipelines::mark_usual(&mut self.builder);
        }
        self.warm_formats(&formats, &frame);
        self.warm_clip_variants();
        self.builder.build_marked();
        self.warm_frame(&frame);
        self.warm_captures(&frame);
        self.prepare_lamp_maps();
        self.prepare_sun_glare();
        // Captures leave their own format selected; the next scene pass selects its format again, but keep the
        // state a frame expects anyway.
        let scene_format = self.targets.color_format();
        self.pipelines.use_format(&mut self.builder, scene_format, self.glossy.is_some());
        self.effects.use_format(&self.device, scene_format);
        // It starts to rain in the middle of a drive.
        self.rain.use_format(&self.device, scene_format);
        self.post.warm_distortion(&self.device, &[self.output.format(), scene_format]);
        if let Output::Window { .. } = &self.output {
            self.builder.build_rest();
        }
        self.prewarmed = Some(self.warm_key());
        log::info!("renderer: prewarmed pipelines in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
    }

    /// [`Self::prewarm`] for a renderer that presents to a window. Headless renderers (tests, tools) are driven
    /// explicitly, so a settings change does not run a frame behind their back.
    pub(super) fn prewarm_windowed(&mut self) {
        let Output::Window { .. } = &self.output else { return };
        self.prewarm();
    }

    /// Whether a window's frame finds every pipeline its meshes draw with.
    pub(super) fn pipelines_ready(&mut self) -> bool {
        let Output::Window { .. } = &self.output else { return true };
        self.warm_families();
        self.builder.ready()
    }

    /// Before a window's frame: what came since the last one gets its pipelines all at once.
    pub(super) fn warm_new(&mut self) {
        let Output::Window { .. } = &self.output else { return };
        self.warm_families();
        self.builder.before_frame();
    }

    /// The world's own materials get their tables, for every format they are drawn into, when a scene brought the first.
    fn warm_families(&mut self) {
        let families = self.warm_key().families;
        let Some(warmed) = self.prewarmed.as_mut().filter(|warmed| warmed.families != families) else { return };
        warmed.families = families;
        let (formats, frame) = (self.scene_formats(), self.warm_params());
        self.warm_formats(&formats, &frame);
        let format = self.targets.color_format();
        self.pipelines.use_format(&mut self.builder, format, self.glossy.is_some());
        self.effects.use_format(&self.device, format);
    }

    pub(super) fn warm_key(&self) -> Warmed {
        Warmed {
            graphics: self.graphics,
            experiments: self.experiments,
            output_format: self.output.format(),
            scene_format: self.targets.color_format(),
            families: [self.glossy.is_some(), self.sky.is_some(), self.normal.is_some(), self.window.is_some()],
        }
    }

    /// The formats the frame's scene passes draw into: the scene's own, and the captures' when a capture runs.
    fn scene_formats(&self) -> Vec<wgpu::TextureFormat> {
        let scene = self.targets.color_format();
        let captures = self.graphics.reflections != ReflectionQuality::Off
            || (self.experiments.original_world_materials && self.caps.projected_reflections && self.normal.is_some());
        match captures && scene != CAPTURE_FORMAT {
            true => vec![scene, CAPTURE_FORMAT],
            false => vec![scene],
        }
    }

    /// A valid perspective view of nothing: it takes every screen-space path (AO, contact, reflections) a
    /// perspective frame takes, and `camera_cut` keeps any history from the frame out of the next real one.
    fn warm_params(&self) -> FrameParams {
        let (width, height) = self.surface_size();
        FrameParams {
            view: Mat4::IDENTITY,
            projection: Projection::PerspectiveInfiniteReverse {
                fov_y: 1.0,
                aspect: width as f32 / height.max(1) as f32,
                near: 0.1,
            },
            camera_position: Vec3::ZERO,
            light_dir: Vec3::new(0.3, 0.4, -0.8).normalize(),
            clear_color: [0.0; 3],
            fog: Some(Fog { start: 50.0, end: 500.0 }),
            scattering: None,
            surface_light: None,
            camera_cut: true,
            shadow_tuning: None,
        }
    }

    /// One whole frame of an empty scene into a throw-away image of the output's format and size, without
    /// presenting it and without the GPU timing or the temporal history noticing. DLSS itself is not asked for
    /// anything: its pass only copies.
    fn warm_frame(&mut self, frame: &FrameParams) {
        // Frame generation may still read the last frame's depth and motion, which this frame would draw over.
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.presentation.status.generation_active {
            return;
        }
        let size = self.surface_size();
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("prewarm output"),
            size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.output.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let timing = self.timing.take();
        self.post.set_warming(true);
        self.submit_frame(None, &view, size, frame, &[]);
        self.post.set_warming(false);
        self.timing = timing;
        self.temporal.stop();
    }

    /// The environment cube capture (six scene passes) when reflections are on, else the
    /// scene pipelines the projected capture draws with when the world uses authored reflective materials.
    fn warm_captures(&mut self, frame: &FrameParams) {
        // The warm capture is submitted on its own: a capture queued for the frame goes first, in recording order.
        self.flush_captures();
        let quality = self.graphics.reflections;
        if quality != ReflectionQuality::Off && self.reflections.is_none() {
            let nothing: &[Instance] = &[];
            let mut encoder =
                self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("prewarm capture") });
            self.capture_reflections(
                Some(ReflectionScene {
                    sun_shadows: false,
                    fade_distance: None,
                    origin: Vec3::ZERO,
                    quality,
                    frame: *frame,
                    faces: [nothing; 6],
                    refresh: ALL_FACES,
                }),
                Some(&mut encoder),
            );
            // The faces recorded on worker threads wait as queued captures and go first.
            self.submit_after_captures(encoder.finish());
            // The capture is kept, so the first real one reuses it, but it is empty: glossy surfaces keep the
            // static environment until a real capture replaces it.
            if let Some(glossy) = self.glossy.as_mut() {
                glossy.restore_environment(&self.queue);
            }
            return;
        }
        let projected =
            self.experiments.original_world_materials && self.caps.projected_reflections && self.normal.is_some();
        if projected {
            self.warm_formats(&[CAPTURE_FORMAT], frame);
        }
    }

    /// The clip-plane variants a planar-reflection capture draws with (see [`Self::select_clip_variant`]). A planar
    /// capture needs projected captures, reflections on and the HDR scene format, so the variants are built, in that
    /// format only, just when all three hold; every other renderer never compiles them. The first frames may have no
    /// such view, so they are the first to be built after everything else. The game's captures hold a car over a floor,
    /// so the scenery and window families are left to a capture that draws them.
    fn warm_clip_variants(&mut self) {
        let planar = self.caps.projected_reflections
            && self.graphics.reflections != ReflectionQuality::Off
            && self.hdr_format == super::targets::HDR_FORMAT;
        if !planar {
            return;
        }
        self.pipelines.use_clip(true);
        self.pipelines.use_format(&mut self.builder, super::targets::HDR_FORMAT, self.glossy.is_some());
        self.pipelines.use_clip(false);
    }

    /// The tables a scene pass into each of `formats` makes on its first use, without drawing. The sky and the effects
    /// have few pipelines and build them here.
    fn warm_formats(&mut self, formats: &[wgpu::TextureFormat], frame: &FrameParams) {
        let (device, queue) = (&self.device, &self.queue);
        let cache = self.pipeline_cache.as_ref();
        let scene_format = self.targets.color_format();
        self.effects.prepare_formats(device, formats);
        for &format in formats {
            self.pipelines.use_format(&mut self.builder, format, self.glossy.is_some());
            if let Some(sky) = &mut self.sky {
                sky.prepare(device, queue, format, cache);
            }
            if let Some(normal) = &mut self.normal {
                let dry = (Default::default(), Default::default(), &Default::default(), &[][..]);
                normal.prepare((device, queue), (format, format == scene_format), frame, &mut self.builder, cache, dry);
            }
            if let Some(window) = &mut self.window {
                window.prepare(device, format, &mut self.builder, cache);
            }
            self.effects.use_format(device, format);
        }
    }
}
