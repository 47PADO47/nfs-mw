//! Drawing a frame: the scene straight into the surface, or into an offscreen image that the
//! post-process chain then writes to the surface, then the UI over it. The surface image is acquired as late as the
//! frame allows (see `acquire.rs`).

use super::Renderer;
use super::acquire::{Acquired, FrameOutput, Recorded};
use super::draw_list::DrawList;
use super::draw_list::instance_view::upload_view;
use super::pipelines::BLEND_ORDER;
use super::post::PassContext;
use super::reflections::{CaptureKind, CaptureView};
use super::scene_pass::{PreparedView, begin_pass};
use super::targets::SceneTargets;
use super::timing::pair;
use crate::{FrameParams, Instance, RenderError, Shading};
impl Renderer {
    /// Draw `instances` and present. Returns `Ok(false)` when the frame was skipped
    /// (window minimised or the surface had to be reconfigured). A headless renderer draws into its
    /// output texture and always returns `Ok(true)`.
    ///
    /// Instances of the same mesh should be adjacent: each run becomes one instanced draw per range.
    pub fn render(&mut self, frame: &FrameParams, instances: &[Instance]) -> Result<bool, RenderError> {
        let _trace = blackbox_trace::scope("Renderer: frame");
        // Drop the sender on a skipped frame. A later scene must never satisfy this request.
        let copy = self.captures.output.take();
        self.refresh_display(false);
        self.warm_new();
        // A still frame shows the kept scene image and draws only the UI (`reuse.rs`).
        let reuse = self.begin_reuse();
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.render_start();
            self.prepare_generation(frame);
        }
        // The window's image is acquired once the work for the renderer's own images is recorded when the frame
        // allows it (see `acquire.rs`), else now, before anything is recorded.
        let late = !reuse && self.acquires_late();
        let early = match late {
            true => None,
            false => match self.acquire_output()? {
                Some(acquired) => Some(acquired),
                None => {
                    self.submit_skipped();
                    return Ok(false);
                }
            },
        };
        let submit_started = std::time::Instant::now();
        let output = match &early {
            Some(acquired) => FrameOutput::View(acquired.view()),
            None => FrameOutput::Surface,
        };
        let recorded = match (reuse, early.as_ref()) {
            // A still frame acquires first (`late` is off for it) and shows the kept image under the UI.
            (true, Some(acquired)) => {
                self.submit_reuse(acquired.view(), self.surface_size());
                Recorded::Given
            }
            _ => self.record_frame(None, output, self.surface_size(), frame, instances)?,
        };
        self.end_reuse();
        let presented = match recorded {
            Recorded::Given => early,
            Recorded::Acquired(acquired) => Some(acquired),
            Recorded::Skipped => return Ok(false),
        };
        if let (Some(send), Some(image)) = (copy, presented.as_ref()) {
            let _ = send.send(self.stage_output(image.view().texture()));
        }
        // A late acquire waited in the middle of the recording; that wait is not recording time.
        let waited = match late {
            true => self.performance.acquire_wait_ms,
            false => 0.0,
        };
        self.performance.cpu_render_ms = (submit_started.elapsed().as_secs_f32() * 1000.0 - waited).max(0.0);
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.marker(3);
            self.presentation.marker(4);
        }
        let present_started = std::time::Instant::now();
        let _present_trace = blackbox_trace::scope("Wait: present / FG dispatch");
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if let super::output::Output::Window { dx12: Some(native), config, .. } = &self.output {
            native.present(
                &self.device,
                &self.queue,
                matches!(config.present_mode, wgpu::PresentMode::AutoVsync | wgpu::PresentMode::Fifo),
            )?;
        }
        #[cfg(feature = "presented-frames")]
        if let Some(output) = &presented {
            self.save_presented(output.view().texture(), frame, reuse);
        }
        match presented.and_then(Acquired::into_surface) {
            Some(t) => self.queue.present(t),
            // Nothing presents a headless frame, so let the device retire finished work itself.
            None => drop(self.device.poll(wgpu::PollType::Poll)),
        }
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.marker(5);
            self.presentation.finish();
        }
        self.performance.present_wait_ms = present_started.elapsed().as_secs_f32() * 1000.0;
        self.performance.rendered_frames += 1;
        self.count_frame();
        Ok(true)
    }

    /// Record the post-process chain: the scene image of `targets` (default: the window's) to `output`,
    /// which is `size` pixels in the surface format. A scene drawn straight into `output` has no chain.
    pub(super) fn encode_post(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (targets, frame): (Option<&SceneTargets>, &FrameParams),
        output: &wgpu::TextureView,
        size: (u32, u32),
        secondary_view: bool,
    ) {
        let _trace = blackbox_trace::scope("Renderer CPU: post-processing / upscaling");
        let drawn = targets.unwrap_or(&self.targets).offscreen().map(|scene| (scene.size, scene.color_format));
        let upscaled = self.temporal.current().is_some() && self.post.has_temporal();
        let (rain_size, rain_format) = match drawn {
            Some((_, format)) if upscaled => (size, format),
            Some(scene) => scene,
            None => (size, output.texture().format()),
        };
        let raining = self.prepare_rain(targets, frame, rain_size, rain_format);
        let Some(scene) = targets.unwrap_or(&self.targets).offscreen() else {
            self.rain.draw(encoder, output, rain_format);
            return;
        };
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        let frame_generation = targets.is_none() && self.presentation.status.generation_active;
        #[cfg(not(all(windows, feature = "streamline", streamline_sdk)))]
        let frame_generation = false;
        let ctx = PassContext {
            device: &self.device,
            queue: &self.queue,
            scene,
            output_size: size,
            temporal: self.temporal.current(),
            motion: self.temporal.moving().filter(|_| targets.is_none()),
            guides: self.surfaces.as_ref().map(|s| &s.targets).filter(|t| t.material.is_some() && targets.is_none()),
            frame_generation,
            secondary_view,
            flash: self.post.exposure_flash(self.sky.as_ref().map_or(0.0, |s| s.lighting_state().lightning[3])),
            night: self.night_blend.unwrap_or(f32::from(self.experiments.experimental_night)),
            dlss_model: self.graphics.dlss_model,
            reconstruction_preset: self.graphics.ray_reconstruction.preset,
            warming: self.post.warming(),
            // Cube faces and closed parts of the frame may hold the frame's prefix, including the TLAS build.
            // Native DLSS submits this encoder itself, so it sends that prefix ahead of it.
            prefix: Some(&self.queued_captures.commands),
            rain: raining.then_some(&self.rain),
        };
        if self.experiments.lighting_debug != blackbox_gfx::LightingDebug::Off
            && self.info.api != blackbox_gfx::GraphicsApi::Gl
        {
            self.post.encode_diagnostic(&ctx, encoder, (output, output.texture().format()));
            return;
        }
        // The main view's passes are timed one by one (`timing.rs`); a secondary view would overwrite them.
        let mut timing = self.timing.as_mut().filter(|_| targets.is_none() && !secondary_view);
        let mut timer = |encoder: &mut wgpu::CommandEncoder, index: usize, name: &'static str, start: bool| {
            if let Some(timing) = timing.as_deref_mut() {
                timing.post_pass(encoder, index, name, start);
            }
        };
        self.post.encode_timed(&ctx, encoder, (output, output.texture().format()), &mut timer);
    }

    /// Record the scene into the colour and depth of `targets` (default: the window's): the offscreen
    /// image, or `output` itself when the targets are direct.
    pub(super) fn encode_scene(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        targets: Option<&SceneTargets>,
        output: &wgpu::TextureView,
        frame: &FrameParams,
        instances: &[Instance],
    ) {
        let _trace = blackbox_trace::scope("Renderer CPU: encode scene");
        let size = targets.unwrap_or(&self.targets).size();
        // Every encoder recorded with the instance store before this one has been submitted, so its slots can be
        // handed out again, except a queued capture's: the frame joins its epoch. The colour pass and camera prepass
        // use the same instance order and transforms.
        self.begin_store_epoch();
        self.upload_main_instances(instances);
        self.time(encoder, pair::RAY_SCENE, true);
        if (self.experiments.ray_road_reflections && self.road_reflections_active(frame, false))
            || self.ray_cars_active(frame)
            || self.ray_shadows_active(frame)
            || self.bounce_light_active(frame)
        {
            let _trace = blackbox_trace::scope("Renderer CPU: ray scene");
            self.prepare_ray_reflections(encoder, instances, frame);
        }
        self.time(encoder, pair::RAY_SCENE, false);
        let depth = targets.unwrap_or(&self.targets).depth_view().clone();
        let mip_bias = self.scene_mip_bias(false, targets.is_some());
        {
            let _trace = blackbox_trace::scope("Renderer CPU: surfaces / contact / ray shadows");
            self.time(encoder, pair::SURFACES, true);
            self.encode_surfaces(encoder, size, (frame, mip_bias), instances, &depth);
            self.encode_effect_motion(encoder, frame, instances);
            self.encode_contact(encoder, size, frame);
            self.time(encoder, pair::SURFACES, false);
            self.time(encoder, pair::RAY_SHADOWS, true);
            self.encode_ray_shadows(encoder, size, frame);
            self.time(encoder, pair::RAY_SHADOWS, false);
        }
        // The prepass and the cascades are each finished on a worker while the frame records on (`pending.rs`).
        self.split_frame(encoder);
        self.time(encoder, pair::SHADOWS, true);
        self.encode_shadows(encoder, frame, instances);
        self.time(encoder, pair::SHADOWS, false);
        self.split_frame(encoder);
        self.time(encoder, pair::LOCAL_SHADOWS, true);
        self.time(encoder, pair::LAMP_SHADOWS, true);
        self.encode_local_shadows(encoder, frame, instances);
        self.time(encoder, pair::LAMP_SHADOWS, false);
        self.time(encoder, pair::CASCADE_HISTORY, true);
        self.encode_cascade_history(encoder, frame);
        self.time(encoder, pair::CASCADE_HISTORY, false);
        if self.experiments.cloud_shadows
            && self.sky.as_ref().is_some_and(|sky| sky.cloud_shadow_active())
            && matches!(frame.projection, blackbox_gfx::Projection::PerspectiveInfiniteReverse { .. })
            && (-frame.light_dir).normalize_or_zero().z > 0.05
        {
            let globals = self.scene_globals(frame, None, false, false);
            let sky = self.sky.as_mut().expect("active cloud sky");
            sky.prepare(&self.device, &self.queue, self.targets.color_format(), self.pipeline_cache.as_ref());
            sky.prepare_cloud_shadow(&self.device, &self.queue, encoder, &self.shared.shadows.cloud, globals);
        }
        self.time(encoder, pair::LOCAL_SHADOWS, false);
        self.time(encoder, pair::REFLECTION_FACES, true);
        self.encode_reflections(encoder, true);
        self.encode_irradiance(encoder);
        self.time(encoder, pair::REFLECTION_FACES, false);
        {
            let _trace = blackbox_trace::scope("Renderer CPU: ambient occlusion");
            self.time(encoder, pair::AMBIENT, true);
            self.encode_ambient(encoder, frame);
            self.time(encoder, pair::AMBIENT, false);
        }
        self.time(encoder, pair::BOUNCE, true);
        self.encode_bounce_light(encoder, frame, targets.is_some());
        self.time(encoder, pair::BOUNCE, false);
        // The colour pass holds most of the frame's draws. Workers finish what comes before it and its first half, up to
        // where the material reflections break it (`encode_scene_mode`); the frame thread finishes the rest itself.
        self.split_frame(encoder);
        self.time(encoder, pair::COLOUR, true);
        self.encode_scene_mode(encoder, targets, output, frame, instances, false, None);
        let colour = targets.unwrap_or(&self.targets).offscreen().map_or(output, |off| &off.color_view).clone();
        let _trace = blackbox_trace::scope("Renderer CPU: glare / motion");
        self.encode_sun_glare(encoder, &colour, &depth, frame);
        self.encode_lamp_glare(encoder, &colour, &depth, frame);
        self.encode_motion(encoder, targets, instances);
        self.time(encoder, pair::COLOUR, false);
    }

    /// Open (`start`) or close one GPU timer pair of the frame at this point of `encoder` (`timing.rs`).
    pub(super) fn time(&mut self, encoder: &mut wgpu::CommandEncoder, pair: usize, start: bool) {
        let Some(timing) = &mut self.timing else { return };
        match start {
            true => timing.open(encoder, pair),
            false => timing.close(encoder, pair),
        }
    }

    /// Reflection views omit effects, AO and glossy draws (no reflective-object feedback). `reduced` views
    /// (the rear-view mirror) take no shadows or AO in the shader, but keep effects and glossy draws.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode_scene_mode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        targets: Option<&SceneTargets>,
        output: &wgpu::TextureView,
        frame: &FrameParams,
        instances: &[Instance],
        reduced: bool,
        capture: Option<&mut CaptureView>,
    ) {
        let _trace = blackbox_trace::scope("Renderer CPU: color view");
        // Only the main view's encoder is followed by a submission that takes the queued parts (`queued.rs`).
        let main_view = targets.is_none() && capture.is_none() && !reduced;
        let view = self.prepare_view(encoder, (targets, output), frame, instances, reduced, capture, None);
        // A reflection view draws no effects and no material reflections: its pass is recorded whole.
        if view.reflection {
            self.scene_draw().record(encoder, &view, &self.draw_list);
            let mut pass = super::glossy::screen_draw::resume(encoder, &view.target, &view.depth);
            pass.set_bind_group(0, &view.globals, &[]);
            self.effects.draw_light_lenses(&mut pass, Some(&self.shared.shadows.fallback));
            return;
        }
        let mut pass = begin_pass(encoder, &view);
        self.scene_draw().begin(&mut pass, &view, &self.draw_list);
        for (mode_index, mode) in BLEND_ORDER.into_iter().enumerate() {
            self.scene_draw().blend_mode(&mut pass, &view, &self.draw_list, (mode_index, mode));
            if mode == blackbox_gfx::BlendMode::AlphaTest {
                pass.set_bind_group(0, &view.globals, &[]);
                self.effects.draw_light_lenses(&mut pass, Some(&self.shared.shadows.fallback));
            }
            if mode == blackbox_gfx::BlendMode::AlphaTest
                && (view.screen || self.road_reflections_active(frame, reduced))
            {
                drop(pass);
                if main_view {
                    self.split_frame(encoder);
                }
                // The screen capture switches the glossy control on.
                self.screen_control_off &= !view.screen;
                self.encode_material_reflections(
                    encoder,
                    &view.target,
                    &view.depth,
                    frame,
                    instances,
                    (view.screen, reduced),
                );
                pass = super::glossy::screen_draw::resume(encoder, &view.target, &view.depth);
                pass.set_bind_group(0, &view.globals, &[]);
                pass.set_vertex_buffer(1, view.instances.slice(view.slots_at..));
            }
        }
        if self.experiments.lighting_debug != blackbox_gfx::LightingDebug::Off
            && self.info.api != blackbox_gfx::GraphicsApi::Gl
        {
            return;
        }
        pass.set_bind_group(0, &view.globals, &[]);
        self.effects.draw(&mut pass, Some(&self.shared.shadows.fallback));
        self.effects.draw_textured(&mut pass, |t| self.textures.get(t.raw()));
        drop(pass);
        self.encode_soft_effects(encoder, &view.target, &view.depth, frame, &view.globals);
    }

    /// Prepare one view's colour pass: write its globals and upload its instances, build the pipelines and materials
    /// of its format, and sort its draws into `list` (default: the renderer's own lists). The view's scene is drawn
    /// into `targets` (default: the window's): the offscreen image, or `output` itself when the targets are direct.
    /// Everything the pass writes or builds is done here, so recording it only reads shared state (`scene_pass.rs`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_view(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (targets, output): (Option<&SceneTargets>, &wgpu::TextureView),
        frame: &FrameParams,
        instances: &[Instance],
        reduced: bool,
        capture: Option<&mut CaptureView>,
        list: Option<&mut DrawList>,
    ) -> PreparedView {
        let reflection = capture.is_some();
        let screen = !reflection
            && !reduced
            && (self.experiments.screen_reflections || self.ray_cars_active(frame))
            && self.screen_lighting_active(frame)
            && self.glossy.is_some();
        if !screen
            && !reflection
            && !self.screen_control_off
            && let Some(glossy) = &self.glossy
        {
            glossy.screen.disable(&self.queue);
            self.screen_control_off = true;
        }
        let projected = capture.as_ref().is_some_and(|v| v.kind == CaptureKind::Projected);
        let planar = capture.as_ref().is_some_and(|v| v.kind == CaptureKind::Planar);
        let globals = self.scene_globals(frame, capture.as_deref(), reduced, targets.is_some());
        let [r, g, b] = frame.clear_color;
        // `slots_at`: where the per-instance data of the non-glossy pipelines starts in the view's buffer. The glossy
        // pipelines read matrices from its start.
        let (uniform, bind_group, instance_buffer, slots_at) = match capture {
            Some(view) => {
                let store = &mut self.draw_list.store;
                let at = upload_view(store, &self.device, &self.queue, &self.meshes, &mut view.instances, instances);
                (&view.globals, &view.bind_group, &view.instances.buffer, at)
            }
            None => {
                self.ensure_main_instances(instances);
                let shared = &self.shared.bindings;
                (
                    &shared.globals,
                    &shared.globals_bind_group,
                    &self.instances.buffer,
                    self.draw_list.store.main_offset(),
                )
            }
        };
        self.queue.write_buffer(uniform, 0, bytemuck::bytes_of(&globals));
        let bind_group = bind_group.clone();
        let instance_buffer = instance_buffer.clone();
        let store = self.draw_list.store.bind_group().cloned();

        let targets = targets.unwrap_or(&self.targets);
        let target = targets.offscreen().map_or(output, |offscreen| &offscreen.color_view).clone();
        let depth = targets.depth_view().clone();
        let prepared_depth = !reflection && self.surfaces.as_ref().is_some_and(|s| s.targets.depth == depth);
        let format = targets.color_format();
        // The projected capture shares the main camera but keeps the opposite faces.
        let mirrored_view = frame.mirrored_view() ^ projected;
        // Only a planar capture discards fragments behind its clip plane; the main view keeps early depth.
        self.select_clip_variant(planar);
        self.pipelines.use_format(&mut self.builder, format, self.glossy.is_some());
        if !reflection && !reduced && self.ray_cars_active(frame) {
            self.prepare_ray_cars(format, self.paths_active(frame));
        }
        self.effects.use_format(&self.device, format);
        if let Some(sky) = &mut self.sky {
            sky.prepare(&self.device, &self.queue, format, self.pipeline_cache.as_ref());
            sky.prepare_clouds(
                &self.device,
                encoder,
                &self.shared.bindings.globals_layout,
                &bind_group,
                // The frame's own view (not a reflection, road or mirror capture) marches the cloud bands.
                (&globals, !reflection && !reduced),
                self.timing.as_mut(),
            );
        }
        // A planar capture of a car draws no scenery: its clip-plane variants, half a second each on a cold driver
        // cache, are built only for one that does.
        let draws = |family: fn(Shading) -> bool| {
            !planar
                || instances
                    .iter()
                    .filter_map(|i| self.meshes.get(i.mesh.raw()))
                    .any(|mesh| mesh.draws.iter().any(|draw| family(draw.shading)))
        };
        let draws_normal = draws(|shading| matches!(shading, Shading::WorldNormal(_)));
        let draws_window = draws(|shading| matches!(shading, Shading::WorldWindow(_)));
        if self.experiments.original_world_materials && !projected && draws_normal {
            self.prepare_normal(frame, (format, !reflection && !reduced));
        }
        if (self.experiments.original_world_materials || projected)
            && draws_window
            && let Some(window) = &mut self.window
        {
            if !reflection {
                let environment =
                    self.glossy.as_ref().filter(|_| self.experiments.enhanced_windows).map(|g| g.window_environment());
                window.set_environment(&self.device, &self.shared.bindings.sampler, environment);
            }
            window.prepare(&self.device, format, &mut self.builder, self.pipeline_cache.as_ref());
        }
        self.builder.build_new();
        match list {
            Some(list) => list.build(instances, &self.meshes, &self.redirects, &self.textures),
            None => self.draw_list.build(instances, &self.meshes, &self.redirects, &self.textures),
        }
        PreparedView {
            target,
            depth,
            clear: match (planar, projected) {
                (true, _) => wgpu::Color::TRANSPARENT,
                (_, true) => wgpu::Color::BLACK,
                _ => wgpu::Color { r: r.into(), g: g.into(), b: b.into(), a: 1.0 },
            },
            globals: bind_group,
            instances: instance_buffer,
            slots_at,
            store,
            format,
            prepared_depth,
            mirrored_view,
            reflection,
            projected,
            planar,
            screen,
        }
    }
}
