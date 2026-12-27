//! The user's graphics options: post effects, anti-aliasing, render scale, upscaling and ray tracing.
//!
//! All pure data and pure helpers. What a renderer can actually run is decided by
//! [`resolve`](crate::resolve) against its [`Capabilities`](crate::Capabilities).

pub mod filtering;
pub use filtering::TextureFiltering;
pub mod ao;
pub use ao::{AoMethod, AoQuality, AoSettings};
pub mod shadows;
pub use shadows::{ShadowQuality, ShadowTuning};
pub mod post;
pub mod ray_tracing;
pub mod reconstruction;
pub mod render_scale;
pub mod upscale;

pub use post::{Antialiasing, MAX_EXPOSURE, MIN_EXPOSURE, PostEffect, PostSettings, Tonemap};
pub use ray_tracing::RayTracing;
pub use reconstruction::RayReconstruction;
pub use render_scale::{DEFAULT_RENDER_SCALE, MAX_RENDER_SCALE, MIN_RENDER_SCALE, clamp_render_scale, scaled_size};
pub use upscale::{
    DEFAULT_UPSCALE_SHARPNESS, MAX_TEXTURE_LOD_BIAS, MIN_TEXTURE_LOD_BIAS, UpscaleQuality, Upscaler,
    clamp_texture_lod_bias, clamp_upscale_sharpness, fsr1_active, rcas_stops, suggested_temporal_texture_lod_bias,
    suggested_texture_lod_bias,
};

/// Everything a user can ask of the renderer, in one value. This is what is *requested*; the
/// renderer's capabilities decide what is *effective* (see [`resolve`](crate::resolve)).
///
/// [`Default`] preserves scene sampling at 8x, with no post effects, bilinear upscaling at native size and no ray tracing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphicsSettings {
    /// Post effects, including the anti-aliasing method.
    pub post: PostSettings,
    pub reflections: crate::ReflectionQuality,
    pub texture_filtering: TextureFiltering,
    /// Size of the car cube faces and the rear-view mirror picture, and power-of-two rounding of the faces.
    pub reflection_resolution: crate::reflection::ReflectionResolution,
    /// Multiplies the rear-view mirror picture; [`MirrorTint::NONE`](crate::MirrorTint::NONE) leaves it as captured.
    pub mirror_tint: crate::reflection::MirrorTint,
    /// How far the car cube and the mirror reach: unlimited, or the original's 100 m and 192 m.
    pub reflection_distance: crate::reflection::distance::ReflectionDistance,
    /// Which screen height the car cube's scenery detail follows: its own face, or the main view's.
    pub reflection_lod: crate::reflection::lod::ReflectionLod,
    /// What the car cube adds to the scenery: nothing, or the traffic cars.
    pub reflection_content: crate::reflection::content::ReflectionContent,
    /// Multiplies the environment reflection on the vehicles' glossy material.
    pub vehicle_reflection_brightness: crate::reflection::brightness::VehicleBrightness,
    pub ao: AoSettings,
    pub shadows: ShadowQuality,
    pub upscaler: Upscaler,
    /// Sets the render size of a temporal upscaler.
    pub upscale_quality: UpscaleQuality,
    /// DLSS SR model (0 uses the NVIDIA default, 11-13 select K/L/M).
    pub dlss_model: u32,
    pub ray_reconstruction: RayReconstruction,
    /// Render size relative to the output, for the spatial upscalers ([`MIN_RENDER_SCALE`]..=[`MAX_RENDER_SCALE`]).
    pub render_scale: f32,
    /// RCAS sharpness of FSR 1, 0.0..=1.0.
    pub upscale_sharpness: f32,
    pub ray_tracing: RayTracing,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            post: PostSettings::default(),
            reflections: crate::ReflectionQuality::Off,
            texture_filtering: TextureFiltering::default(),
            reflection_resolution: crate::reflection::ReflectionResolution::default(),
            mirror_tint: crate::reflection::MirrorTint::NONE,
            reflection_distance: Default::default(),
            reflection_lod: Default::default(),
            reflection_content: Default::default(),
            vehicle_reflection_brightness: Default::default(),
            ao: AoSettings::default(),
            shadows: ShadowQuality::Off,
            upscaler: Upscaler::default(),
            upscale_quality: UpscaleQuality::default(),
            dlss_model: 0,
            ray_reconstruction: RayReconstruction::default(),
            render_scale: DEFAULT_RENDER_SCALE,
            upscale_sharpness: DEFAULT_UPSCALE_SHARPNESS,
            ray_tracing: RayTracing::Off,
        }
    }
}

impl GraphicsSettings {
    /// The values clamped into their ranges; non-finite values fall back to the defaults.
    pub fn sanitized(self) -> Self {
        Self {
            post: self.post.sanitized(),
            dlss_model: match self.dlss_model {
                11..=13 => self.dlss_model,
                _ => 0,
            },
            ray_reconstruction: self.ray_reconstruction.sanitized(),
            ao: self.ao.sanitized(),
            render_scale: clamp_render_scale(self.render_scale),
            upscale_sharpness: clamp_upscale_sharpness(self.upscale_sharpness),
            reflection_resolution: self.reflection_resolution.sanitized(),
            vehicle_reflection_brightness: self.vehicle_reflection_brightness.sanitized(),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_asks_for_nothing() {
        let s = GraphicsSettings::default();
        assert!(s.post.effects().is_empty());
        assert_eq!((s.upscaler, s.render_scale, s.ray_tracing), (Upscaler::Bilinear, 1.0, RayTracing::Off));
        assert_eq!(s.sanitized(), s);
    }

    #[test]
    fn sanitizing_clamps_every_numeric_field() {
        let wild = GraphicsSettings {
            post: PostSettings { exposure: 100.0, ..PostSettings::default() },
            render_scale: 9.0,
            upscale_sharpness: f32::NAN,
            vehicle_reflection_brightness: crate::reflection::brightness::VehicleBrightness(9.0),
            ..GraphicsSettings::default()
        };
        let clean = wild.sanitized();
        assert_eq!(clean.post.exposure, MAX_EXPOSURE);
        assert_eq!(clean.render_scale, MAX_RENDER_SCALE);
        assert_eq!(clean.upscale_sharpness, DEFAULT_UPSCALE_SHARPNESS);
        assert_eq!(clean.vehicle_reflection_brightness.0, 3.0);
    }

    #[test]
    fn the_reflection_extras_default_to_the_port_picture() {
        let s = GraphicsSettings::default();
        assert_eq!(s.reflection_distance, crate::reflection::distance::ReflectionDistance::Unlimited);
        assert_eq!(s.reflection_lod, crate::reflection::lod::ReflectionLod::Capture);
        assert_eq!(s.reflection_content, crate::reflection::content::ReflectionContent::Original);
        assert_eq!(s.vehicle_reflection_brightness.0, 1.0);
    }
}
