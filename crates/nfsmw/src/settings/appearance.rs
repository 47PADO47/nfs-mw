//! Canonical style/quality requests shared by the menu, F8 and render bridge.
mod budgets;
pub mod display;
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Optics {
    /// Bloom. The name in the file dates from when there was another kind too.
    pub physical_bloom: f32,
    pub sun_glare: f32,
}
pub mod colour;
pub mod film;
mod persistence;
pub mod reconstruction;
pub mod registry;
pub(crate) mod shadows;
#[cfg(test)]
mod style_tests;
#[cfg(test)]
mod tests;

use super::{
    CarShading, GraphicsPreset, Partial, Percent, PostAa, PostTonemap, Settings, ShadowQuality, SparkStyle,
    VisualTreatment,
};
use blackbox_gfx::{AoQuality, ReflectionQuality, RenderExperiments};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VisualStyle {
    OriginalPc,
    Enhanced,
    #[default]
    Custom,
}
names!(
    VisualStyle,
    "original-pc, enhanced or custom",
    [(Self::OriginalPc, "original-pc"), (Self::Enhanced, "enhanced"), (Self::Custom, "custom")]
);
impl VisualStyle {
    pub const ALL: [Self; 3] = [Self::OriginalPc, Self::Enhanced, Self::Custom];
    /// The style's English name, for the F8 graphics lab (which stays in English).
    pub fn label(self) -> &'static str {
        match self {
            Self::OriginalPc => "Original PC (incomplete)",
            Self::Enhanced => "Enhanced",
            Self::Custom => "Custom",
        }
    }
    /// The style's name in the current language, as the options show it.
    pub fn menu_label(self) -> String {
        let id = match self {
            Self::OriginalPc => "options-style-original-pc",
            Self::Enhanced => "options-enhanced",
            Self::Custom => "options-custom",
        };
        crate::i18n::text(id, &crate::i18n::Args::new())
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Quality {
    Low,
    Balanced,
    #[default]
    High,
    VeryHigh,
}
names!(
    Quality,
    "low, balanced, high or very-high",
    [(Self::Low, "low"), (Self::Balanced, "balanced"), (Self::High, "high"), (Self::VeryHigh, "very-high")]
);
impl Quality {
    pub const ALL: [Self; 4] = [Self::Low, Self::Balanced, Self::High, Self::VeryHigh];
    pub fn offered(renderer: super::RendererKind) -> &'static [Self] {
        match renderer {
            super::RendererKind::Blackbox => &Self::ALL,
            super::RendererKind::Bevy => &[Self::Low, Self::Balanced, Self::High],
        }
    }
    /// The quality's name in the current language, as the options show it.
    pub fn label(self) -> String {
        let id = match self {
            Self::Low => "options-low",
            Self::Balanced => "options-medium",
            Self::High => "options-high",
            Self::VeryHigh => "options-ultra",
        };
        crate::i18n::text(id, &crate::i18n::Args::new())
    }
    /// The name of the preset that sets everything to this quality.
    pub fn preset_label(self) -> String {
        let id = match self {
            Self::Low => "options-preset-performance",
            Self::Balanced => "options-balanced",
            Self::High => "options-high",
            Self::VeryHigh => "options-ultra",
        };
        crate::i18n::text(id, &crate::i18n::Args::new())
    }
}
/// User-selected DLSS Super Resolution model; frame generation chooses its own model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DlssModel {
    #[default]
    #[serde(alias = "current")]
    Auto,
    K,
    L,
    M,
}
impl DlssModel {
    pub const ALL: [Self; 4] = [Self::Auto, Self::K, Self::L, Self::M];
    pub const fn sdk_value(self) -> u32 {
        match self {
            Self::Auto => 0,
            Self::K => 11,
            Self::L => 12,
            Self::M => 13,
        }
    }
}
impl std::fmt::Display for DlssModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Auto => "Auto",
            Self::K => "Preset K",
            Self::L => "Preset L",
            Self::M => "Preset M",
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Appearance {
    pub display: display::DisplayTuning,
    pub style: VisualStyle,
    pub quality: Quality,
    pub lighting: RenderExperiments,
    pub treatment_strength: Option<f32>,
    pub auto_exposure: bool,
    pub optics: Optics,
    pub vignette: f32,
    pub film: film::Film,
    pub colour: colour::Colour,
    pub dlss_model: DlssModel,
    pub ray_reconstruction: reconstruction::RayReconstruction,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            display: Default::default(),
            style: Default::default(),
            quality: Default::default(),
            treatment_strength: None,
            auto_exposure: false,
            optics: Optics::default(),
            vignette: 0.0,
            film: Default::default(),
            colour: Default::default(),
            dlss_model: DlssModel::Auto,
            ray_reconstruction: Default::default(),
            lighting: RenderExperiments {
                original_world_materials: true,
                street_optics: true,
                vehicle_glare: true,
                road_drainage: true,
                ..Default::default()
            },
        }
    }
}
impl Appearance {
    pub(crate) fn read(value: &toml::Value, origin: &str) -> Option<Self> {
        persistence::read(value, origin)
    }
    pub(crate) fn value(self) -> anyhow::Result<toml::Value> {
        persistence::value(self)
    }
    pub(crate) fn merge(self, existing: Option<&toml::Value>) -> anyhow::Result<toml::Value> {
        persistence::merge(existing, self.value()?)
    }
}
impl Settings {
    pub fn select_visual_style(&mut self, style: VisualStyle) {
        self.appearance.style = style;
        if style == VisualStyle::Custom {
            return;
        }
        // The volumetric flames are part of the enhanced look; Original PC keeps the game's sprites.
        self.enhanced_exhaust = style == VisualStyle::Enhanced;
        let old = self.appearance;
        if style == VisualStyle::Enhanced && self.renderer == super::RendererKind::Blackbox {
            self.wear(&super::look::standard());
            self.spark_style = SparkStyle::Enhanced;
            return self.select_levels(old.quality);
        }
        let old = old.lighting;
        self.appearance.lighting = RenderExperiments {
            original_world_materials: true,
            freeze_sun: old.freeze_sun,
            lighting_debug: old.lighting_debug,
            ..Default::default()
        };
        self.appearance.auto_exposure = false;
        self.appearance.optics = Default::default();
        self.appearance.treatment_strength = None;
        self.appearance.colour = Default::default();
        self.graphics_preset = GraphicsPreset::Custom;
        self.car_shading = CarShading::Glossy;
        self.ao_compare = false;
        self.ao_intensity = Percent(100);
        match style {
            VisualStyle::OriginalPc => {
                self.appearance.lighting.enhanced_sky = false;
                self.appearance.lighting.surface_variation = false;
                self.spark_style = SparkStyle::OriginalPc;
                self.car_shading = CarShading::Original;
                self.appearance.lighting.original_world_materials = true;
                self.appearance.lighting.sun_shadows = true;
                self.appearance.lighting.shadow_projection = Some(shadows::PROJECTION);
                self.visual_treatment = VisualTreatment::High;
                self.post_tonemap = PostTonemap::Off;
                self.post_aa = PostAa::Off;
                self.ao = AoQuality::Off;
            }
            VisualStyle::Enhanced => {
                self.appearance.lighting.enhanced_windows = true;
                self.spark_style = SparkStyle::Enhanced;
                self.appearance.lighting.world_skylight = true;
                self.appearance.lighting.enhanced_wet_surfaces = true;
                self.visual_treatment = VisualTreatment::Low;
                self.post_tonemap = PostTonemap::Aces;
                self.post_aa = PostAa::Smaa;
                self.ao = AoQuality::High;
                self.ao_method = super::AoMethod::XeGtao;
                self.ao_intensity = Percent(80);
                self.ao_depth_mips = true;
                self.road_reflections = super::RoadReflections::Blurred;
                self.appearance.lighting = RenderExperiments {
                    sun_shadows: true,
                    car_skylight: true,
                    clearcoat: true,
                    original_shadows: false,
                    sky_strength: 0.85,
                    ground_strength: 0.45,
                    shadow_filter: 1.0,
                    sun_angle: 0.55,
                    ..self.appearance.lighting
                };
            }
            VisualStyle::Custom => unreachable!(),
        }
        self.select_graphics_quality(self.appearance.quality);
    }
    pub fn select_graphics_quality(&mut self, quality: Quality) {
        if self.has_levels() {
            return self.select_levels(quality);
        }
        self.appearance.quality = quality;
        self.detail.world = match quality {
            Quality::Low => super::WorldDetail::Low,
            Quality::Balanced => super::WorldDetail::High,
            Quality::High | Quality::VeryHigh => super::WorldDetail::Maximum,
        };
        self.detail.car = match (quality, self.appearance.style) {
            (Quality::Low, _) => super::CarGeometry::Low,
            (Quality::High | Quality::VeryHigh, VisualStyle::Enhanced | VisualStyle::Custom) => {
                super::CarGeometry::Highest
            }
            _ => super::CarGeometry::High,
        };
        self.graphics_preset = GraphicsPreset::Custom;
        self.texture_filtering = super::TextureFiltering::Anisotropic16;
        let (size, range, reach, reflection, ao) = match quality {
            Quality::Low => (1024, 120.0, 0.25, ReflectionQuality::Low, AoQuality::Low),
            Quality::Balanced => (2048, 240.0, 0.5, ReflectionQuality::Medium, AoQuality::Medium),
            Quality::High | Quality::VeryHigh => (4096, 320.0, 0.8, ReflectionQuality::High, AoQuality::High),
        };
        self.reflections = reflection;
        self.select_reflection_budget(Some(quality));
        if self.ao != AoQuality::Off {
            self.ao = ao;
        }
        if self.renderer == super::RendererKind::Bevy {
            self.shadows = match quality {
                Quality::Low => ShadowQuality::Low,
                Quality::Balanced => ShadowQuality::Medium,
                Quality::High | Quality::VeryHigh => ShadowQuality::High,
            };
            return;
        }
        if self.ao != AoQuality::Off && matches!(quality, Quality::High | Quality::VeryHigh) {
            self.ao_method = super::AoMethod::XeGtao;
            self.ao_intensity = Percent(80);
            self.ao_depth_mips = true;
        }
        let light = &mut self.appearance.lighting;
        if light.shadow_projection.is_none() {
            self.road_reflection_resolution = match quality {
                Quality::Low => super::RoadReflectionResolution::Original,
                Quality::Balanced | Quality::High => super::RoadReflectionResolution::Double,
                Quality::VeryHigh => super::RoadReflectionResolution::Quadruple,
            };
        }
        light.shadow_resolution = size;
        light.shadow_distance = range;
        light.contact_length = reach;
        light.soft_shadows = quality != Quality::Low;
        light.contact_shadows = light.sun_shadows && light.shadow_projection.is_none() && quality != Quality::Low;
        light.near_shadow_focus = false;
        light.wide_shadow_detail = light.shadow_projection.is_none() && quality != Quality::Low;
        light.shadow_detail_resolution = match quality {
            Quality::Low => 1024,
            Quality::Balanced | Quality::High => 4096,
            Quality::VeryHigh => 8192,
        };
        light.far_shadows = false;
        light.dense_shadow_filter = matches!(quality, Quality::High | Quality::VeryHigh);
        self.shadows = match (light.sun_shadows, quality) {
            (false, _) => ShadowQuality::Off,
            (true, Quality::Low) => ShadowQuality::Low,
            (true, Quality::Balanced) => ShadowQuality::Medium,
            (true, Quality::High | Quality::VeryHigh) => ShadowQuality::High,
        };
    }
    /// Baseline metadata survives overrides, while the visible selection reads Custom.
    pub fn visual_style(&self) -> VisualStyle {
        let style = self.appearance.style;
        if style == VisualStyle::Custom {
            return style;
        }
        let mut expected = *self;
        expected.select_visual_style(style);
        // A profile that started with the first look has that one, untouched.
        let mut first = *self;
        first.wear(&super::look::first_standard());
        first.select_levels(self.appearance.quality);
        let is_first = style == VisualStyle::Enhanced && self.has_levels() && self.looks_like(&first);
        match is_first || self.looks_like(&expected) {
            true => style,
            false => VisualStyle::Custom,
        }
    }

    fn looks_like(&self, expected: &Settings) -> bool {
        let mut lighting = self.appearance.lighting;
        lighting.freeze_sun = expected.appearance.lighting.freeze_sun;
        lighting.lighting_debug = expected.appearance.lighting.lighting_debug;
        self.appearance.treatment_strength == expected.appearance.treatment_strength
            && self.appearance.auto_exposure == expected.appearance.auto_exposure
            && lighting == expected.appearance.lighting
            && self.car_shading == expected.car_shading
            && self.visual_treatment == expected.visual_treatment
            && self.post_tonemap == expected.post_tonemap
            && self.post_aa == expected.post_aa
            && self.reflections == expected.reflections
            && self.ao == expected.ao
            && self.ao_intensity == expected.ao_intensity
    }
    /// Fields owned by graphics profiles, deliberately excluding world and gameplay preferences.
    pub fn appearance_layer(&self) -> Partial {
        Partial {
            detail: Some(self.detail),
            appearance: Some(self.appearance),
            graphics_preset: Some(GraphicsPreset::Custom),
            car_shading: Some(self.car_shading),
            visual_treatment: Some(self.visual_treatment),
            post_tonemap: Some(self.post_tonemap),
            post_aa: Some(self.post_aa),
            reflections: Some(self.reflections),
            reflection_cube_size: Some(self.reflection_cube_size),
            reflection_distance: Some(self.reflection_extra.distance),
            reflection_lod: Some(self.reflection_extra.lod),
            reflection_content: Some(self.reflection_extra.content),
            texture_filtering: Some(self.texture_filtering),
            rain_droplet_scale: Some(self.rain_droplet_scale),
            road_reflections: Some(self.road_reflections),
            road_reflection_resolution: Some(self.road_reflection_resolution),
            shadows: Some(self.shadows),
            ao: Some(self.ao),
            ao_intensity: Some(self.ao_intensity),
            ao_compare: Some(self.ao_compare),
            ao_depth_mips: Some(self.ao_depth_mips),
            ao_method: Some(self.ao_method),
            spark_style: Some(self.spark_style),
            ..Default::default()
        }
    }

    /// Complete F8 snapshot, including renderer requests that are currently downgraded.
    /// Includes F8 video and traffic controls; renderer selection and audio remain outside the preset.
    pub fn graphics_layer(&self) -> Partial {
        Partial {
            backend: Some(self.backend),
            window_mode: Some(self.window_mode),
            monitor: Some(self.monitor),
            resolution: Some(self.resolution),
            reflex: Some(self.reflex),
            frame_generation: Some(self.frame_generation),
            vsync: Some(self.vsync),
            max_fps: Some(self.max_fps),
            show_metrics: Some(self.show_metrics),
            hd_content: self.hd_content.into(),
            custom_fonts: self.custom_fonts.into(),
            traffic_policy: Some(self.traffic_policy),
            pursuit_options: Some(self.pursuit_options),
            traffic: Some(self.traffic),
            cop_share: Some(self.cop_share),
            traffic_lights: Some(self.traffic_lights),
            turn_signals: Some(self.turn_signals),
            reflection_mirror_size: Some(self.reflection_mirror_size),
            reflection_pow2: Some(self.reflection_pow2),
            mirror_tint: Some(self.mirror_tint),
            reflection_lod: Some(self.reflection_extra.lod),
            reflection_content: Some(self.reflection_extra.content),
            vehicle_reflection_brightness: Some(self.reflection_extra.brightness),
            fe_shadows: self.fe_shadows.into(),
            motion_blur: Some(self.motion_blur),
            motion_blur_strength: Some(self.motion_blur_strength),
            modern_blur: Some(self.modern_blur),
            render_scale: Some(self.render_scale),
            upscaler: Some(self.upscaler),
            upscale_sharpness: Some(self.upscale_sharpness),
            upscale_quality: Some(self.upscale_quality),
            ray_tracing: Some(self.ray_tracing),
            tire_smoke: Some(self.tire_smoke),
            skid_marks: Some(self.skid_marks),
            smoke_quality: Some(self.smoke_quality),
            smoke_color_mode: Some(self.smoke_color_mode),
            smoke_color: Some(self.smoke_color),
            collision_sparks: Some(self.collision_sparks),
            speed_trails: Some(self.speed_trails),
            speed_trail_style: Some(self.speed_trail_style),
            exhaust_flames: Some(self.exhaust_flames),
            enhanced_exhaust: Some(self.enhanced_exhaust),
            enhanced_event_rings: Some(self.enhanced_event_rings),
            race_checkpoints: Some(self.race_checkpoints),
            gps_guidance: Some(self.gps_guidance),
            scene_depth_of_field: Some(self.scene_depth_of_field),
            enhanced_lamps: Some(self.enhanced_lamps),
            exhaust_style: Some(self.exhaust_style),
            enhanced_weather: Some(self.enhanced_weather),
            backfire_style: Some(self.backfire_style),
            spark_tuning: Some(self.spark_tuning),
            tail_trail_style: Some(self.tail_trail_style),
            ..self.appearance_layer()
        }
    }
}
