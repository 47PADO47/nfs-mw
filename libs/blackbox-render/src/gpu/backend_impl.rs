//! The native [`RenderBackend`] forwards to the renderer's inherent methods,
//! converting argument and return types where the two interfaces differ.

use blackbox_gfx::{
    BackendInfo, Capabilities, CaptureId, EffectLayer, Environment, FrameParams, FrameStatus, GlossyMaterial,
    GlossyMaterialHandle, GraphicsSettings, Instance, LightingRig, MeshDesc, MeshHandle, RenderBackend, RenderError,
    RenderStats, Resolved, RgbaImage, TextureDesc, TextureHandle, UiLayer, UiTextureId, UiTexturePatch,
    WindowMaterialDesc, WindowMaterialHandle, resolve, suggested_temporal_texture_lod_bias, suggested_texture_lod_bias,
};

use super::Renderer;

impl RenderBackend for Renderer {
    fn set_translucent_model(&mut self, instances: &[Instance], opacity: f32) {
        self.translucent.set(instances, opacity);
    }
    fn set_night_blend(&mut self, blend: Option<f32>) {
        self.take_night_blend(blend);
    }
    fn set_light_strips(&mut self, strips: &[blackbox_gfx::LightStrip]) {
        self.light_strips.clear();
        let spare = blackbox_gfx::MAX_LOCAL_LIGHTS.saturating_sub(self.local_lights.len());
        self.light_strips.extend(strips.iter().copied().filter(|s| s.valid()).take(spare));
    }
    fn set_local_lights(&mut self, lights: &[blackbox_gfx::LocalLight]) {
        Renderer::set_local_lights(self, lights);
    }
    fn set_local_lights_with_tails(&mut self, lights: &[blackbox_gfx::LocalLight], tails: std::ops::Range<usize>) {
        self.take_lights(lights, tails);
    }
    fn set_display_settings(&mut self, settings: blackbox_gfx::DisplaySettings) {
        Renderer::set_display_settings(self, settings);
    }
    fn display_status(&self) -> blackbox_gfx::DisplayStatus {
        Renderer::display_status(self)
    }
    fn create_window_material(&mut self, desc: &WindowMaterialDesc) -> Option<WindowMaterialHandle> {
        self.touch_scene();
        Renderer::create_window_material(self, desc)
    }
    fn destroy_window_material(&mut self, handle: WindowMaterialHandle) {
        self.touch_scene();
        Renderer::destroy_window_material(self, handle);
    }
    fn create_normal_material(
        &mut self,
        desc: &blackbox_gfx::NormalMaterialDesc,
    ) -> Option<blackbox_gfx::NormalMaterialHandle> {
        self.touch_scene();
        Renderer::create_normal_material(self, desc)
    }
    fn destroy_normal_material(&mut self, handle: blackbox_gfx::NormalMaterialHandle) {
        self.touch_scene();
        Renderer::destroy_normal_material(self, handle)
    }
    fn create_sky_material(&mut self, desc: &blackbox_gfx::SkyMaterialDesc) -> Option<blackbox_gfx::SkyMaterialHandle> {
        self.touch_scene();
        Renderer::create_sky_material(self, desc)
    }
    fn destroy_sky_material(&mut self, handle: blackbox_gfx::SkyMaterialHandle) {
        self.touch_scene();
        Renderer::destroy_sky_material(self, handle);
    }
    fn set_sun_glare(&mut self, glare: Option<blackbox_gfx::SunGlare>) {
        self.take_sun_glare(glare);
    }
    fn set_sky_state(&mut self, state: blackbox_gfx::SkyState) {
        Renderer::set_sky_state(self, state);
    }
    fn set_sky_panorama(&mut self, panorama: Option<blackbox_gfx::SkyPanorama>) {
        self.touch_scene();
        Renderer::set_sky_panorama(self, panorama);
    }
    fn set_scene_reuse(&mut self, mode: blackbox_gfx::SceneReuse) {
        self.request_scene_reuse(mode);
    }
    fn scene_reuse_ready(&self) -> bool {
        Renderer::scene_reuse_ready(self)
    }
    fn set_render_experiments(&mut self, options: blackbox_gfx::RenderExperiments) {
        let previous = self.experiments;
        let old_screen = previous.screen_reflections;
        self.experiments = options.sanitized();
        if previous.sun_angle != self.experiments.sun_angle
            || previous.local_reflection_correction != self.experiments.local_reflection_correction
        {
            // A capture queued for the frame keeps the rig and probe lanes it was recorded with.
            self.flush_captures();
            if let Some(glossy) = &self.glossy {
                glossy.sync_probe_options(&self.queue, &self.experiments);
            }
        }
        if old_screen != self.experiments.screen_reflections {
            self.refresh_targets();
        }
        self.experiments.shadow_resolution =
            self.experiments.shadow_resolution.min(self.device.limits().max_texture_dimension_2d);
        self.experiments.shadow_detail_resolution =
            self.experiments.shadow_detail_resolution.min(self.device.limits().max_texture_dimension_2d);
        if previous != self.experiments {
            self.touch_scene();
        }
    }
    fn render_experiments(&self) -> blackbox_gfx::RenderExperiments {
        self.experiments
    }
    fn experiment_stats(&self) -> blackbox_gfx::ExperimentStats {
        let mut stats = self.experiment_stats;
        if let Some(sample) = self.timing.as_ref().and_then(|t| t.latest) {
            stats.gpu_frame_ms = Some(sample[0]);
            stats.gpu_shadow_ms = Some(sample[1]);
            stats.gpu_contact_ms = Some(sample[2]);
            stats.gpu_ao_ms = Some(sample[3]);
        }
        stats
    }
    fn set_shadow_casters(&mut self, casters: Option<&[Instance]>) {
        if let Some(casters) = casters {
            let _trace = blackbox_trace::scope("Renderer CPU: copy shadow casters");
            let stored = self.shadow_casters.get_or_insert_with(Vec::new);
            stored.clear();
            stored.extend_from_slice(casters);
            return;
        }
        self.shadow_casters = None;
    }
    fn set_focus_mask(&mut self, mask: Option<&RgbaImage>) {
        self.post.set_focus_mask(&self.device, &self.queue, mask);
        self.refresh_targets();
    }
    fn set_focus_filter(&mut self, filter: blackbox_gfx::FocusFilter) {
        self.touch_scene();
        self.post.set_focus_filter(&self.device, filter);
    }
    fn set_motion_blur(&mut self, blur: Option<blackbox_gfx::MotionBlur>) {
        if self.post.set_motion_blur(&self.device, blur.and_then(blackbox_gfx::MotionBlur::sanitized)) {
            self.refresh_targets();
        }
    }
    fn set_colour_treatment(&mut self, profile: Option<&blackbox_gfx::ColourTreatment>, gain: Option<&RgbaImage>) {
        self.touch_scene();
        self.set_scene_treatment(profile, gain);
    }
    fn set_colour_grade(&mut self, grade: Option<&blackbox_gfx::ColourGrade>) {
        let Some(flipped) = self.post.set_colour_grade(&self.device, &self.queue, grade) else { return };
        self.touch_scene();
        if flipped {
            self.refresh_targets();
        }
    }
    fn set_colour_look(&mut self, look: blackbox_gfx::ColourLook) {
        if self.post.set_look(look) {
            self.touch_scene();
        }
    }
    fn set_surface_water(&mut self, water: blackbox_gfx::SurfaceWater) {
        self.take_surface_water(water.sanitized());
    }
    fn ray_reflections_enabled(&self) -> bool {
        self.ray_reflections.is_some()
    }
    fn set_ray_reflection_instances(&mut self, instances: &[blackbox_gfx::Instance]) {
        if let Some(rt) = &mut self.ray_reflections {
            rt.set_instances(instances);
        }
    }
    fn set_projected_reflection_scene(&mut self, scene: Option<blackbox_gfx::ProjectedReflectionScene<'_>>) {
        self.capture_projected(scene);
    }
    fn set_planar_reflection_scene(&mut self, scene: Option<blackbox_gfx::PlanarReflectionScene<'_>>) {
        self.capture_planar(scene);
    }
    fn set_reflection_scene(&mut self, scene: Option<blackbox_gfx::ReflectionScene<'_>>) {
        self.queue_reflections(scene);
    }
    fn info(&self) -> &BackendInfo {
        &self.info
    }

    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    fn resize(&mut self, size: [u32; 2]) {
        Renderer::resize(self, size[0], size[1]);
    }

    fn surface_size(&self) -> [u32; 2] {
        let (width, height) = Renderer::surface_size(self);
        [width, height]
    }

    fn begin_latency_frame(&mut self, settings: blackbox_gfx::LatencySettings) -> bool {
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            let output_changed = (self.presentation.request.generated_frames > 0) != (settings.generated_frames > 0);
            let pacing = self.presentation.begin(settings);
            if output_changed {
                self.refresh_display(true);
            }
            return pacing;
        }
        let _ = settings;
        false
    }
    fn end_latency_simulation(&mut self) {
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.render_start();
        }
    }
    fn latency_input(&mut self) {
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.marker(7);
        }
    }
    fn latency_status(&self) -> blackbox_gfx::LatencyStatus {
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            return self.presentation.status;
        }
        Default::default()
    }
    fn set_vsync(&mut self, vsync: bool) {
        Renderer::set_vsync(self, vsync);
    }

    /// Resolves `requested` against [`Capabilities`] and applies the effective settings to the
    /// post chain, the render scale, the upscaler and its sharpness. The world's texture LOD bias
    /// follows the effective render scale: the spatial bias for a spatial upscaler, and one mip sharper for a
    /// temporal one, whose history supplies the samples.
    fn apply_graphics(&mut self, requested: &GraphicsSettings) -> Resolved {
        self.touch_scene();
        let resolved = resolve(requested, &self.caps);
        let effective = resolved.effective;
        let mut live_edit = self.graphics;
        live_edit.post.physical_bloom = effective.post.physical_bloom;
        live_edit.post.film = effective.post.film;
        live_edit.post.sun_glare = effective.post.sun_glare;
        live_edit.post.picture = effective.post.picture;
        if effective == live_edit && effective != self.graphics {
            // A live strength edit needs no fake warmup frames or upscaler reconfiguration.
            self.set_post_effects(effective.post);
            self.graphics = effective;
            return resolved;
        }
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        // Changing the temporal upscaler can destroy its native resources. Other graphics changes
        // leave the tagged inputs intact; refresh_targets separately handles a changed scene plan.
        if self.dlss.is_some()
            && (effective.upscaler != self.graphics.upscaler
                || effective.upscale_quality != self.graphics.upscale_quality)
        {
            self.presentation.suspend(&self.device);
        }
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if effective.upscale_quality != self.graphics.upscale_quality {
            self.post.set_temporal(None);
            self.temporal.stop();
            self.graphics.upscale_quality = effective.upscale_quality;
        }
        if effective.dlss_model != self.graphics.dlss_model {
            self.temporal.stop();
        }
        Renderer::set_texture_filtering(self, effective.texture_filtering);
        Renderer::set_post_effects(self, effective.post);
        Renderer::set_upscaler(self, effective.upscaler);
        Renderer::set_upscale_sharpness(self, effective.upscale_sharpness);
        Renderer::set_render_scale(self, effective.render_scale);
        let bias = match effective.upscaler.is_temporal() {
            true => suggested_temporal_texture_lod_bias(effective.render_scale),
            false => suggested_texture_lod_bias(effective.render_scale),
        };
        Renderer::set_texture_lod_bias(self, bias);
        if !effective.ao.active() {
            self.ao = None;
        }
        self.graphics = effective;
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        self.sync_upscale_passes();
        // The settings decide which pipelines the frames need, so build them now rather than in the first frame.
        self.prewarm_windowed();
        resolved
    }

    fn prewarm(&mut self) {
        Renderer::prewarm(self);
    }

    fn pipelines_ready(&mut self) -> bool {
        Renderer::pipelines_ready(self)
    }

    fn graphics(&self) -> &GraphicsSettings {
        &self.graphics
    }

    fn render_size(&self) -> [u32; 2] {
        let (width, height) = Renderer::render_size(self);
        [width, height]
    }

    fn create_texture(&mut self, desc: &TextureDesc<'_>) -> TextureHandle {
        self.touch_scene();
        Renderer::create_texture(self, desc)
    }

    fn destroy_texture(&mut self, handle: TextureHandle) {
        self.touch_scene();
        Renderer::destroy_texture(self, handle);
    }

    fn redirect_texture(&mut self, from: TextureHandle, to: Option<TextureHandle>) {
        self.touch_scene();
        Renderer::redirect_texture(self, from, to);
    }

    fn update_texture(&mut self, handle: TextureHandle, region: [u32; 4], rgba: &[u8]) -> bool {
        Renderer::update_texture(self, handle, region, rgba)
    }

    fn replace_texture(&mut self, handle: TextureHandle, size: [u32; 2], rgba: &[u8]) -> bool {
        self.touch_scene();
        Renderer::replace_texture(self, handle, size, rgba)
    }

    fn resizes_textures(&self) -> bool {
        self.caps.compressed_bc
    }

    fn begin_texture_resize(&mut self, handle: TextureHandle, size: [u32; 2]) -> Option<TextureHandle> {
        Renderer::begin_texture_resize(self, handle, size)
    }

    fn write_texture_rows(&mut self, handle: TextureHandle, level: u32, first_row: u32, bytes: &[u8]) -> bool {
        Renderer::write_texture_rows(self, handle, level, first_row, bytes)
    }

    fn finish_texture_resize(&mut self, handle: TextureHandle, resized: TextureHandle) -> bool {
        self.touch_scene();
        Renderer::finish_texture_resize(self, handle, resized)
    }
    fn set_texture_uv_offset(&mut self, texture: TextureHandle, offset: [f32; 2]) {
        self.touch_scene();
        Renderer::set_texture_uv_offset(self, texture, offset);
    }
    fn set_texture_variation(&mut self, texture: TextureHandle, variation: blackbox_gfx::TextureVariation) {
        self.touch_scene();
        Renderer::set_texture_variation(self, texture, variation);
    }
    fn set_surface_layers(&mut self, layers: &blackbox_gfx::SurfaceLayers) {
        self.touch_scene();
        self.upload_surface_layers(layers);
    }
    fn set_texture_retroreflective(&mut self, handle: TextureHandle) {
        self.touch_scene();
        self.mark_retroreflective(handle);
    }

    fn set_surface_detail(&mut self, detail: &blackbox_gfx::SurfaceDetail) {
        Renderer::set_surface_detail(self, detail);
    }

    fn set_surface_detail_with_leaves(&mut self, detail: &blackbox_gfx::SurfaceDetail, atlas: Option<&[u8]>) {
        Renderer::set_surface_detail_with_leaves(self, detail, atlas);
    }

    fn set_road_looks(&mut self, looks: &[blackbox_gfx::RoadLook; blackbox_gfx::MAX_ROAD_LOOKS]) {
        if self.road_looks != *looks {
            self.touch_scene();
            self.road_looks = *looks;
        }
    }

    fn set_sheltered_roads(&mut self, roads: &[blackbox_gfx::ShelteredRoad]) {
        self.sheltered_roads = roads.to_vec();
    }
    fn set_rain_roofs(&mut self, roofs: Vec<blackbox_gfx::FogShelter>) {
        self.take_rain_roofs(roofs);
    }

    fn create_mesh(&mut self, desc: &MeshDesc<'_>) -> MeshHandle {
        self.touch_scene();
        Renderer::create_mesh(self, desc)
    }

    fn destroy_mesh(&mut self, handle: MeshHandle) {
        self.touch_scene();
        Renderer::destroy_mesh(self, handle);
    }

    fn update_mesh_vertices(&mut self, handle: MeshHandle, vertices: &[blackbox_gfx::Vertex]) -> bool {
        self.touch_scene();
        Renderer::update_mesh_vertices(self, handle, vertices)
    }

    fn create_glossy_material(&mut self, material: &GlossyMaterial) -> GlossyMaterialHandle {
        self.touch_scene();
        Renderer::create_glossy_material(self, material)
    }

    fn destroy_glossy_material(&mut self, handle: GlossyMaterialHandle) {
        self.touch_scene();
        Renderer::destroy_glossy_material(self, handle);
    }

    fn set_lighting_rig(&mut self, rig: &LightingRig) {
        Renderer::set_lighting_rig(self, rig);
    }

    fn set_environment(&mut self, environment: Environment<'_>) {
        self.touch_scene();
        match environment {
            Environment::Sky(sky) => self.set_environment_sky(&sky),
            Environment::Faces { size, faces } => self.set_environment_faces(size, faces),
        }
    }

    fn set_effects(&mut self, layer: &EffectLayer) {
        self.touch_scene();
        Renderer::set_effects(self, layer);
    }

    fn update_ui_texture(&mut self, patch: &UiTexturePatch<'_>) {
        Renderer::update_ui_texture(self, patch);
    }

    fn free_ui_texture(&mut self, id: UiTextureId) {
        Renderer::free_ui_texture(self, id);
    }

    fn set_ui_layer(&mut self, layer: UiLayer) {
        Renderer::set_ui_layer(self, layer);
    }

    fn set_ui_layer_ref(&mut self, layer: &UiLayer) {
        Renderer::set_ui_layer_ref(self, layer);
    }

    fn render(&mut self, frame: &FrameParams, instances: &[Instance]) -> Result<FrameStatus, RenderError> {
        let presented = Renderer::render(self, frame, instances)?;
        Ok(if presented { FrameStatus::Presented } else { FrameStatus::Skipped })
    }

    /// The frame is drawn and read back before this returns, so the first poll has the image.
    fn request_capture(
        &mut self,
        size: [u32; 2],
        frame: &FrameParams,
        instances: &[Instance],
    ) -> Result<CaptureId, RenderError> {
        self.begin_capture(size, frame, instances)
    }

    /// Reduced and not waited for: the picture is read back on a later frame (see `begin_view_capture`).
    fn request_view_capture(
        &mut self,
        size: [u32; 2],
        frame: &FrameParams,
        instances: &[Instance],
    ) -> Result<CaptureId, RenderError> {
        self.begin_view_capture(size, frame, instances)
    }

    fn view_capture_to_ui(&self) -> bool {
        true
    }

    /// The same reduced frame, tinted and masked into a UI texture on the GPU, with no readback.
    fn request_view_capture_ui(
        &mut self,
        size: [u32; 2],
        frame: &FrameParams,
        instances: &[Instance],
        target: &blackbox_gfx::ViewCaptureUi,
    ) -> Result<(), RenderError> {
        self.begin_view_capture_ui(size, frame, instances, target)
    }

    fn poll_capture(&mut self, id: CaptureId) -> Option<Result<RgbaImage, RenderError>> {
        if let Some(image) = self.take_capture(id) {
            return Some(Ok(image));
        }
        self.poll_view_capture(id.raw())
    }

    fn frame_performance(&self) -> blackbox_gfx::FramePerformance {
        self.measured()
    }

    fn stats(&self) -> RenderStats {
        self.resource_stats()
    }

    fn memory_reporter(&self) -> Option<blackbox_gfx::GpuMemoryReporter> {
        let device = self.device.clone();
        Some(Box::new(move || super::memory_report::of(&device)))
    }
}
