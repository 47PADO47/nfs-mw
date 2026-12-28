//! Reusable wgpu passes for EA Black Box renderers.
//!
//! Every pass takes plain wgpu inputs (`&Device`, `&Queue`, a `&mut CommandEncoder` or a `RenderPass`,
//! texture views, target formats) and [`blackbox_gfx`] data (`EffectLayer`, `UiLayer`, ...), and knows
//! nothing about the renderer that calls it. The native renderer calls them from its frame; a renderer
//! built on another engine can call the same code from its own render loop with its own encoder.
//!
//! See the README for the call sequence of each pass.

// Proving that wgpu handles are Send and Sync nests deeper than the default limit on Linux.
#![recursion_limit = "256"]

mod batch;
mod bind_cache;
mod colour_cube;
pub mod compile;
mod effects;
#[cfg(test)]
mod effects_tests;
mod filter;
#[cfg(test)]
mod filter_tests;
mod flames;
mod fog_lights;
mod fsr1;
#[cfg(test)]
mod fsr1_tests;
mod haze;
mod light_fog;
mod marker_rings;
pub use light_fog::FogView;
pub mod pipeline_cache;
mod radial_blur;
#[cfg(test)]
mod radial_blur_tests;
mod rainfall;
#[cfg(test)]
mod shader_tests;
#[cfg(test)]
mod soft_particle_tests;
mod soft_particles;
#[cfg(test)]
mod soft_textured_tests;
mod sun_shafts;
mod textured_effects;
mod ui;
#[cfg(test)]
mod ui_tests;
mod world;

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

pub use batch::Batch;
pub use bind_cache::BindCache;
pub use colour_cube::{COLOUR_CUBE_WGSL, ColourCubeIo, ColourCubePass};

/// The WGSL of the world effects without a shadow-reception hook (`vs_main` and the `fs_*` stages).
pub const EFFECTS_BASE_WGSL: &str = concat!(
    include_str!("shaders/liquid_wake.wgsl"),
    include_str!("shaders/body_rain.wgsl"),
    include_str!("shaders/windblown.wgsl"),
    include_str!("shaders/effects.wgsl")
);
/// Fog on the ground: `fog_path`, `fog_glow` and `weather_fogged`, for shaders that declare the whole [`Globals`].
pub const WEATHER_FOG_WGSL: &str = include_str!("shaders/weather_fog.wgsl");
pub(crate) const SOFT_PARTICLES_WGSL: &str = concat!(
    include_str!("shaders/liquid_wake.wgsl"),
    include_str!("shaders/body_rain.wgsl"),
    include_str!("shaders/windblown.wgsl"),
    include_str!("shaders/soft_particles.wgsl"),
    include_str!("shaders/soft_textured.wgsl")
);

/// The hook that leaves the streaks and glows unshadowed, and the one that makes the vertices that ask for it take the
/// sun's shadow. The second needs the shadow receiver (`direct_visibility`, `shadow_data`) in front, with its bind
/// group at 1; see [`ShadowReceiver`].
pub const EFFECTS_UNSHADOWED_WGSL: &str = include_str!("shaders/effects_unshadowed.wgsl");
pub const EFFECTS_SHADOWED_WGSL: &str = include_str!("shaders/effects_shadowed.wgsl");

/// The WGSL of the world effects (`vs_main` and the `fs_*` stages), for renderers that build their own
/// effect pipelines. [`TexturedEffects`] and [`Effects::new`] use this source, with no shadows.
pub const EFFECTS_WGSL: &str = concat!(
    include_str!("shaders/liquid_wake.wgsl"),
    include_str!("shaders/body_rain.wgsl"),
    include_str!("shaders/windblown.wgsl"),
    include_str!("shaders/effects.wgsl"),
    include_str!("shaders/effects_unshadowed.wgsl")
);

pub use effects::{Effects, LocalFogShadows, ShadowReceiver, SoftDraw};
pub use filter::{Blend, Draw, Filter, POST_COMMON_WGSL, Params, depth_filter_source, filter_source};
pub use fsr1::{FSR1_EASU, FSR1_RCAS, Fsr1Io, Fsr1Pass, Fsr1Stage, RcasScale, fsr1_passes};
pub use radial_blur::{RADIAL_MAX_TAPS, RadialBlur, RadialBlurIo, RadialBlurSettings};
pub use rainfall::{RainPass, RainView};
pub use soft_particles::SoftParticles;
pub use sun_shafts::SunShafts;
pub use textured_effects::TexturedEffects;
pub use ui::{UiPass, UiTextureError};
pub use world::{DEPTH_FORMAT, EFFECT_VERTEX_ATTRIBUTES, Globals, HDR_FORMAT, WorldBindings, create_depth, write_mask};
