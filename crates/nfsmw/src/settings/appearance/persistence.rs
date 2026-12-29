//! Versioned stable lighting data. Runtime clock/debug state is never saved.
use super::*;
use blackbox_gfx::BounceLightMode;
use serde::{Deserialize, Serialize};

macro_rules! lighting {
    ($($field:ident : $kind:ty),* $(,)?) => {
        #[derive(Serialize, Deserialize)]
        #[serde(default)]
        struct Lighting {
            projected_shadows: bool,
            // Keep the original boolean readable by builds with only the Quality path.
            bounce_light: bool,
            bounce_light_performance: bool,
            // Older profiles have a single strength setting for both sets of lamps.
            #[serde(default)]
            local_traffic_headlight_strength: Option<f32>,
            $($field: $kind,)*
        }
        impl Default for Lighting { fn default() -> Self { Self::from(RenderExperiments { street_optics: true, vehicle_glare: true, road_drainage: true, ..Default::default() }) } }
        impl From<RenderExperiments> for Lighting {
            fn from(v: RenderExperiments) -> Self {
                Self {
                    projected_shadows: v.shadow_projection.is_some(),
                    bounce_light: v.bounce_light.enabled(),
                    bounce_light_performance: v.bounce_light == BounceLightMode::Performance,
                    local_traffic_headlight_strength: Some(v.local_traffic_headlight_strength),
                    $($field: v.$field,)*
                }
            }
        }
        impl From<Lighting> for RenderExperiments {
            fn from(v: Lighting) -> Self {
                Self {
                    shadow_projection: v.projected_shadows.then_some(super::shadows::PROJECTION),
                    bounce_light: match (v.bounce_light, v.bounce_light_performance) {
                        (false, _) => BounceLightMode::Off,
                        (true, false) => BounceLightMode::Quality,
                        (true, true) => BounceLightMode::Performance,
                    },
                    local_traffic_headlight_strength: v.local_traffic_headlight_strength.unwrap_or(v.local_headlight_strength),
                    $($field: v.$field,)*
                    ..Self::default()
                }.sanitized()
            }
        }
    }
}
lighting! {
    local_player_beam_reach: f32, local_player_beam_lift: f32,
    street_optics: bool, vehicle_glare: bool, road_drainage: bool,
    enhanced_windows: bool, per_car_environment: bool,
    moving_spill_shadows: bool, heli_searchlight: bool, heli_searchlight_strength: f32,
    enhanced_sky: bool, cloud_shadows: bool, sun_shafts: bool, sun_shaft_strength: f32,
    local_lamps: bool, local_street_lights: bool, local_headlights: bool, local_traffic_headlights: bool, local_traffic_limit: u32, experimental_night: bool, full_day_night: bool, auto_player_lights: bool, local_tail_lights: bool, local_emergency_lights: bool, local_emergency_strength: f32, night_sky_brightness: f32, local_light_distance: f32, local_light_strength: f32,
    local_headlight_strength: f32, local_street_strength: f32, local_street_range: f32, local_street_glow: f32, local_light_fog: f32, local_light_fog_distance: f32, local_light_fog_quality: u32, local_street_haze_count: u32, local_light_fog_count: u32, local_light_limit: u32, local_shadow_count: u32, local_shadow_resolution: u32, local_shadow_filter: f32, local_shadow_distance: f32, local_specular_strength: f32,
    enhanced_wet_surfaces: bool, puddle_coverage: f32, puddle_scale: f32, water_ripples: f32,
    wet_sheen: f32, wet_light_strength: f32,
    car_night_reflections: f32, car_light_strength: f32, car_rt_lamp_lighting: bool, car_lamp_size: f32,
    moonlight: f32, moon_cloud_block: f32,
    puddle_ripples: bool,
    road_reflection_range: f32, road_reflection_fade: f32,
    ray_texture_quality: u32,
    ray_soft_shadows: bool, ray_shadow_samples: u32, ray_shadow_resolution: u32, ray_shadow_temporal: bool, ray_shadow_filter: f32,
    ray_shadow_adaptive: bool,
    bounce_light_strength: f32, bounce_light_sun: f32, bounce_light_floor: f32,
    ray_shadow_atlas_budget: bool, ray_sun_shadows: bool, ray_shadow_range: f32, ray_shadow_length: f32, ray_shadow_bias: f32,
    ray_car_reflections: bool, ray_car_range: f32, ray_car_blend: f32,
    ray_road_reflections: bool, ray_road_blend: f32, ray_road_screen_reuse: f32,
    sky_wind_speed: f32, sky_sun_size: f32, sky_sun_brightness: f32, sky_brightness: f32, sky_sunset_warmth: f32,
    original_world_materials: bool, sun_shadows: bool, cascade_temporal: bool, far_shadows: bool, far_shadow_scale: f32, contact_shadows: bool, screen_space_shadows: bool, clearcoat: bool, paint_response: bool,
    local_reflection_correction: bool, weather_car_lighting: bool,
    car_skylight: bool, world_ambient: bool, world_ambient_share: f32, world_ambient_tint: f32,
    world_skylight: bool, world_skylight_strength: f32, texture_variation: bool,
    surface_variation: bool, surface_wear: f32, surface_decals: bool,
    parallax: bool, parallax_depth: f32, parallax_steps: u32, parallax_distance: f32,
    road_detail: bool, road_detail_strength: f32, road_detail_scale: f32, road_detail_distance: f32,
    road_paint: bool, road_paint_retroreflection: f32,
    road_variation: bool, road_variation_strength: f32, road_variation_scale: f32, road_variation_wheel_paths: bool,
    road_variation_paint: bool, road_variation_stains: bool, road_variation_leaves: bool, road_paint_markers: bool,
    world_specular: bool, world_specular_aa: bool, bent_normal_ao: bool,
    indirect_strength: f32, sky_strength: f32, ground_strength: f32, soft_shadows: bool, dense_shadow_filter: bool, near_shadow_focus: bool, original_shadows: bool,
    cached_shadows: bool, wide_shadow_detail: bool, shadow_detail_resolution: u32, cached_reflections: bool, screen_reflections: bool,
    sun_angle: f32, shadow_resolution: u32, shadow_distance: f32, shadow_caster_min_radius: f32, shadow_filter: f32, contact_length: f32,
}
#[cfg(test)]
#[test]
fn bounce_light_keeps_the_legacy_boolean_and_defaults_to_quality_when_enabled() {
    // The old reader accepts other fields and uses this boolean for its only bounce mode.
    #[derive(Deserialize)]
    struct LegacyLighting {
        bounce_light: bool,
        bounce_light_strength: f32,
    }
    let read = |text: &str| RenderExperiments::from(toml::from_str::<Lighting>(text).unwrap()).bounce_light;
    assert_eq!(read(""), BounceLightMode::Off);
    assert_eq!(read("bounce_light = false"), BounceLightMode::Off);
    assert_eq!(read("bounce_light = true"), BounceLightMode::Quality);
    assert_eq!(read("bounce_light = false\nbounce_light_performance = true"), BounceLightMode::Off);
    for mode in BounceLightMode::ALL {
        let options = RenderExperiments { bounce_light: mode, bounce_light_strength: 0.8, ..Default::default() };
        let text = toml::to_string(&Lighting::from(options)).unwrap();
        let old: LegacyLighting = toml::from_str(&text).unwrap();
        assert_eq!(old.bounce_light, mode.enabled());
        assert_eq!(old.bounce_light_strength, 0.8);
        assert_eq!(read(&text), mode);
    }
}

#[cfg(test)]
#[test]
fn legacy_light_strength_seeds_both_beams_once() {
    let saved: Lighting = toml::from_str("local_headlight_strength = 1.35").unwrap();
    let mut options = RenderExperiments::from(saved);
    assert_eq!(options.local_headlight_strength, 1.35);
    assert_eq!(options.local_traffic_headlight_strength, 1.35);
    options.local_headlight_strength = 0.4;
    let text = toml::to_string(&Lighting::from(options)).unwrap();
    let loaded = RenderExperiments::from(toml::from_str::<Lighting>(&text).unwrap());
    assert_eq!(loaded.local_headlight_strength, 0.4);
    assert_eq!(loaded.local_traffic_headlight_strength, 1.35);
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    display: super::display::DisplayTuning,
    version: u32,
    style: VisualStyle,
    quality: Quality,
    treatment_strength: Option<f32>,
    auto_exposure: bool,
    optics: Optics,
    vignette: f32,
    film: super::film::Film,
    colour: super::colour::Colour,
    dlss_model: DlssModel,
    ray_reconstruction: super::reconstruction::RayReconstruction,
    lighting: Lighting,
}
impl Default for Stored {
    fn default() -> Self {
        Self {
            display: Default::default(),
            version: 1,
            style: VisualStyle::Custom,
            quality: Quality::High,
            treatment_strength: None,
            auto_exposure: false,
            optics: Default::default(),
            vignette: 0.0,
            film: Default::default(),
            colour: Default::default(),
            dlss_model: DlssModel::Auto,
            ray_reconstruction: Default::default(),
            lighting: Default::default(),
        }
    }
}
pub(super) fn read(value: &toml::Value, origin: &str) -> Option<Appearance> {
    let stored: Stored = match value.clone().try_into() {
        Ok(v) => v,
        Err(error) => {
            log::warn!("{origin}: invalid appearance settings: {error}");
            return None;
        }
    };
    if stored.version != 1 {
        log::warn!("{origin}: unsupported appearance schema {}", stored.version);
        return None;
    }
    let mut lighting: RenderExperiments = stored.lighting.into();
    let missing = |key| value.get("lighting").and_then(|v| v.get(key)).is_none();
    if stored.style == VisualStyle::OriginalPc {
        lighting.enhanced_sky &= !missing("enhanced_sky");
        lighting.surface_variation &= !missing("surface_variation");
    }
    if stored.style == VisualStyle::Enhanced && missing("enhanced_windows") {
        lighting.enhanced_windows = true;
    }
    // Profiles from before the separate fog budget set it with the street haze count.
    if missing("local_light_fog_count") {
        lighting.local_light_fog_count = lighting.local_street_haze_count;
    }
    Some(Appearance {
        display: stored.display.sanitized(),
        style: stored.style,
        quality: stored.quality,
        treatment_strength: stored.treatment_strength.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0)),
        auto_exposure: stored.auto_exposure,
        optics: stored.optics,
        film: stored.film.sanitized(),
        colour: stored.colour.sanitized(),
        vignette: match stored.vignette.is_finite() {
            true => stored.vignette.clamp(0.0, 1.0),
            false => 0.0,
        },
        dlss_model: stored.dlss_model,
        ray_reconstruction: stored.ray_reconstruction,
        lighting: blackbox_gfx::RenderExperiments { original_world_materials: true, ..lighting },
    })
}
pub(super) fn value(value: Appearance) -> anyhow::Result<toml::Value> {
    Ok(toml::Value::try_from(Stored {
        display: value.display.sanitized(),
        version: 1,
        style: value.style,
        quality: value.quality,
        treatment_strength: value.treatment_strength.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0)),
        auto_exposure: value.auto_exposure,
        optics: value.optics,
        film: value.film.sanitized(),
        colour: value.colour.sanitized(),
        vignette: match value.vignette.is_finite() {
            true => value.vignette.clamp(0.0, 1.0),
            false => 0.0,
        },
        dlss_model: value.dlss_model,
        ray_reconstruction: value.ray_reconstruction,
        lighting: value.lighting.sanitized().into(),
    })?)
}

pub(super) fn merge(existing: Option<&toml::Value>, update: toml::Value) -> anyhow::Result<toml::Value> {
    if let Some(version) = existing.and_then(|v| v.get("version")) {
        anyhow::ensure!(
            version.as_integer() == Some(1),
            "appearance has an unsupported schema; refusing to overwrite it"
        );
    }
    fn combine(old: Option<&toml::Value>, update: toml::Value) -> toml::Value {
        let toml::Value::Table(update) = update else { return update };
        let mut table = old.and_then(toml::Value::as_table).cloned().unwrap_or_default();
        for (key, value) in update {
            let value = combine(table.get(&key), value);
            table.insert(key, value);
        }
        toml::Value::Table(table)
    }
    let clear_strength = update.get("treatment_strength").is_none();
    let mut merged = combine(existing, update);
    if clear_strength && let Some(table) = merged.as_table_mut() {
        table.remove("treatment_strength");
    }
    Ok(merged)
}
