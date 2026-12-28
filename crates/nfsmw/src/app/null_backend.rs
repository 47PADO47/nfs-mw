//! A renderer that draws nothing: the headless backend of a multiplayer server's world (`scenes::world::net`, ADR 0011)
//! and of the tests of the code around the renderer (console, menus, the world). It reports the capabilities it is given
//! and resolves graphics requests against them like a real backend. Tests reach it as `app::test_backend` as well.

use blackbox_gfx::{
    BackendInfo, Capabilities, CaptureId, EffectLayer, Environment, FrameParams, FrameStatus, GlossyMaterial,
    GlossyMaterialHandle, GraphicsSettings, Instance, LightingRig, MeshDesc, MeshHandle, RenderBackend, RenderError,
    RenderStats, Resolved, RgbaImage, TextureDesc, TextureHandle, UiLayer, UiTextureId, UiTexturePatch, ViewCaptureUi,
    resolve,
};

#[derive(Default)]
pub struct ResourceCounts {
    pub focus_filter: blackbox_gfx::FocusFilter,
    pub motion_blur: Option<blackbox_gfx::MotionBlur>,
    pub meshes: usize,
    pub textures: usize,
    pub texture_destructions: usize,
    pub glossy_destructions: usize,
    pub sky_materials: usize,
    pub normal_materials: usize,
    pub normal_destructions: usize,
    pub window_materials: usize,
    pub window_destructions: usize,
    pub mesh_destructions: usize,
    pub sky_destructions: usize,
}

pub struct ReflectionSnapshot {
    pub frame: FrameParams,
    pub quality: blackbox_gfx::ReflectionQuality,
    pub refresh: u8,
    pub faces: [Vec<Instance>; 6],
}

pub struct PlanarSnapshot {
    pub frame: FrameParams,
    pub size: [u32; 2],
    pub clip_plane: [f32; 4],
    pub instances: Vec<Instance>,
    pub receivers: Vec<TextureHandle>,
}

/// The light, weather and look of the scene, as last set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Surroundings {
    pub water: blackbox_gfx::SurfaceWater,
    pub night: Option<f32>,
    pub sky: blackbox_gfx::SkyState,
    pub sun_glare: bool,
    pub look: blackbox_gfx::ColourLook,
    pub graded: bool,
    pub focus: blackbox_gfx::FocusFilter,
    pub lamps: usize,
    /// The drops on the lens and the particles in the last effect layer.
    pub lens_drops: usize,
    pub particles: usize,
}

pub struct NullBackend {
    pub reflection: Option<ReflectionSnapshot>,
    pub planar: Option<PlanarSnapshot>,
    pub shadow_casters: Option<Vec<Instance>>,
    pub shadow_updates: usize,
    track_reflections: bool,
    size: [u32; 2],
    pub surroundings: Surroundings,
    pub projected: Option<(FrameParams, [u32; 2], bool, Vec<Instance>)>,
    info: BackendInfo,
    caps: Capabilities,
    settings: GraphicsSettings,
    experiments: blackbox_gfx::RenderExperiments,
    pub lighting_rig: Option<LightingRig>,
    pub lighting_updates: usize,
    pub glossy_materials: std::collections::HashMap<GlossyMaterialHandle, GlossyMaterial>,
    track_glossy: bool,
    next_glossy: usize,
    pub mesh_labels: std::collections::HashMap<MeshHandle, String>,
    /// The live textures of a tracking backend, by handle, with their labels.
    pub texture_labels: std::collections::HashMap<TextureHandle, String>,
    pub texture_sizes: std::collections::HashMap<TextureHandle, [u32; 3]>,
    /// How many times a live texture got another picture (`replace_texture`).
    pub texture_replacements: usize,
    pub mesh_draws: std::collections::HashMap<MeshHandle, Vec<blackbox_gfx::DrawRange>>,
    pub mesh_tangents: std::collections::HashMap<MeshHandle, Vec<[f32; 4]>>,
    pub normal_descriptors:
        std::collections::HashMap<blackbox_gfx::NormalMaterialHandle, blackbox_gfx::NormalMaterialDesc>,
    pub window_descriptors:
        std::collections::HashMap<blackbox_gfx::WindowMaterialHandle, blackbox_gfx::WindowMaterialDesc>,
    next_texture: usize,
    textures: std::collections::HashSet<TextureHandle>,
    track_textures: bool,
    track_meshes: bool,
    next_mesh: usize,
    descending_meshes: bool,
    track_sky: bool,
    next_sky: usize,
    normal_materials: std::collections::HashSet<blackbox_gfx::NormalMaterialHandle>,
    track_normal: bool,
    next_normal: usize,
    next_window: usize,
    pub resources: std::sync::Arc<std::sync::Mutex<ResourceCounts>>,
    /// Whether it reports `view_capture_to_ui`, and the requests it took when it did.
    view_capture_ui: bool,
    pub view_capture_ui_requests: Vec<ViewCaptureUi>,
    /// Captures asked for with `request_capture` (the readback path).
    pub capture_requests: usize,
    /// The size of each UI texture last replaced whole, and how many times each was replaced.
    pub ui_texture_sizes: std::collections::HashMap<UiTextureId, [u32; 2]>,
    pub ui_texture_uploads: std::collections::HashMap<UiTextureId, usize>,
    /// The texture redirects in force: the texture drawn wherever the key is used.
    pub redirects: std::collections::HashMap<TextureHandle, TextureHandle>,
}

impl NullBackend {
    pub fn new(caps: Capabilities) -> Self {
        let info =
            BackendInfo { renderer: caps.renderer, api: caps.api, adapter: "Null GPU".into(), driver: String::new() };
        Self {
            reflection: None,
            planar: None,
            shadow_casters: None,
            shadow_updates: 0,
            track_reflections: false,
            size: [1280, 720],
            projected: None,
            surroundings: Default::default(),
            info,
            caps,
            settings: GraphicsSettings::default(),
            experiments: Default::default(),
            lighting_rig: None,
            lighting_updates: 0,
            glossy_materials: Default::default(),
            track_glossy: false,
            next_glossy: 0,
            mesh_labels: Default::default(),
            texture_labels: Default::default(),
            texture_sizes: Default::default(),
            texture_replacements: 0,
            mesh_draws: Default::default(),
            mesh_tangents: Default::default(),
            normal_descriptors: Default::default(),
            window_descriptors: Default::default(),
            next_texture: 0,
            textures: Default::default(),
            track_textures: false,
            track_meshes: false,
            next_mesh: 0,
            descending_meshes: false,
            track_sky: false,
            next_sky: 0,
            normal_materials: Default::default(),
            track_normal: false,
            next_normal: 0,
            next_window: 0,
            resources: Default::default(),
            view_capture_ui: false,
            view_capture_ui_requests: Vec::new(),
            capture_requests: 0,
            ui_texture_sizes: Default::default(),
            ui_texture_uploads: Default::default(),
            redirects: Default::default(),
        }
    }

    /// Report that view captures can be shown as UI textures, and record the requests.
    pub fn with_view_capture_ui(mut self) -> Self {
        self.view_capture_ui = true;
        self
    }

    pub fn with_texture_tracking(mut self) -> Self {
        self.track_textures = true;
        self
    }

    pub fn with_reflection_tracking(mut self) -> Self {
        self.track_reflections = true;
        self
    }

    /// Track the live meshes and textures (`mesh_labels`, `texture_labels`) instead of handing out dummy handles.
    pub fn with_mesh_tracking(mut self) -> Self {
        self.track_meshes = true;
        self
    }

    /// Hand out mesh handles that fall as meshes are made, as a renderer reusing freed slots can: the order of handles
    /// then says nothing about the order of creation.
    pub fn with_descending_meshes(mut self) -> Self {
        self.descending_meshes = true;
        self
    }

    pub fn with_glossy_tracking(mut self) -> Self {
        self.track_glossy = true;
        self
    }

    pub fn with_normal_tracking(mut self) -> Self {
        self.track_normal = true;
        self
    }

    pub fn with_sky_tracking(mut self) -> Self {
        self.track_sky = true;
        self.track_meshes = true;
        self
    }
}

impl RenderBackend for NullBackend {
    fn set_focus_filter(&mut self, filter: blackbox_gfx::FocusFilter) {
        self.resources.lock().unwrap().focus_filter = filter;
        self.surroundings.focus = filter;
    }
    fn set_motion_blur(&mut self, blur: Option<blackbox_gfx::MotionBlur>) {
        self.resources.lock().unwrap().motion_blur = blur;
    }
    fn set_night_blend(&mut self, blend: Option<f32>) {
        self.surroundings.night = blend;
    }
    fn set_sky_state(&mut self, state: blackbox_gfx::SkyState) {
        self.surroundings.sky = state;
    }
    fn set_sun_glare(&mut self, glare: Option<blackbox_gfx::SunGlare>) {
        self.surroundings.sun_glare = glare.is_some();
    }
    fn set_colour_look(&mut self, look: blackbox_gfx::ColourLook) {
        self.surroundings.look = look;
    }
    fn set_colour_grade(&mut self, grade: Option<&blackbox_gfx::ColourGrade>) {
        self.surroundings.graded = grade.is_some();
    }
    fn set_local_lights(&mut self, lights: &[blackbox_gfx::LocalLight]) {
        self.surroundings.lamps = lights.len();
    }
    fn info(&self) -> &BackendInfo {
        &self.info
    }
    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }
    fn resize(&mut self, size: [u32; 2]) {
        self.size = size;
    }
    fn surface_size(&self) -> [u32; 2] {
        self.size
    }
    fn set_vsync(&mut self, _vsync: bool) {}
    fn apply_graphics(&mut self, requested: &GraphicsSettings) -> Resolved {
        let resolved = resolve(requested, &self.caps);
        self.settings = resolved.effective;
        resolved
    }
    fn graphics(&self) -> &GraphicsSettings {
        &self.settings
    }
    fn set_reflection_scene(&mut self, scene: Option<blackbox_gfx::ReflectionScene<'_>>) {
        if !self.track_reflections {
            return;
        }
        self.reflection = scene.map(|scene| ReflectionSnapshot {
            frame: scene.frame,
            quality: scene.quality,
            refresh: scene.refresh,
            faces: scene.faces.map(<[Instance]>::to_vec),
        });
    }
    fn render_size(&self) -> [u32; 2] {
        [1280, 720]
    }
    fn set_render_experiments(&mut self, options: blackbox_gfx::RenderExperiments) {
        self.experiments = options.sanitized();
    }
    fn render_experiments(&self) -> blackbox_gfx::RenderExperiments {
        self.experiments
    }
    fn set_shadow_casters(&mut self, casters: Option<&[Instance]>) {
        if !self.track_reflections {
            return;
        }
        self.shadow_updates += 1;
        self.shadow_casters = casters.map(<[Instance]>::to_vec);
    }
    fn set_planar_reflection_scene(&mut self, scene: Option<blackbox_gfx::PlanarReflectionScene<'_>>) {
        if !self.track_reflections {
            return;
        }
        self.planar = scene.map(|s| PlanarSnapshot {
            frame: s.frame,
            size: s.size,
            clip_plane: s.clip_plane,
            instances: s.instances.to_vec(),
            receivers: s.receivers.to_vec(),
        });
    }
    fn set_projected_reflection_scene(&mut self, scene: Option<blackbox_gfx::ProjectedReflectionScene<'_>>) {
        self.projected = scene.map(|scene| (scene.frame, scene.size, scene.blur, scene.instances.to_vec()));
    }
    fn create_texture(&mut self, desc: &TextureDesc<'_>) -> TextureHandle {
        if !self.track_meshes && !self.track_normal && !self.track_textures {
            return TextureHandle::from_raw(0);
        }
        let handle = TextureHandle::from_raw(self.next_texture);
        self.next_texture += 1;
        self.texture_labels.insert(handle, desc.label.to_owned());
        self.texture_sizes.insert(handle, [desc.width, desc.height, desc.mips.len() as u32]);
        if self.track_textures {
            self.textures.insert(handle);
            self.resources.lock().unwrap().textures += 1;
        }
        handle
    }
    fn destroy_texture(&mut self, handle: TextureHandle) {
        self.texture_labels.remove(&handle);
        self.texture_sizes.remove(&handle);
        if self.textures.remove(&handle) {
            let mut counts = self.resources.lock().unwrap();
            counts.textures -= 1;
            counts.texture_destructions += 1;
        }
    }
    fn replace_texture(&mut self, handle: TextureHandle, [width, height]: [u32; 2], _rgba: &[u8]) -> bool {
        let replaced = self.texture_sizes.get(&handle) == Some(&[width, height, 1]);
        self.texture_replacements += usize::from(replaced);
        replaced
    }
    /// Nothing is drawn, so a texture without its finest levels is as good as a whole one.
    fn resizes_textures(&self) -> bool {
        true
    }
    fn redirect_texture(&mut self, from: TextureHandle, to: Option<TextureHandle>) {
        match to {
            Some(to) => self.redirects.insert(from, to),
            None => self.redirects.remove(&from),
        };
    }
    fn create_mesh(&mut self, desc: &MeshDesc<'_>) -> MeshHandle {
        if !self.track_meshes {
            return MeshHandle::from_raw(0);
        }
        let raw = if self.descending_meshes { usize::from(u16::MAX) - self.next_mesh } else { self.next_mesh };
        let handle = MeshHandle::from_raw(raw);
        self.next_mesh += 1;
        self.mesh_labels.insert(handle, desc.label.to_owned());
        if self.track_normal {
            self.mesh_draws.insert(handle, desc.draws.clone());
            if desc.draws.iter().any(|draw| matches!(draw.shading, blackbox_gfx::Shading::WorldNormal(_))) {
                self.mesh_tangents.insert(handle, desc.tangents.unwrap_or_default().to_vec());
            }
        }
        self.resources.lock().unwrap().meshes += 1;
        handle
    }
    fn destroy_mesh(&mut self, handle: MeshHandle) {
        self.mesh_draws.remove(&handle);
        self.mesh_tangents.remove(&handle);
        if self.mesh_labels.remove(&handle).is_some() {
            let mut counts = self.resources.lock().unwrap();
            counts.meshes -= 1;
            counts.mesh_destructions += 1;
        }
    }
    fn create_normal_material(
        &mut self,
        desc: &blackbox_gfx::NormalMaterialDesc,
    ) -> Option<blackbox_gfx::NormalMaterialHandle> {
        if !self.track_normal {
            return None;
        }
        let handle = blackbox_gfx::NormalMaterialHandle::from_raw(self.next_normal);
        self.next_normal += 1;
        self.normal_materials.insert(handle);
        self.normal_descriptors.insert(handle, *desc);
        self.resources.lock().unwrap().normal_materials += 1;
        Some(handle)
    }
    fn create_window_material(
        &mut self,
        desc: &blackbox_gfx::WindowMaterialDesc,
    ) -> Option<blackbox_gfx::WindowMaterialHandle> {
        if !self.track_normal {
            return None;
        }
        let handle = blackbox_gfx::WindowMaterialHandle::from_raw(self.next_window);
        self.next_window += 1;
        self.window_descriptors.insert(handle, *desc);
        self.resources.lock().unwrap().window_materials += 1;
        Some(handle)
    }
    fn destroy_window_material(&mut self, handle: blackbox_gfx::WindowMaterialHandle) {
        if self.window_descriptors.remove(&handle).is_some() {
            let mut counts = self.resources.lock().unwrap();
            counts.window_materials -= 1;
            counts.window_destructions += 1;
        }
    }
    fn destroy_normal_material(&mut self, handle: blackbox_gfx::NormalMaterialHandle) {
        self.normal_descriptors.remove(&handle);
        if self.normal_materials.remove(&handle) {
            let mut counts = self.resources.lock().unwrap();
            counts.normal_materials -= 1;
            counts.normal_destructions += 1;
        }
    }
    fn create_sky_material(
        &mut self,
        _desc: &blackbox_gfx::SkyMaterialDesc,
    ) -> Option<blackbox_gfx::SkyMaterialHandle> {
        if !self.track_sky {
            return None;
        }
        let handle = blackbox_gfx::SkyMaterialHandle::from_raw(self.next_sky);
        self.next_sky += 1;
        self.resources.lock().unwrap().sky_materials += 1;
        Some(handle)
    }
    fn destroy_sky_material(&mut self, _handle: blackbox_gfx::SkyMaterialHandle) {
        let mut counts = self.resources.lock().unwrap();
        counts.sky_materials -= 1;
        counts.sky_destructions += 1;
    }
    fn create_glossy_material(&mut self, material: &GlossyMaterial) -> GlossyMaterialHandle {
        if !self.track_glossy {
            return GlossyMaterialHandle::from_raw(0);
        }
        let handle = GlossyMaterialHandle::from_raw(self.next_glossy);
        self.next_glossy += 1;
        self.glossy_materials.insert(handle, *material);
        handle
    }
    fn destroy_glossy_material(&mut self, handle: GlossyMaterialHandle) {
        if self.glossy_materials.remove(&handle).is_some() {
            self.resources.lock().unwrap().glossy_destructions += 1;
        }
    }
    fn set_lighting_rig(&mut self, rig: &LightingRig) {
        self.lighting_rig = Some(*rig);
        self.lighting_updates += 1;
    }
    fn set_environment(&mut self, _environment: Environment<'_>) {}
    fn set_effects(&mut self, layer: &EffectLayer) {
        self.surroundings.lens_drops = layer.distortion.as_ref().map_or(0, |d| d.regions.len());
        self.surroundings.particles = layer.particles.len();
    }
    fn set_surface_water(&mut self, water: blackbox_gfx::SurfaceWater) {
        self.surroundings.water = water;
    }
    fn update_ui_texture(&mut self, patch: &UiTexturePatch<'_>) {
        if patch.offset.is_some() {
            return;
        }
        self.ui_texture_sizes.insert(patch.id, patch.size);
        *self.ui_texture_uploads.entry(patch.id).or_default() += 1;
    }
    fn free_ui_texture(&mut self, _id: UiTextureId) {}
    fn set_ui_layer(&mut self, _layer: UiLayer) {}
    fn render(&mut self, _frame: &FrameParams, _instances: &[Instance]) -> Result<FrameStatus, RenderError> {
        Ok(FrameStatus::Presented)
    }
    fn request_capture(
        &mut self,
        _size: [u32; 2],
        _frame: &FrameParams,
        _instances: &[Instance],
    ) -> Result<CaptureId, RenderError> {
        self.capture_requests += 1;
        Ok(CaptureId::from_raw(0))
    }
    fn view_capture_to_ui(&self) -> bool {
        self.view_capture_ui
    }
    fn request_view_capture_ui(
        &mut self,
        _size: [u32; 2],
        _frame: &FrameParams,
        _instances: &[Instance],
        target: &ViewCaptureUi,
    ) -> Result<(), RenderError> {
        if !self.view_capture_ui {
            return Err(RenderError::Device("not supported".into()));
        }
        self.view_capture_ui_requests.push(*target);
        Ok(())
    }
    fn poll_capture(&mut self, _id: CaptureId) -> Option<Result<RgbaImage, RenderError>> {
        None
    }
    fn stats(&self) -> RenderStats {
        RenderStats::default()
    }
}
