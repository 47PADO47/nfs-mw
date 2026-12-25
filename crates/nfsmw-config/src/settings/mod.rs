//! The keys of the config file that a tool outside the game sets.

pub mod advanced;
pub mod basics;
pub mod mods;
pub mod setting;
pub mod shared;

/// The keys of the config file a graphics preset stands for. A key that is in the file wins over the preset, so a tool that sets
/// `graphics_preset` takes these out first. The game checks this list against its presets.
pub const PRESET_KEYS: [&str; 12] = [
    "car_shading",
    "collision_sparks",
    "post_aa",
    "post_bloom",
    "post_tonemap",
    "ray_tracing",
    "render_scale",
    "skid_marks",
    "smoke_quality",
    "speed_trails",
    "tire_smoke",
    "upscaler",
];
