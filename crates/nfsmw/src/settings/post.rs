//! The post-processing settings: tone mapping, bloom and anti-aliasing (docs/post-processing.md).
//! Each is independent and every default is off, which keeps the image exactly as it was.

use blackbox_gfx::{Antialiasing, PostSettings, Tonemap};

use super::Settings;

/// Bloom strength at each step of the setting (the renderer's `bloom_intensity`).
const LOW_BLOOM: f32 = 0.5;
const MEDIUM_BLOOM: f32 = 1.0;
const HIGH_BLOOM: f32 = 1.8;

/// The `post_tonemap` setting: the curve that maps the scene to the display range.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PostTonemap {
    /// No curve: values are clamped, as before the setting existed.
    #[default]
    Off,
    /// A filmic ACES curve. It adds contrast and darkens the image noticeably.
    Aces,
}

/// The `post_bloom` setting: glow around bright areas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PostBloom {
    #[default]
    Off,
    Low,
    Medium,
    High,
}

/// The `post_aa` setting: anti-aliasing of the 3D scene (the HUD and menus are never touched). `smaa` and `taa`
/// are spatial and temporal respectively; native supports SMAA 1x and falls back for TAA.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PostAa {
    #[default]
    Off,
    Fxaa,
    Smaa,
    Taa,
}

impl PostBloom {
    /// The renderer's bloom intensity; 0.0 means off.
    pub fn intensity(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Low => LOW_BLOOM,
            Self::Medium => MEDIUM_BLOOM,
            Self::High => HIGH_BLOOM,
        }
    }
}

/// What the renderer is asked to run for `settings`.
pub fn post_effects(settings: &Settings) -> PostSettings {
    let enhanced = f32::from(
        settings.appearance.style != super::VisualStyle::OriginalPc
            && settings.renderer == super::RendererKind::Blackbox,
    );
    PostSettings {
        auto_exposure: settings.appearance.auto_exposure.then_some(blackbox_gfx::settings::post::AutoExposure {
            compensation_ev: 0.0,
            min_ev: -0.125,
            max_ev: 0.45,
            brighten_rate: 1.1,
            darken_rate: 3.0,
            // In the ungraded image a lit street can be as low as -2.9 and a sunny road
            // in partial shade around -1.9. Only lift deep shadow and gently shade open sky.
            neutral_log_luminance: [-3.1, -1.8],
        }),
        sun_glare: settings.appearance.optics.sun_glare * enhanced,
        physical_bloom: settings.appearance.optics.physical_bloom * enhanced,
        vignette: settings.appearance.vignette,
        film: settings.film_effects(),
        colour_treatment_override: settings.visual_treatment.parameter_override(),
        colour_treatment: settings
            .appearance
            .treatment_strength
            .unwrap_or_else(|| settings.visual_treatment.strength())
            .clamp(0.0, 1.0),
        tonemap: match settings.post_tonemap {
            PostTonemap::Off => Tonemap::Off,
            PostTonemap::Aces => Tonemap::Aces,
        },
        bloom_intensity: settings.post_bloom.intensity(),
        antialiasing: match settings.post_aa {
            PostAa::Off => Antialiasing::Off,
            PostAa::Fxaa => Antialiasing::Fxaa,
            PostAa::Smaa => Antialiasing::Smaa,
            PostAa::Taa => Antialiasing::Taa,
        },
        ..PostSettings::default()
    }
}

/// Display-space midday look; Low is an enhanced half-strength blend.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VisualTreatment {
    #[default]
    Off,
    Low,
    High,
    /// The user-supplied Extra Options parameter override, separate from stock treatment.
    Reference,
}
impl VisualTreatment {
    pub const ALL: [Self; 4] = [Self::Off, Self::Low, Self::High, Self::Reference];
    pub fn parameter_override(self) -> Option<blackbox_gfx::ColourTreatmentOverride> {
        if self != Self::Reference {
            return None;
        }
        Some(blackbox_gfx::ColourTreatmentOverride {
            tint: [0.68, 0.62, 0.03],
            // Extra Options writes its "Saturation" value directly to Desaturation.
            desaturation: 0.80,
            colour_intensity: 0.75,
            black_intensity: 0.40,
        })
    }
    pub fn strength(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Low => 0.5,
            Self::High | Self::Reference => 1.0,
        }
    }
}
names!(
    VisualTreatment,
    "off, low, high or reference",
    [(Self::Off, "off"), (Self::Low, "low"), (Self::High, "high"), (Self::Reference, "reference")]
);

names!(PostTonemap, "off or aces", [(Self::Off, "off"), (Self::Aces, "aces")]);
names!(
    PostBloom,
    "off, low, medium or high",
    [(Self::Off, "off"), (Self::Low, "low"), (Self::Medium, "medium"), (Self::High, "high")]
);
names!(
    PostAa,
    "off, fxaa, smaa or taa",
    [(Self::Off, "off"), (Self::Fxaa, "fxaa"), (Self::Smaa, "smaa"), (Self::Taa, "taa")]
);

#[test]
fn auto_exposure_reserves_lift_for_dark_roads() {
    let mut settings = Settings::from(super::Partial::default());
    settings.appearance.auto_exposure = false;
    let authored = post_effects(&settings);
    assert!(authored.auto_exposure.is_none());
    settings.appearance.auto_exposure = true;
    let adapted = post_effects(&settings);
    assert_eq!(PostSettings { auto_exposure: None, ..adapted }, authored);
    let meter = adapted.auto_exposure.unwrap();
    let [low, high] = meter.neutral_log_luminance;
    assert!((-3.5..=-2.9).contains(&low), "lift dark roads but leave a lit street alone");
    assert!((-1.9..-1.3).contains(&high), "keep ordinary daylight neutral and shade low sun");
    assert!((-0.2..0.0).contains(&meter.min_ev));
    assert!(meter.max_ev > 0.0 && meter.max_ev < 0.5);
}
