//! Glossy shading: the lighting rig, per-material constants and the environment, for models
//! (vehicle bodies, rims, glass) that shine.
//!
//! A glossy draw lights its texture with three directional lights, adds a sun-style highlight
//! and mixes in a reflection of the environment cube map, with every ramp driven by how much
//! the surface faces the viewer. See `docs/specs/car-assembly.md` §8 for the maths.

use glam::Vec3;

/// One directional light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionalLight {
    /// Unit vector from the surface towards the light (world space).
    pub to_light: Vec3,
    /// Linear RGB intensity.
    pub color: Vec3,
}

impl DirectionalLight {
    /// A light shining from `to_light` (any length; a zero vector gives a light from above).
    pub fn new(to_light: Vec3, color: Vec3) -> Self {
        Self { to_light: to_light.try_normalize().unwrap_or(Vec3::Z), color }
    }
}

/// The three lights every glossy surface is lit by. The first is the sun: it also casts the
/// highlight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightingRig {
    pub lights: [DirectionalLight; 3],
    /// Added to the summed light colour (0 in the original shader; a way to lift shadows).
    pub ambient: Vec3,
    /// Per-frame specular multiplier of the vertex-lit families; ignored by Custom.
    pub material_specular_scale: f32,
}

impl Default for LightingRig {
    /// A neutral studio rig: a warm key from above and the front, a cool fill from the left and a
    /// back light from the right.
    fn default() -> Self {
        Self {
            lights: [
                DirectionalLight::new(Vec3::new(0.35, -0.3, 1.0), Vec3::new(0.95, 0.92, 0.86)),
                DirectionalLight::new(Vec3::new(-0.2, 1.0, 0.35), Vec3::new(0.35, 0.4, 0.5)),
                DirectionalLight::new(Vec3::new(-1.0, -0.5, 0.2), Vec3::new(0.3, 0.3, 0.34)),
            ],
            ambient: Vec3::ZERO,
            material_specular_scale: 1.0,
        }
    }
}

/// Arithmetic family of a registered glossy material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GlossyModel {
    /// Existing custom lighting, atmospheric fog and optional enhancements.
    #[default]
    Custom,
    /// Vertex-lit ramps, interpolated half-vector highlight and full environment gain.
    VertexLit,
    /// Vertex-lit ramps, reflected-light highlight and half environment gain.
    /// The current backend's visibility approximates the source projected shadows.
    Shadowed,
}

/// Opt-in surface response for the Custom arithmetic family.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GlossySurface {
    /// Perceptual roughness, in 0..1, independent of authored material ramp exponents.
    pub roughness: f32,
    /// Scales the optional global coat experiment, in 0..1.
    pub coat: f32,
    /// Generic layer model; Legacy retains the earlier rough-surface response.
    pub kind: SurfaceKind,
}

/// Material layers, independently selected from the legacy arithmetic family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum SurfaceKind {
    #[default]
    Legacy = 1,
    Coated = 2,
    Metallic = 3,
    Pearl = 4,
    Conductor = 5,
    Glass = 6,
    Composite = 7,
    PaintedMetal = 8,
    Rubber = 9,
    Diffuse = 10,
    /// Coloured reflective body finish; unlike bare metal it uses the composite skin colour.
    TintedChrome = 11,
    /// Experimental self-lit surface, with emission derived from bright texture features.
    Emissive = 12,
    /// Red lamp body, distinct from a white headlamp emitter.
    EmissiveRed = 13,
    /// Low-output red lens using the same artwork as its brighter stop state.
    RunningRed = 14,
    /// A printed surface with a small, shielded light above it.
    LitPanel = 15,
}

/// Shading constants of one material. Each ramp runs from its `min` where the surface is seen
/// edge-on to `min + range` where it faces the viewer head-on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlossyMaterial {
    pub model: GlossyModel,
    /// Preserve authored diffuse response and skip primary-subject reflection correction.
    /// Suitable for background actors that share the reflection capture.
    pub background_actor: bool,
    /// A hemispheric ambient floor for a surface of a converted mod car (the original shader has no ambient term, so a
    /// panel that faces away from every light is black). The light a surface gets is raised to `ambient_floor` times the
    /// rig's fill colours, strongest for upward normals and 40 percent weaker for downward ones. Zero (the default) adds
    /// nothing, which is what the stock cars use; it applies to every `GlossyModel` of the material.
    pub ambient_floor: f32,
    /// The alpha channel of an opaque base texture selects a smoother coat.
    pub coat_mask: bool,
    /// Optional secondary surface over the base, covered by the skin alpha.
    pub overlay: Option<GlossySurface>,
    /// Filter oriented flake glints below the clear layer.
    pub directional_flakes: bool,
    /// Exposed paint may acquire a water film when the scene is wet.
    pub wettable: bool,
    /// A clear cover over its own artwork, such as lamp glass: layered paint gives it the reflection of glass.
    pub clear_cover: bool,
    /// Optional Custom-only surface response. None preserves the legacy equations.
    pub surface: Option<GlossySurface>,
    /// RGBA multiplier of the lit texture; alpha scales the highlight and the reflection, and
    /// the blended draw's opacity.
    pub diffuse_min: [f32; 4],
    pub diffuse_range: [f32; 4],
    pub specular_min: [f32; 3],
    pub specular_range: [f32; 3],
    /// Exponent of the facing term in the specular ramp.
    pub specular_power: f32,
    /// Strength of the environment reflection.
    pub envmap_min: f32,
    pub envmap_range: f32,
    /// Exponent of the facing term in the reflection ramp.
    pub envmap_power: f32,
}

impl Default for GlossyMaterial {
    /// A plain, slightly shiny surface.
    fn default() -> Self {
        Self {
            model: GlossyModel::Custom,
            background_actor: false,
            ambient_floor: 0.0,
            coat_mask: false,
            overlay: None,
            directional_flakes: false,
            wettable: false,
            clear_cover: false,
            surface: None,
            diffuse_min: [1.0; 4],
            diffuse_range: [0.0; 4],
            specular_min: [0.2; 3],
            specular_range: [0.0; 3],
            specular_power: 2.0,
            envmap_min: 0.1,
            envmap_range: 0.0,
            envmap_power: 1.0,
        }
    }
}

/// A sky for the environment reflection: three colours blended by the direction's height
/// (+z is up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyGradient {
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    pub ground: [f32; 3],
}

impl Default for SkyGradient {
    /// A daylight sky over a grey road.
    fn default() -> Self {
        Self { zenith: [0.30, 0.48, 0.78], horizon: [0.78, 0.84, 0.90], ground: [0.22, 0.23, 0.25] }
    }
}

/// What the glossy environment reflection shows.
#[derive(Debug, Clone, Copy)]
pub enum Environment<'a> {
    /// A procedural sky.
    Sky(SkyGradient),
    /// A cube map: six square RGBA8 faces of `size` by `size` pixels, in the order +X, -X, +Y, -Y, +Z, -Z.
    Faces { size: u32, faces: [&'a [u8]; 6] },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_are_normalised() {
        let light = DirectionalLight::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ONE);
        assert!((light.to_light - Vec3::Z).length() < 1e-6);
        assert_eq!(DirectionalLight::new(Vec3::ZERO, Vec3::ONE).to_light, Vec3::Z);
        for light in LightingRig::default().lights {
            assert!((light.to_light.length() - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn default_rig_key_light_is_above() {
        assert!(LightingRig::default().lights[0].to_light.z > 0.5);
    }
}
