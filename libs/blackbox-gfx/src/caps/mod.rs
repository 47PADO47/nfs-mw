//! What a renderer can do, and how a request is mapped onto it.

mod presets;
mod resolve;
#[cfg(test)]
mod resolve_tests;
mod set;
mod setting;

pub use resolve::{Downgrade, Note, Resolved, resolve};
pub use set::{AaSet, EnumSet, RestartSet, SetMember, TonemapSet, UpscalerSet};
pub use setting::Setting;

use crate::{Antialiasing, GraphicsApi, GraphicsSettings, MAX_RENDER_SCALE, MIN_RENDER_SCALE, Tonemap, Upscaler};

/// The denoiser a renderer has for ray-traced lighting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Denoiser {
    /// NVIDIA DLSS Ray Reconstruction.
    DlssRr,
    /// The renderer's own filters.
    BuiltIn,
}

/// Whether and how well a renderer ray-traces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RtSupport {
    /// No hardware ray queries, or the renderer does not do ray tracing.
    #[default]
    None,
    /// Ray-traced lighting works; without a denoiser it is noisy.
    Available { denoiser: Option<Denoiser> },
}

impl RtSupport {
    pub fn is_available(self) -> bool {
        matches!(self, Self::Available { .. })
    }
}

/// What a backend can run, fixed once it is created. [`resolve`] maps a request onto it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capabilities {
    /// Which renderer this is ("blackbox", "bevy"), for messages.
    pub renderer: &'static str,
    pub api: GraphicsApi,
    /// Whether DXT (BC1 to BC3) textures upload without CPU decoding.
    pub compressed_bc: bool,
    /// Largest effective scene-surface anisotropy; 1 means trilinear only.
    pub max_texture_anisotropy: u16,
    /// Whether the scene can be drawn in an HDR format (bloom and tone mapping need it).
    pub hdr_targets: bool,
    pub antialiasing: AaSet,
    pub upscalers: UpscalerSet,
    pub tonemaps: TonemapSet,
    pub bloom: bool,
    /// Display-space colour grading.
    pub scene_treatment: bool,
    /// 3D look-up table colour grading ([`RenderBackend::set_colour_grade`](crate::RenderBackend::set_colour_grade)).
    pub colour_cube: bool,
    /// The speed and pursuit radial blur ([`FocusFilter::radial_blur`](crate::FocusFilter)).
    pub radial_blur: bool,
    /// Frame generation (DLSS or FSR 3 interpolating frames). No renderer has it yet; the menu row reads
    /// "Unavailable" until one reports it.
    pub frame_generation: bool,
    /// NVIDIA Reflex.
    pub reflex: bool,
    /// AMD Anti-Lag 2, which the Reflex setting switches on a Radeon.
    pub anti_lag: bool,
    /// Scenery captures for local environment-map reflections.
    pub local_reflections: bool,
    pub projected_reflections: bool,
    pub ambient_occlusion: bool,
    pub soft_shadows: bool,
    /// The backend draws sun shadows from the list given to `set_shadow_casters`, so the frame's instance list need
    /// not carry off-screen casters.
    pub separate_shadow_casters: bool,
    /// `request_view_capture` never draws the UI layer, so a caller need not hide its UI around it.
    pub view_capture_without_ui: bool,
    pub ray_tracing: RtSupport,
    /// Smallest and largest render scale. A temporal upscaler's quality mode must fit in it too.
    pub render_scale: (f32, f32),
    /// Settings that need a restart to change on this backend.
    pub restart_required: RestartSet,
}

impl Capabilities {
    /// The least a renderer can be: no anti-aliasing, upscaling, tone mapping, bloom or ray tracing,
    /// the render scale fixed at 1.0, and nothing needing a restart. Build real capabilities from it.
    pub fn baseline(renderer: &'static str, api: GraphicsApi) -> Self {
        Self {
            renderer,
            api,
            compressed_bc: false,
            max_texture_anisotropy: 1,
            hdr_targets: false,
            antialiasing: AaSet::of(&[Antialiasing::Off]),
            upscalers: UpscalerSet::of(&[Upscaler::Off]),
            tonemaps: TonemapSet::of(&[Tonemap::Off]),
            bloom: false,
            scene_treatment: false,
            colour_cube: false,
            radial_blur: false,
            frame_generation: false,
            reflex: false,
            anti_lag: false,
            local_reflections: false,
            projected_reflections: false,
            ambient_occlusion: false,
            soft_shadows: false,
            separate_shadow_casters: false,
            view_capture_without_ui: false,
            ray_tracing: RtSupport::None,
            render_scale: (1.0, 1.0),
            restart_required: RestartSet::empty(),
        }
    }

    /// The widest render scale range the settings types allow.
    pub const fn full_render_scale() -> (f32, f32) {
        (MIN_RENDER_SCALE, MAX_RENDER_SCALE)
    }

    /// The settings that changed from `old` to `new` and need a restart on this backend.
    pub fn restart_needed(&self, old: &GraphicsSettings, new: &GraphicsSettings) -> RestartSet {
        old.changed_settings(new).intersection(self.restart_required)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RayTracing;

    #[test]
    fn the_baseline_offers_only_off() {
        let caps = Capabilities::baseline("test", GraphicsApi::Vulkan);
        assert_eq!(caps.antialiasing.len(), 1);
        assert!(caps.upscalers.contains(Upscaler::Off) && caps.upscalers.len() == 1);
        assert!(caps.tonemaps.contains(Tonemap::Off) && caps.tonemaps.len() == 1);
        assert!(!caps.ray_tracing.is_available() && !caps.bloom);
        assert_eq!(caps.render_scale, (1.0, 1.0));
    }

    #[test]
    fn restart_needed_is_the_changed_restart_settings() {
        let mut caps = Capabilities::baseline("test", GraphicsApi::Auto);
        caps.restart_required = RestartSet::of(&[Setting::RayTracing]);
        let old = GraphicsSettings::default();
        let mut new = old;
        new.upscaler = Upscaler::Fsr1;
        assert!(caps.restart_needed(&old, &new).is_empty());
        new.ray_tracing = RayTracing::High;
        assert_eq!(caps.restart_needed(&old, &new), RestartSet::of(&[Setting::RayTracing]));
    }

    #[test]
    fn the_full_render_scale_matches_the_settings_range() {
        assert_eq!(Capabilities::full_render_scale(), (0.25, 2.0));
    }
}
