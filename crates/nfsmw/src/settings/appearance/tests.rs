use super::*;

#[test]
fn world_highlights_and_bent_normals_save_independently_and_respect_style() {
    let mut settings = settings();
    settings.select_visual_style(VisualStyle::Enhanced);
    settings.ao_method = super::super::AoMethod::XeGtao;
    settings.appearance.lighting.world_specular = true;
    settings.appearance.lighting.bent_normal_ao = true;
    let stored = settings.appearance.value().unwrap();
    settings.appearance = Appearance::read(&stored, "world shading round-trip").unwrap();
    assert!(settings.appearance.lighting.world_specular);
    assert!(!settings.appearance.lighting.world_specular_aa);
    assert!(settings.graphics().ao.directional());
    settings.ao_method = super::super::AoMethod::Ssao;
    assert!(!settings.graphics().ao.directional());
    settings.select_visual_style(VisualStyle::OriginalPc);
    assert!(!settings.appearance.lighting.world_specular);
    assert!(!settings.graphics().ao.bent_normals);
    let old = Appearance::read(&toml::from_str("version=1").unwrap(), "older profile").unwrap();
    assert!(!old.lighting.world_specular && !old.lighting.world_specular_aa && !old.lighting.bent_normal_ao);
}

#[test]
fn world_skylight_is_an_enhanced_style_choice_with_persistent_calibration() {
    let mut settings = Settings::from(crate::settings::Partial::default());
    settings.select_visual_style(VisualStyle::Enhanced);
    assert!(settings.appearance.lighting.world_skylight);
    settings.appearance.lighting.world_skylight_strength = 0.42;
    let stored = settings.appearance.value().unwrap();
    assert_eq!(Appearance::read(&stored, "world ambient round-trip").unwrap(), settings.appearance);
    settings.select_visual_style(VisualStyle::OriginalPc);
    assert!(!settings.appearance.lighting.world_skylight);
    let old = Appearance::read(&toml::from_str("version=1").unwrap(), "older profile").unwrap();
    assert!(!old.lighting.world_skylight);
    let sanitized =
        blackbox_gfx::RenderExperiments { world_skylight_strength: f32::NAN, ..Default::default() }.sanitized();
    assert_eq!(sanitized.world_skylight_strength, 0.65);
}
fn settings() -> Settings {
    Settings::from(Partial::default())
}

#[test]
fn sky_tuning_round_trips_and_sanitizes_without_requiring_new_keys_in_old_profiles() {
    let mut value = Appearance::read(&toml::from_str("version=1").unwrap(), "old").unwrap();
    assert_eq!(value.lighting.sky_sun_size, 2.0);
    value.lighting.sky_wind_speed = 12.0;
    value.lighting.sky_sun_size = 2.0;
    value.lighting.sky_sun_brightness = 0.5;
    value.lighting.sky_brightness = 1.25;
    value.lighting.sky_sunset_warmth = 1.5;
    assert_eq!(Appearance::read(&value.value().unwrap(), "round-trip").unwrap(), value);
    value.lighting.sky_wind_speed = f32::NAN;
    value.lighting.sky_sun_size = f32::INFINITY;
    value.lighting.sky_sun_brightness = -1.0;
    value.lighting.sky_brightness = 99.0;
    value.lighting.sky_sunset_warmth = -1.0;
    let actual = Appearance::read(&value.value().unwrap(), "bounded").unwrap().lighting;
    assert_eq!(
        (
            actual.sky_wind_speed,
            actual.sky_sun_size,
            actual.sky_sun_brightness,
            actual.sky_brightness,
            actual.sky_sunset_warmth
        ),
        (2.0, 2.0, 0.0, 2.0, 0.0)
    );
}

#[test]
fn older_original_profiles_keep_the_authored_sky_and_explicit_overrides_survive() {
    let mut s = settings();
    s.select_visual_style(VisualStyle::OriginalPc);
    let mut value = s.appearance.value().unwrap();
    value.get_mut("lighting").unwrap().as_table_mut().unwrap().remove("enhanced_sky");
    assert!(!Appearance::read(&value, "test").unwrap().lighting.enhanced_sky);
    value
        .get_mut("lighting")
        .unwrap()
        .as_table_mut()
        .unwrap()
        .insert("enhanced_sky".into(), toml::Value::Boolean(true));
    assert!(Appearance::read(&value, "test").unwrap().lighting.enhanced_sky);
    value["style"] = toml::Value::String("custom".into());
    value.get_mut("lighting").unwrap().as_table_mut().unwrap().remove("enhanced_sky");
    assert!(Appearance::read(&value, "test").unwrap().lighting.enhanced_sky);
}
#[test]
fn quality_changes_cost_without_changing_the_selected_art_or_gameplay() {
    for style in [VisualStyle::OriginalPc, VisualStyle::Enhanced] {
        let mut s = settings();
        s.select_visual_style(style);
        let art = (s.post_aa, s.appearance.optics, s.post_tonemap, s.visual_treatment);
        let gameplay = (s.camera_mode, s.game_speed, s.always_rain, s.rain_amount, s.master_volume, s.max_fps);
        for quality in Quality::ALL {
            s.select_graphics_quality(quality);
            assert_eq!((s.post_aa, s.appearance.optics, s.post_tonemap, s.visual_treatment), art);
            assert_eq!(
                (s.camera_mode, s.game_speed, s.always_rain, s.rain_amount, s.master_volume, s.max_fps),
                gameplay
            );
            assert_eq!(s.visual_style(), style);
        }
    }
}
#[test]
fn original_target_disables_enhancements_but_is_not_claimed_complete() {
    let mut s = settings();
    s.select_visual_style(VisualStyle::Enhanced);
    assert!(s.appearance.lighting.enhanced_sky);
    assert!(s.appearance.lighting.sun_shadows && s.appearance.lighting.clearcoat);
    s.select_visual_style(VisualStyle::OriginalPc);
    assert!(!s.appearance.lighting.enhanced_sky);
    assert!(
        s.appearance.lighting.sun_shadows
            && s.appearance.lighting.shadow_projection.is_some()
            && !s.appearance.lighting.contact_shadows
            && !s.appearance.lighting.clearcoat
    );
    assert!(s.appearance.lighting.original_shadows);
    assert_eq!(s.ao, AoQuality::Off);
    assert_eq!(s.post_tonemap, PostTonemap::Off);
    assert_eq!(s.visual_treatment, VisualTreatment::High);
    assert!(VisualStyle::OriginalPc.label().contains("incomplete"));
    assert!(registry::FEATURES.iter().any(|f| f.name == "World materials" && f.coverage == "Partial"));
}
#[test]
fn custom_overrides_survive_a_round_trip_and_quality_selection() {
    let mut s = settings();
    s.select_visual_style(VisualStyle::Enhanced);
    s.post_aa = PostAa::Smaa;
    s.appearance.lighting.sky_strength = 0.41;
    s.appearance.lighting.indirect_strength = 1.3;
    s.appearance.lighting.cached_reflections = true;
    s.appearance.lighting.cached_shadows = true;
    s.appearance.lighting.screen_reflections = true;
    s.appearance.lighting.paint_response = false;
    s.appearance.lighting.local_reflection_correction = false;
    s.appearance.lighting.weather_car_lighting = false;
    s.appearance.treatment_strength = Some(0.73);
    s.appearance.auto_exposure = true;
    s.appearance.vignette = 0.42;
    s.appearance.dlss_model = DlssModel::K;
    s.appearance.lighting.freeze_sun = true;
    s.appearance.lighting.lighting_debug = blackbox_gfx::LightingDebug::Cascades;
    assert_eq!(s.visual_style(), VisualStyle::Custom);
    let text = super::super::write::merge(
        "game_dir='keep-me'
[unrelated]
value=7
",
        &s.appearance_layer(),
    )
    .unwrap();
    assert!(text.contains("keep-me"));
    assert!(text.contains("value = 7"));
    assert!(!text.contains("freeze_sun"));
    assert!(!text.contains("lighting_debug"));
    let mut loaded = Settings::from(super::super::file::parse(&text, "test"));
    assert_eq!(loaded.post_aa, PostAa::Smaa);
    assert_eq!(loaded.appearance.treatment_strength, Some(0.73));
    assert!(loaded.graphics().post.auto_exposure.is_some());
    assert_eq!(loaded.appearance.vignette, 0.42);
    assert_eq!(loaded.appearance.dlss_model, DlssModel::K);
    assert_eq!(loaded.graphics().dlss_model, 11);
    assert_eq!(loaded.graphics().post.vignette, 0.42);
    assert_eq!(loaded.appearance.lighting.sky_strength, 0.41);
    assert_eq!(loaded.appearance.lighting.indirect_strength, 1.3);
    assert!(loaded.appearance.lighting.cached_reflections && loaded.appearance.lighting.screen_reflections);
    assert!(!loaded.appearance.lighting.freeze_sun);
    assert!(loaded.appearance.lighting.cached_shadows);
    assert!(!loaded.appearance.lighting.local_reflection_correction);
    assert!(!loaded.appearance.lighting.weather_car_lighting);
    loaded.select_graphics_quality(Quality::Balanced);
    assert_eq!(loaded.post_aa, PostAa::Smaa);
    assert_eq!(loaded.appearance.lighting.sky_strength, 0.41);
    assert_eq!(loaded.appearance.lighting.indirect_strength, 1.3);
    assert!(loaded.appearance.lighting.cached_reflections && loaded.appearance.lighting.screen_reflections);
    assert_eq!(loaded.appearance.treatment_strength, Some(0.73));
    assert!((loaded.graphics().post.colour_treatment - 0.73).abs() < 1e-6);
}

#[test]
fn dlss_model_auto_migrates_the_previous_current_name() {
    let old: toml::Value = toml::from_str("version = 1\ndlss_model = 'current'\n").unwrap();
    let settings = Appearance::read(&old, "test").unwrap();
    assert_eq!(settings.dlss_model, DlssModel::Auto);
    assert_eq!(settings.value().unwrap()["dlss_model"].as_str(), Some("auto"));
    assert_eq!(Appearance::default().dlss_model.sdk_value(), 0);
}
#[test]
fn legacy_preferences_load_without_auto_applying_a_style() {
    let text = "post_aa='smaa'
visual_treatment='off'
post_tonemap='off'
reflections='low'
";
    let s = Settings::from(super::super::file::parse(text, "legacy"));
    assert_eq!(s.visual_style(), VisualStyle::Custom);
    assert_eq!(s.post_aa, PostAa::Smaa);
    assert_eq!(s.post_tonemap, PostTonemap::Off);
    assert_eq!(s.reflections, ReflectionQuality::Low);
    assert_eq!(s.appearance.lighting, Appearance::default().lighting);
}
#[test]
fn invalid_and_future_profiles_do_not_destroy_legacy_settings() {
    for block in [
        "version=99
style='enhanced'",
        "version=1
style='bad'",
        "version=1
[appearance.lighting]
shadow_distance='bad'",
    ] {
        let text = format!(
            "post_aa='smaa'
[appearance]
{block}
"
        );
        let layer = super::super::file::parse(&text, "test");
        assert!(layer.appearance.is_none());
        assert_eq!(Settings::from(layer).post_aa, PostAa::Smaa);
    }
    let s = settings();
    assert!(
        super::super::write::merge(
            "[appearance]
version=99
",
            &s.appearance_layer()
        )
        .is_err()
    );
    let text = super::super::write::merge(
        "[appearance]
version=1
future='keep'
[appearance.lighting]
future_light=9
",
        &s.appearance_layer(),
    )
    .unwrap();
    assert!(text.contains("future = "));
    assert!(text.contains("future_light = 9"));
}

#[test]
fn save_payload_keeps_gameplay_values_at_root_when_profile_tables_are_present() {
    let mut s = settings();
    s.select_visual_style(VisualStyle::Enhanced);
    s.game_speed = 1.5;
    s.animation_speed = 0.75;
    s.always_rain = true;
    s.rain_amount = Percent(37);
    s.rain_droplet_scale = 0.7;
    let payload = crate::saves::settings_payload(&s).unwrap();
    let restored = crate::saves::settings_from_payload(&payload).unwrap();
    assert_eq!(restored.appearance, s.appearance);
    assert_eq!(restored.game_speed, s.game_speed);
    assert_eq!(restored.animation_speed, s.animation_speed);
    assert_eq!(restored.always_rain, s.always_rain);
    assert_eq!(restored.rain_amount, s.rain_amount);
    assert_eq!(restored.rain_droplet_scale, s.rain_droplet_scale);
}

#[test]
fn saving_a_baseline_removes_the_previous_treatment_override() {
    let mut s = settings();
    s.select_visual_style(VisualStyle::Enhanced);
    s.appearance.treatment_strength = Some(0.73);
    let custom = super::super::write::merge("", &s.appearance_layer()).unwrap();
    assert!(custom.contains("treatment_strength"));
    s.select_visual_style(VisualStyle::OriginalPc);
    let reset = super::super::write::merge(&custom, &s.appearance_layer()).unwrap();
    assert!(!reset.contains("treatment_strength"));
    let loaded = Settings::from(super::super::file::parse(&reset, "test"));
    assert_eq!(loaded.appearance.treatment_strength, None);
    assert_eq!(loaded.visual_style(), VisualStyle::OriginalPc);
}

#[test]
fn original_material_selection_persists_and_quality_never_changes_it() {
    let mut s = settings();
    s.select_visual_style(VisualStyle::OriginalPc);
    assert!(s.appearance.lighting.original_world_materials);
    assert_eq!(s.car_shading, CarShading::Original);
    for quality in Quality::ALL {
        s.select_graphics_quality(quality);
        assert!(s.appearance.lighting.original_world_materials);
    }
    let text = super::super::write::merge("", &s.appearance_layer()).unwrap();
    let restored = Settings::from(super::super::file::parse(&text, "test"));
    assert!(restored.appearance.lighting.original_world_materials);
    assert_eq!(restored.appearance.lighting.shadow_projection, Some(super::shadows::PROJECTION));
    s.select_visual_style(VisualStyle::Enhanced);
    assert!(s.appearance.lighting.original_world_materials);
    assert_eq!(s.appearance.lighting.shadow_projection, None);
    assert!(s.appearance.lighting.contact_shadows);
}

#[test]
fn old_material_profiles_migrate_without_losing_other_tuning() {
    let text = "post_aa='smaa'\n[appearance]\nversion=1\nstyle='custom'\n[appearance.lighting]\noriginal_world_materials=false\nshadow_distance=237.0\ncontact_length=0.42\n";
    let s = Settings::from(super::super::file::parse(text, "old profile"));
    assert!(s.appearance.lighting.original_world_materials);
    assert_eq!(s.appearance.lighting.shadow_distance, 237.0);
    assert_eq!(s.appearance.lighting.contact_length, 0.42);
    assert_eq!(s.post_aa, PostAa::Smaa);
}

#[test]
fn enhanced_quality_ranges_persist_without_enabling_cached_updates() {
    use blackbox_gfx::reflection::distance::ReflectionDistance;
    let mut s = settings();
    s.select_visual_style(VisualStyle::Enhanced);
    s.appearance.lighting.cached_reflections = false;
    use ReflectionDistance::{Meters, Unlimited};
    for (quality, distance) in Quality::ALL.into_iter().zip([Meters(100), Meters(300), Meters(500), Unlimited]) {
        s.select_graphics_quality(quality);
        assert_eq!(s.reflection_extra.distance, distance);
        assert!(!s.appearance.lighting.cached_reflections);
        assert_eq!(
            s.reflection_cube_size,
            crate::settings::ReflectionSize::Fixed(match quality {
                Quality::Low => 256,
                Quality::VeryHigh => 1024,
                _ => 512,
            })
        );
        let text = super::super::write::merge("", &s.appearance_layer()).unwrap();
        let loaded = Settings::from(super::super::file::parse(&text, "test"));
        assert_eq!(loaded.reflection_extra.distance, s.reflection_extra.distance);
    }
    s.reflection_extra.distance = ReflectionDistance::Unlimited;
    let text = super::super::write::merge("", &s.appearance_layer()).unwrap();
    let loaded = Settings::from(super::super::file::parse(&text, "test"));
    assert_eq!(loaded.reflection_extra.distance, ReflectionDistance::Unlimited);
}

#[test]
fn quality_preserves_capture_range_for_other_materials_and_renderers() {
    use blackbox_gfx::reflection::distance::ReflectionDistance;
    for shading in [CarShading::Original, CarShading::OriginalUnshadowed, CarShading::Simple] {
        let mut s = settings();
        s.car_shading = shading;
        s.reflection_extra.distance = ReflectionDistance::Meters(777);
        for quality in Quality::ALL {
            s.select_graphics_quality(quality);
            assert_eq!(s.reflection_extra.distance, ReflectionDistance::Meters(777));
        }
    }
    let mut s = settings();
    s.renderer = super::super::RendererKind::Bevy;
    s.car_shading = CarShading::Glossy;
    s.reflection_extra.distance = ReflectionDistance::Unlimited;
    for quality in Quality::ALL {
        s.select_graphics_quality(quality);
        assert_eq!(s.reflection_extra.distance, ReflectionDistance::Unlimited);
    }
}

#[path = "budget_tests.rs"]
mod budget_tests;

#[test]
fn enhanced_water_tuning_round_trips_and_original_style_stays_unchanged() {
    let mut s = settings();
    s.select_visual_style(VisualStyle::Enhanced);
    assert!(s.appearance.lighting.enhanced_wet_surfaces);
    s.appearance.lighting.puddle_coverage = 0.4;
    s.appearance.lighting.puddle_scale = 13.0;
    s.appearance.lighting.water_ripples = 1.2;
    s.appearance.lighting.road_reflection_range = 500.0;
    s.appearance.lighting.road_reflection_fade = 0.8;
    s.appearance.lighting.ray_road_reflections = false;
    s.appearance.lighting.ray_car_reflections = true;
    s.appearance.lighting.ray_texture_quality = 3;
    s.appearance.lighting.local_lamps = true;
    s.appearance.lighting.local_street_lights = true;
    s.appearance.lighting.local_headlights = true;
    s.appearance.lighting.local_traffic_headlights = true;
    s.appearance.lighting.local_traffic_limit = 6;
    s.appearance.lighting.night_sky_brightness = 0.12;
    s.appearance.lighting.experimental_night = true;
    s.appearance.lighting.full_day_night = true;
    s.appearance.lighting.auto_player_lights = false;
    s.appearance.lighting.local_tail_lights = false;
    s.appearance.lighting.local_emergency_lights = true;
    s.appearance.lighting.local_emergency_strength = 2.5;
    s.appearance.lighting.local_light_distance = 550.0;
    s.appearance.lighting.local_light_strength = 0.8;
    s.appearance.lighting.local_street_strength = 2.4;
    s.appearance.lighting.local_street_range = 100.0;
    s.appearance.lighting.local_street_glow = 1.7;
    s.appearance.lighting.local_light_fog = 3.5;
    s.appearance.lighting.local_light_fog_distance = 450.0;
    s.appearance.lighting.local_light_fog_quality = 3;
    s.appearance.lighting.local_street_haze_count = 64;
    s.appearance.lighting.local_light_fog_count = 24;
    s.appearance.lighting.local_headlight_strength = 0.6;
    s.appearance.lighting.local_traffic_headlight_strength = 1.8;
    s.appearance.lighting.local_player_beam_reach = 1.25;
    s.appearance.lighting.local_player_beam_lift = -0.5;
    s.appearance.lighting.local_light_limit = 32;
    s.appearance.lighting.local_shadow_count = 16;
    s.appearance.lighting.local_shadow_resolution = 2048;
    s.appearance.lighting.local_shadow_filter = 2.0;
    s.appearance.lighting.local_shadow_distance = 100.0;
    s.appearance.lighting.local_specular_strength = 0.3;
    s.appearance.lighting.ray_sun_shadows = true;
    s.appearance.lighting.ray_soft_shadows = true;
    s.appearance.lighting.ray_shadow_temporal = true;
    s.appearance.lighting.ray_shadow_adaptive = false;
    s.appearance.lighting.bounce_light = true;
    s.appearance.lighting.bounce_light_strength = 0.5;
    s.appearance.lighting.bounce_light_sun = 1.5;
    s.appearance.lighting.bounce_light_floor = 0.2;
    s.appearance.lighting.diffuse_bounces = 3;
    s.appearance.lighting.diffuse_paths = 8;
    s.appearance.lighting.diffuse_artistic = true;
    s.appearance.lighting.diffuse_cache = false;
    s.appearance.lighting.ray_shadow_samples = 16;
    s.appearance.lighting.ray_shadow_resolution = 100;
    s.appearance.lighting.cascade_temporal = true;
    s.appearance.lighting.far_shadow_scale = 2.5;
    s.appearance.lighting.ray_shadow_filter = 1.0;
    s.appearance.lighting.ray_shadow_range = 120.0;
    s.appearance.lighting.ray_shadow_length = 450.0;
    s.appearance.lighting.ray_shadow_bias = 0.012;
    s.appearance.lighting.ray_car_range = 160.0;
    s.appearance.lighting.ray_car_blend = 0.75;
    s.appearance.lighting.ray_road_blend = 0.6;
    s.appearance.lighting.ray_road_screen_reuse = 0.7;
    let stored = s.appearance.value().unwrap();
    assert_eq!(Appearance::read(&stored, "water round-trip").unwrap(), s.appearance);
    s.appearance.lighting.ray_shadow_samples = 2;
    let stored = s.appearance.value().unwrap();
    assert_eq!(Appearance::read(&stored, "two-ray round-trip").unwrap().lighting.ray_shadow_samples, 2);
    assert_eq!(
        Appearance::read(&toml::from_str("version=1").unwrap(), "older profile").unwrap().lighting.local_street_glow,
        1.0
    );
    assert_eq!(
        Appearance::read(&toml::from_str("version=1").unwrap(), "older profile").unwrap().lighting.local_light_fog,
        0.5
    );
    assert_eq!(
        Appearance::read(&toml::from_str("version=1").unwrap(), "older profile")
            .unwrap()
            .lighting
            .local_light_fog_distance,
        200.0
    );
    assert_eq!(
        Appearance::read(&toml::from_str("version=1").unwrap(), "older profile")
            .unwrap()
            .lighting
            .local_light_fog_quality,
        2
    );
    let older = |text: &str| Appearance::read(&toml::from_str(text).unwrap(), "older profile").unwrap().lighting;
    assert_eq!(older("version=1").local_light_fog_count, 8, "the default fog budget is unchanged");
    assert_eq!(
        older("version=1\n[lighting]\nlocal_street_haze_count=48").local_light_fog_count,
        48,
        "a profile from before the separate budget keeps its fog light count"
    );
    assert_eq!(
        older("version=1\n[lighting]\nlocal_street_haze_count=48\nlocal_light_fog_count=4").local_light_fog_count,
        4
    );
    s.select_visual_style(VisualStyle::OriginalPc);
    assert!(!s.appearance.lighting.enhanced_wet_surfaces);
    assert!(
        !Appearance::read(&toml::from_str("version=1").unwrap(), "older profile")
            .unwrap()
            .lighting
            .enhanced_wet_surfaces
    );
}

#[test]
fn road_surface_options_round_trip_and_stay_off_in_old_profiles() {
    let mut settings = settings();
    settings.select_visual_style(VisualStyle::Enhanced);
    assert!(settings.appearance.lighting.road_detail && settings.appearance.lighting.road_paint);
    settings.appearance.lighting.road_detail = true;
    settings.appearance.lighting.road_detail_scale = 2.0;
    settings.appearance.lighting.road_paint = true;
    settings.appearance.lighting.road_paint_retroreflection = 1.5;
    settings.appearance.lighting.road_variation = true;
    let stored = settings.appearance.value().unwrap();
    let read = Appearance::read(&stored, "road surface round-trip").unwrap().lighting;
    assert!(read.road_detail && read.road_paint && read.road_variation);
    assert_eq!((read.road_detail_scale, read.road_paint_retroreflection), (2.0, 1.5));
    let old = Appearance::read(&toml::from_str("version=1").unwrap(), "before the road options").unwrap().lighting;
    assert!(!old.road_detail && !old.road_paint && !old.road_variation);
}
