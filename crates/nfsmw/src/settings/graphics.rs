//! The settings as the renderer takes them: one [`GraphicsSettings`] request (docs/renderers.md).
//!
//! This is only the *request*. What a renderer actually runs is decided by `blackbox_gfx::resolve` against its
//! capabilities, after the graphics preset has filled in the keys the player did not set.

use blackbox_gfx::{AoSettings, GraphicsSettings};

use super::{Settings, post_effects};

impl Settings {
    /// What the settings ask of the renderer: the post effects, the upscaler with its render scale and sharpness.
    pub fn graphics(&self) -> GraphicsSettings {
        GraphicsSettings {
            reflections: self.reflections,
            texture_filtering: self.texture_filtering,
            shadows: match self.renderer {
                super::RendererKind::Blackbox if self.appearance.lighting.sun_shadows => {
                    blackbox_gfx::ShadowQuality::Off
                }
                _ => self.shadows,
            },
            reflection_resolution: blackbox_gfx::reflection::ReflectionResolution {
                cube: self.reflection_cube_size,
                mirror: self.reflection_mirror_size,
                pow2: self.reflection_pow2,
            },
            mirror_tint: self.mirror_tint,
            reflection_distance: self.reflection_extra.distance,
            reflection_lod: self.reflection_extra.lod,
            reflection_content: self.reflection_extra.content,
            vehicle_reflection_brightness: self.reflection_extra.brightness,
            post: post_effects(self),
            upscaler: self.upscaler.upscaler(),
            render_scale: self.render_scale.factor(),
            upscale_sharpness: self.upscale_sharpness.amplitude(),
            upscale_quality: self.upscale_quality.mode(),
            dlss_model: self.appearance.dlss_model.sdk_value(),
            ray_reconstruction: self.appearance.ray_reconstruction.request(),
            ray_tracing: self.ray_tracing.level(),
            ao: AoSettings {
                quality: self.ao,
                intensity: self.ao_intensity.amplitude(),
                compare: self.ao_compare,
                depth_mips: self.ao_depth_mips,
                method: self.ao_method,
                bent_normals: self.appearance.lighting.bent_normal_ao
                    && self.appearance.lighting.world_skylight
                    && self.appearance.lighting.world_skylight_strength > 0.0
                    && self.appearance.lighting.shadow_projection.is_none(),
                ..AoSettings::default()
            },
        }
    }
}
