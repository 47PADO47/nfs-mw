//! The trait every renderer implements.

use crate::{
    BackendInfo, Capabilities, CaptureId, EffectLayer, Environment, FrameParams, FrameStatus, GlossyMaterial,
    GlossyMaterialHandle, GraphicsSettings, Instance, LightingRig, MeshDesc, MeshHandle, RenderError, RenderStats,
    Resolved, RgbaImage, TextureDesc, TextureHandle, UiLayer, UiTextureId, UiTexturePatch, ViewCaptureUi,
};

/// A renderer: owns the GPU resources, draws frames.
///
/// Callers hold a `Box<dyn RenderBackend>` (or borrow a `&mut dyn RenderBackend`), so the trait has no
/// generic methods and no constructors. Each backend has its own factory, because creating one needs
/// things only that backend knows (window handles for the native renderer, an app for a Bevy one).
///
/// Handles are allocated by the backend synchronously, so a caller can use one right after the
/// `create_*` call that returned it, even if the backend defers the actual upload.
pub trait RenderBackend {
    /// Which renderer and GPU this is.
    fn info(&self) -> &BackendInfo;

    /// What this backend can run, fixed for its lifetime.
    fn capabilities(&self) -> &Capabilities;

    // --- surface ---------------------------------------------------------------------------------

    /// Follow a new surface size in pixels (width, height). A zero size is ignored.
    fn resize(&mut self, size: [u32; 2]);

    /// The size in pixels (width, height) of the surface the frame is presented to.
    fn surface_size(&self) -> [u32; 2];

    fn set_vsync(&mut self, vsync: bool);

    /// Start the CPU frame before input sampling. True means the backend owns frame limiting.
    fn begin_latency_frame(&mut self, _settings: crate::LatencySettings) -> bool {
        false
    }
    fn end_latency_simulation(&mut self) {}
    fn latency_input(&mut self) {}
    fn latency_status(&self) -> crate::LatencyStatus {
        Default::default()
    }

    /// Surface width over height.
    fn aspect_ratio(&self) -> f32 {
        let [width, height] = self.surface_size();
        width as f32 / height.max(1) as f32
    }

    // --- graphics settings -----------------------------------------------------------------------

    /// Apply `requested`, mapped onto this backend's capabilities with [`resolve`](crate::resolve).
    /// Returns the effective settings and why anything differs from the request.
    fn apply_graphics(&mut self, requested: &GraphicsSettings) -> Resolved;

    /// The effective settings, as last returned by [`apply_graphics`](Self::apply_graphics).
    fn graphics(&self) -> &GraphicsSettings;

    /// The size in pixels (width, height) the scene is drawn at: the surface size times the effective
    /// render scale.
    fn render_size(&self) -> [u32; 2];

    fn frame_performance(&self) -> crate::FramePerformance {
        Default::default()
    }

    /// Session-only prototypes; unsupported renderers keep defaults.
    /// SDR is retained by backends without explicit HDR presentation support.
    fn set_display_settings(&mut self, _settings: crate::DisplaySettings) {}
    fn display_status(&self) -> crate::DisplayStatus {
        Default::default()
    }
    fn set_render_experiments(&mut self, _options: crate::RenderExperiments) {}
    fn render_experiments(&self) -> crate::RenderExperiments {
        Default::default()
    }
    fn experiment_stats(&self) -> crate::ExperimentStats {
        Default::default()
    }
    fn set_shadow_casters(&mut self, _casters: Option<&[Instance]>) {}
    /// Up to four shadowed local spotlights; unsupported backends ignore them.
    fn set_local_lights(&mut self, _lights: &[crate::LocalLight]) {}
    /// As above, with the runs of lights that are treated differently.
    fn set_local_light_runs(&mut self, lights: &[crate::LocalLight], _runs: crate::LightRuns) {
        self.set_local_lights(lights);
    }
    /// Replace the lights under cars after setting the local lights. The next local lights submission clears them.
    fn set_underbody_lights(&mut self, _lights: &[crate::UnderbodyLight]) {}
    /// Override the scene night blend; None uses the manual night option.
    fn set_night_blend(&mut self, _blend: Option<f32>) {}
    /// Optional hardware reflection geometry, including objects outside the camera view.
    fn ray_reflections_enabled(&self) -> bool {
        false
    }
    fn set_ray_reflection_instances(&mut self, _instances: &[Instance]) {}
    /// The world is unloaded or replaced: forget the light remembered at its places.
    fn forget_world_light(&mut self) {}

    /// `None` requests the caller's explicit legacy sky fallback on unsupported backends.
    fn create_sky_material(&mut self, _desc: &crate::SkyMaterialDesc) -> Option<crate::SkyMaterialHandle> {
        None
    }
    fn destroy_sky_material(&mut self, _handle: crate::SkyMaterialHandle) {}
    fn set_sky_state(&mut self, _state: crate::SkyState) {}
    /// The pictures of a panoramic sky (`SkyState::panorama` says how they are drawn), or `None` to go back to the procedural
    /// clouds. The renderer keeps the handles' textures: the caller destroys them after setting `None`.
    fn set_sky_panorama(&mut self, _panorama: Option<crate::SkyPanorama>) {}
    fn set_sun_glare(&mut self, _glare: Option<crate::SunGlare>) {}

    /// Unsupported backends return `None`, requesting the caller's legacy fallback.
    fn create_normal_material(&mut self, _desc: &crate::NormalMaterialDesc) -> Option<crate::NormalMaterialHandle> {
        None
    }
    fn destroy_normal_material(&mut self, _handle: crate::NormalMaterialHandle) {}

    /// Unsupported backends request an explicit legacy glass fallback.
    fn create_window_material(&mut self, _desc: &crate::WindowMaterialDesc) -> Option<crate::WindowMaterialHandle> {
        None
    }
    fn destroy_window_material(&mut self, _handle: crate::WindowMaterialHandle) {}

    // --- resources -------------------------------------------------------------------------------

    fn create_texture(&mut self, desc: &TextureDesc<'_>) -> TextureHandle;
    fn destroy_texture(&mut self, handle: TextureHandle);

    /// Draw `to` wherever `from` is used, or stop redirecting `from` when `to` is `None`.
    fn redirect_texture(&mut self, from: TextureHandle, to: Option<TextureHandle>);

    /// Overwrite `region` (`[x, y, width, height]` in texels) of the base level of a texture made with
    /// [`create_texture`](Self::create_texture) in [`PixelFormat::Rgba8`](crate::PixelFormat::Rgba8) with `rgba` (`width * height * 4`
    /// bytes, rows top to bottom), for a texture that changes while it is drawn (an instrument screen). The texture keeps its other
    /// levels, so it is made with one. Returns whether the texels were written: `false` means the backend cannot update a texture in
    /// place (the default), the handle is not an RGBA texture, the region is outside it or `rgba` is the wrong size, and the caller
    /// keeps the picture the texture was made with.
    fn update_texture(&mut self, _handle: TextureHandle, _region: [u32; 4], _rgba: &[u8]) -> bool {
        false
    }

    /// Give a texture made with [`create_texture`](Self::create_texture) in [`PixelFormat::Rgba8`](crate::PixelFormat::Rgba8)
    /// with one level another picture of the same `size`: `rgba` (`width * height * 4` bytes, rows top to bottom). Everything
    /// that draws the texture shows the new picture from the next frame on, also where the renderer keeps copies of it
    /// (reflections), which [`update_texture`](Self::update_texture) leaves behind. Returns whether the picture was taken;
    /// `false` (the default) changes nothing, and the caller makes a new texture.
    fn replace_texture(&mut self, _handle: TextureHandle, _size: [u32; 2], _rgba: &[u8]) -> bool {
        false
    }

    /// Whether block-compressed textures can be given more or fewer levels while they are drawn
    /// ([`begin_texture_resize`](Self::begin_texture_resize)).
    fn resizes_textures(&self) -> bool {
        false
    }

    /// Begin to give a texture other levels: returns a texture of `size` that ends in the same smallest level and holds the levels both
    /// have. The two sizes must be levels of one picture. The caller writes the levels that are new
    /// ([`write_texture_rows`](Self::write_texture_rows)) and then ends with [`finish_texture_resize`](Self::finish_texture_resize),
    /// or gives up by destroying the returned texture. `None` when the backend or the texture cannot do it.
    fn begin_texture_resize(&mut self, _handle: TextureHandle, _size: [u32; 2]) -> Option<TextureHandle> {
        None
    }

    /// Write whole rows of level `level` of a texture that is being resized, from texel row `first_row` (a multiple of the block
    /// height) down, as many as `bytes` holds. Returns whether they were written.
    fn write_texture_rows(&mut self, _handle: TextureHandle, _level: u32, _first_row: u32, _bytes: &[u8]) -> bool {
        false
    }

    /// Everything that draws `handle` draws the levels of `resized` from the next frame on; `resized` is no handle any more. Not for the
    /// textures of a sky material. Returns whether it was done: `false` when `handle` is gone.
    fn finish_texture_resize(&mut self, _handle: TextureHandle, _resized: TextureHandle) -> bool {
        false
    }

    /// Set the authored diffuse UV translation, in texture repeats.
    fn set_texture_uv_offset(&mut self, _texture: TextureHandle, _offset: [f32; 2]) {}

    /// Break up the visible repetition of a tiled texture when texture variation is on. Set it before the texture's
    /// normal-mapped materials are created: they take it over from their diffuse texture.
    fn set_texture_variation(&mut self, _texture: TextureHandle, _variation: crate::TextureVariation) {}

    /// Give the variation maps, the decal pictures and the placed decals of the world (`TextureVariation::map`,
    /// `TextureVariation::decals`). They stay until replaced.
    fn set_surface_layers(&mut self, _layers: &crate::SurfaceLayers) {}

    /// Mark a scenery texture whose bright lens inserts return headlight beams toward their source.
    fn set_texture_retroreflective(&mut self, _texture: TextureHandle) {}

    /// The tiling detail field the road surface detail draws on asphalt (`RenderExperiments::road_detail`). Until one
    /// is given the backend has a flat one, which adds nothing.
    fn set_surface_detail(&mut self, _detail: &crate::SurfaceDetail) {}

    /// As above, with an optional square straight RGBA8 leaf atlas of the same size as the field.
    fn set_surface_detail_with_leaves(&mut self, detail: &crate::SurfaceDetail, _atlas: Option<&[u8]>) {
        self.set_surface_detail(detail);
    }

    /// How the roads of each place take the road options ([`crate::RoadTraits::look`]). Until they are given every look is
    /// the options' own.
    fn set_road_looks(&mut self, _looks: &[crate::RoadLook; crate::MAX_ROAD_LOOKS]) {}

    /// The pieces of road under a roof near the camera, which stay dry with `RenderExperiments::enhanced_wet_surfaces`. At
    /// most [`crate::MAX_SHELTERED_ROADS`] count; none by default.
    fn set_sheltered_roads(&mut self, _roads: &[crate::ShelteredRoad]) {}

    /// The roofs near the camera, nearest first, under which rain never wets the scenery
    /// (`RenderExperiments::enhanced_wet_surfaces`). None by default.
    fn set_rain_roofs(&mut self, _roofs: Vec<crate::FogShelter>) {}

    fn create_mesh(&mut self, desc: &MeshDesc<'_>) -> MeshHandle;
    /// Create a group of meshes in input order. Each handle is independent, but meshes released
    /// together can share storage. Backends without shared buffers use the ordinary path.
    fn create_meshes(&mut self, meshes: &[MeshDesc<'_>]) -> Vec<MeshHandle> {
        meshes.iter().map(|mesh| self.create_mesh(mesh)).collect()
    }

    fn destroy_mesh(&mut self, handle: MeshHandle);

    /// Replace the vertices of a mesh made with [`create_mesh`](Self::create_mesh), keeping its indices and draw ranges.
    /// For a mesh that is skinned or morphed on the CPU every frame. `vertices` must have as many entries as the mesh was
    /// made with; the mesh's bounds follow the new positions. Returns whether the vertices were replaced: `false` means
    /// the backend cannot update a mesh in place (the default), the handle is not a mesh, or the count differs, and the
    /// caller makes a new mesh instead (`destroy_mesh`, `create_mesh`). Tangents and second UVs are not changed. Geometry
    /// a backend keeps for ray tracing is not rebuilt, so such a mesh is not reflected by it.
    fn update_mesh_vertices(&mut self, _handle: MeshHandle, _vertices: &[crate::Vertex]) -> bool {
        false
    }

    /// Register a material for [`Shading::Glossy`](crate::Shading::Glossy) draws.
    fn create_glossy_material(&mut self, material: &GlossyMaterial) -> GlossyMaterialHandle;
    fn destroy_glossy_material(&mut self, handle: GlossyMaterialHandle);

    // --- lighting --------------------------------------------------------------------------------

    /// The lights glossy draws use, until replaced.
    fn set_lighting_rig(&mut self, rig: &LightingRig);

    /// What glossy surfaces reflect, until replaced.
    fn set_environment(&mut self, environment: Environment<'_>);

    /// Set the current scene's colour profile and optional gain map; `None` clears it.
    /// The gain map is display-space RGBA: blue multiplies colour. Other channels are reserved.
    fn set_colour_treatment(&mut self, _profile: Option<&crate::ColourTreatment>, _gain: Option<&RgbaImage>) {}
    /// Change the colour profile [`RenderBackend::set_colour_treatment`] set, for the coming frames, without replacing
    /// its gain map or pipelines: blend it (with the settings' parameter replacements) towards the look's target and
    /// multiply the graded colour by its brightness. With no profile set this does nothing; setting a profile again
    /// resets the look.
    fn set_colour_look(&mut self, _look: crate::ColourLook) {}
    /// Grade the finished scene through a 3D look-up table (`docs/specs/colour-grading.md`), from the next frame on, until
    /// replaced; `None` (or a neutral grade) draws nothing and costs nothing. Meant to be called every frame with the grade
    /// in force: the cubes are shared, and a backend uploads one it has not seen once (by [`ColourCube::id`]). A backend
    /// without the pass ignores it; `Capabilities::colour_cube` says whether it draws it.
    fn set_colour_grade(&mut self, _grade: Option<&crate::ColourGrade>) {}
    /// Install a scene mask for the vignette; `None` releases it.
    /// The mask's green times its blue adds the vignette; red and alpha are ignored.
    /// Texels with zero green preserve the source; the UI follows.
    fn set_focus_mask(&mut self, _mask: Option<&RgbaImage>) {}
    /// Update retained parameters without replacing textures or pipelines: the vignette weight and the
    /// radial blur (strength and centre). A backend without the blur ignores it; `Capabilities::radial_blur`
    /// says whether it draws it.
    fn set_focus_filter(&mut self, _filter: crate::FocusFilter) {}
    /// The velocity motion blur of the next frame, or `None` while the scene draws without one. `Some` with no exposure
    /// keeps the vectors running, so the blur can start on any frame. A backend without motion vectors ignores it.
    fn set_motion_blur(&mut self, _blur: Option<crate::MotionBlur>) {}
    /// Capture local surroundings for glossy surfaces, or restore the supplied static environment.
    /// Backends without local captures keep their static environment.
    fn set_reflection_scene(&mut self, _scene: Option<crate::ReflectionScene<'_>>) {}
    /// Refresh the independent projected surface image. Unsupported backends retain black.
    fn set_projected_reflection_scene(&mut self, _scene: Option<crate::ProjectedReflectionScene<'_>>) {}

    /// Transparent planar image through explicitly selected diffuse textures. Unsupported
    /// backends leave the authored receiver unchanged. `None` releases the image and bindings.
    fn set_planar_reflection_scene(&mut self, _scene: Option<crate::PlanarReflectionScene<'_>>) {}
    /// Supply persistent surface water independently of reflection capture quality.
    fn set_surface_water(&mut self, _water: crate::SurfaceWater) {}

    /// A translucent model drawn over the main view, testing scene depth but excluded from
    /// lighting, motion history and secondary views. An empty slice clears the model.
    fn set_translucent_model(&mut self, _instances: &[Instance], _opacity: f32) {}

    // --- layers ----------------------------------------------------------------------------------

    /// Replace the world effects drawn in every following frame, until replaced again.
    fn set_effects(&mut self, layer: &EffectLayer);

    /// Create, replace or partly update a UI texture.
    fn update_ui_texture(&mut self, patch: &UiTexturePatch<'_>);
    fn free_ui_texture(&mut self, id: UiTextureId);

    /// The UI drawn over the scene in the next frames, at surface resolution and never post-processed.
    fn set_ui_layer(&mut self, layer: UiLayer);

    /// [`set_ui_layer`](Self::set_ui_layer) for a caller that keeps its layer and sends it again every frame (the HUD
    /// with the speed streaks on top). A backend that keeps its own copy can update it in place and allocate
    /// nothing; the default clones.
    fn set_ui_layer_ref(&mut self, layer: &UiLayer) {
        self.set_ui_layer(layer.clone());
    }

    // --- frames ----------------------------------------------------------------------------------

    /// Build ahead of time what the next frames would otherwise build on first use (pipelines, shader modules,
    /// the glossy resources), for the effective graphics settings and the resources created so far, so that no
    /// frame stalls on it. Call it after the settings are applied and a scene's materials exist, for example at
    /// the end of a loading screen. Calling it again with nothing changed is cheap. Backends that build
    /// everything up front keep the empty default.
    fn prewarm(&mut self) {}

    /// Whether every pipeline that the meshes made so far draw with is built. While it is asked and one is missing, the
    /// threads that build them take most of the cores. A loading screen asks each frame before it shows its scene.
    fn pipelines_ready(&mut self) -> bool {
        true
    }

    /// What the next [`render`](Self::render) does about the scene image: see [`SceneReuse`](crate::SceneReuse). The
    /// request covers one frame, and a frame that asks for nothing is [`SceneReuse::Off`](crate::SceneReuse::Off).
    /// Backends that cannot show a kept image ignore it.
    fn set_scene_reuse(&mut self, _mode: crate::SceneReuse) {}

    /// Whether a [`SceneReuse::Reuse`](crate::SceneReuse::Reuse) frame would show a kept image now. False until a
    /// `Keep` frame has been drawn, and again after anything that changes the picture without a new frame (a
    /// resize, settings, a resource created or destroyed) or while the backend cannot hold a still image (temporal
    /// anti-aliasing and upscalers, frame generation).
    fn scene_reuse_ready(&self) -> bool {
        false
    }

    /// Draw `instances` and present. Instances of the same mesh should be adjacent.
    fn render(&mut self, frame: &FrameParams, instances: &[Instance]) -> Result<FrameStatus, RenderError>;

    /// Copy the next call to [`Self::render`] before presentation, without redrawing the scene.
    /// The returned readback waits for the GPU and belongs on a worker thread.
    fn capture_next_frame(&mut self) -> Result<crate::capture::FrameReadback, RenderError> {
        Err(RenderError::Device("display readback unavailable on this backend".into()))
    }

    /// Start rendering one frame off-screen at `size` (width, height); poll the result with
    /// [`poll_capture`](Self::poll_capture). The scene is drawn like on screen, UI included.
    fn request_capture(
        &mut self,
        size: [u32; 2],
        frame: &FrameParams,
        instances: &[Instance],
    ) -> Result<CaptureId, RenderError>;

    /// Start rendering a picture shown inside the game (a rear-view mirror) off-screen at `size`; poll it with
    /// [`poll_capture`](Self::poll_capture). Unlike [`request_capture`](Self::request_capture) the backend may leave
    /// out screen-space effects, shadows and the UI, and may finish it a few frames later. Defaults to a full capture.
    /// Backends that never draw the UI here report it in [`Capabilities::view_capture_without_ui`](crate::Capabilities).
    fn request_view_capture(
        &mut self,
        size: [u32; 2],
        frame: &FrameParams,
        instances: &[Instance],
    ) -> Result<CaptureId, RenderError> {
        self.request_capture(size, frame, instances)
    }

    /// Whether [`request_view_capture_ui`](Self::request_view_capture_ui) works on this backend. Callers that prepare
    /// something for it (the mask texture) check this first and keep using
    /// [`request_view_capture`](Self::request_view_capture) when it is `false`.
    fn view_capture_to_ui(&self) -> bool {
        false
    }

    /// Like [`request_view_capture`](Self::request_view_capture), but the picture stays on the GPU: it is tinted and
    /// masked as `target` says and lands in the UI texture `target.texture` with no readback and no polling, in
    /// time for the next frame's UI. A backend that cannot (see [`view_capture_to_ui`](Self::view_capture_to_ui))
    /// returns an error and draws nothing. A capture already in flight leaves the texture as it was.
    fn request_view_capture_ui(
        &mut self,
        _size: [u32; 2],
        _frame: &FrameParams,
        _instances: &[Instance],
        _target: &ViewCaptureUi,
    ) -> Result<(), RenderError> {
        Err(RenderError::Device("this backend cannot show a view capture as a UI texture".into()))
    }

    /// The captured image once it is ready, `None` while the backend is still working. A backend
    /// that completes at once returns it on the first poll; others take a few frames. Each capture
    /// is returned once.
    fn poll_capture(&mut self, id: CaptureId) -> Option<Result<RgbaImage, RenderError>>;

    /// Live resource counts and buffer capacities.
    fn stats(&self) -> RenderStats;

    /// Tells what the GPU memory allocator holds when called; `None` where the backend cannot. The call walks every
    /// allocation, about 2 ms in a loaded world, so it belongs on a worker thread and in occasional samples (the
    /// health history). Call or drop it soon: it keeps the device alive.
    fn memory_reporter(&self) -> Option<crate::GpuMemoryReporter> {
        None
    }
}
