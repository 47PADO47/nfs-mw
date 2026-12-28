//! Writing settings to the per-user config file.
//!
//! Keep unknown settings in the shared file. TOML serialization discards comments and formatting.
use std::path::Path;

use super::{custom_fonts, fe_shadows, hd_content, partial::Partial};
use anyhow::{Context, Result};
use toml::{Table, Value};

/// The text of the file after `changes` are applied to the table in `existing` (empty text is an empty file).
/// A file that is not valid TOML is an error: it is better left alone than overwritten.
pub fn merge(existing: &str, changes: &Partial) -> Result<String> {
    let mut table: Table = existing.parse().context("the config file is not valid TOML")?;
    table.remove("traffic_avoidance");
    super::old_bloom::upgrade(&mut table);
    super::audio_output::write(&mut table, changes.audio_output)?;
    super::navigation::write(&mut table, changes)?;
    let traffic = changes.traffic_policy.map(|v| v.merge(table.get("traffic_tuning"))).transpose()?;
    let pursuit = changes.pursuit_options.map(|v| v.merge(table.get("pursuit_options"))).transpose()?;
    let moments = changes.game_moments.map(|v| v.merge(table.get("game_moments"))).transpose()?;
    let player = changes.player_rows.map(|v| v.merge(table.get("player_options"))).transpose()?;
    let detail = changes.detail.map(|v| v.merge(table.get("detail"))).transpose()?;
    let appearance = changes.appearance.map(|v| v.merge(table.get("appearance"))).transpose()?;
    if let Some(style) = changes.exhaust_style {
        style.write(&mut table)?;
    }
    if let Some(weather) = changes.enhanced_weather {
        weather.write(&mut table)?;
    }
    let mut put = |key: &str, value: Value| {
        table.insert(key.to_owned(), value);
    };
    if let Some(blur) = changes.modern_blur {
        put(super::modern_blur::TABLE, Value::try_from(blur)?);
    }
    if let Some(style) = changes.spark_tuning {
        put("spark_tuning", style.to_value()?);
    }
    if let Some(style) = changes.tail_trail_style {
        style.validate()?;
        put("tail_trail_style", Value::try_from(style)?);
    }
    if let Some(style) = changes.backfire_style {
        style.validate()?;
        put("backfire_style", Value::try_from(style)?);
    }
    if let Some(v) = traffic {
        put("traffic_tuning", v);
    }
    if let Some(v) = pursuit {
        put("pursuit_options", v);
    }
    moments.into_iter().for_each(|v| put("game_moments", v));
    player.into_iter().for_each(|v| put("player_options", v));
    if let Some(v) = detail {
        put("detail", v);
    }
    if let Some(v) = appearance {
        put("appearance", v);
    }
    if let Some(v) = changes.deadzone_mode {
        put("deadzone_mode", Value::String(v.to_string()));
    }
    if let Some(v) = changes.steering_deadzone {
        put("steering_deadzone", Value::Integer(i64::from(v.percent())));
    }
    if let Some(v) = changes.camera_deadzone {
        put("camera_deadzone", Value::Integer(i64::from(v.percent())));
    }
    if let Some(v) = changes.trigger_deadzone {
        put("trigger_deadzone", Value::Integer(i64::from(v.percent())));
    }
    if let Some(v) = changes.steering_sensitivity {
        put("steering_sensitivity", Value::Integer(i64::from(v.percent())));
    }
    if let Some(v) = changes.camera_sensitivity {
        put("camera_sensitivity", Value::Integer(i64::from(v.percent())));
    }
    if let Some(v) = changes.mouse_sensitivity {
        put("mouse_sensitivity", Value::Integer(i64::from(v.percent())));
    }
    if let Some(v) = changes.invert_camera_y {
        put("invert_camera_y", Value::Boolean(v));
    }
    if let Some(v) = changes.backend {
        put("backend", Value::String(v.to_string()));
    }
    if let Some(v) = changes.renderer {
        put("renderer", Value::String(v.to_string()));
    }
    if let Some(v) = changes.reflex {
        put("reflex", Value::String(v.to_string()));
    }
    if let Some(v) = changes.frame_generation {
        put("frame_generation", Value::String(v.to_string()));
    }
    if let Some(v) = changes.vsync {
        put("vsync", Value::Boolean(v));
    }
    if let Some(v) = changes.max_fps {
        put("max_fps", Value::String(v.to_string()));
    }
    if let Some(v) = changes.frame_latency {
        put("frame_latency", Value::Integer(i64::from(v)));
    }
    if let Some(v) = changes.present_mode {
        put("present_mode", Value::String(v.to_string()));
    }
    if let Some(v) = changes.show_metrics {
        put("show_metrics", Value::String(v.to_string()));
    }
    if let Some(v) = changes.window_mode {
        put("window_mode", Value::String(v.to_string()));
    }
    if let Some(v) = changes.monitor {
        put("monitor", Value::String(v.to_string()));
    }
    if let Some(v) = changes.resolution {
        put("resolution", Value::String(v.to_string()));
    }
    if let Some(v) = changes.show_readout {
        put("show_readout", Value::String(v.to_string()));
    }
    if let Some(v) = changes.master_volume {
        put("master_volume", Value::Integer(i64::from(v.0)));
    }
    super::music_volume::write(changes, &mut put);
    if let Some(v) = changes.sfx_volume {
        put("sfx_volume", Value::Integer(i64::from(v.0)));
    }
    if let Some(v) = changes.engine_volume {
        put("engine_volume", Value::Integer(i64::from(v.0)));
    }
    if let Some(v) = changes.speech_volume {
        put("speech_volume", Value::Integer(i64::from(v.0)));
    }
    if let Some(v) = changes.hud {
        put("hud", Value::Boolean(v));
    }
    if let Some(v) = changes.tire_smoke {
        put("tire_smoke", Value::Boolean(v));
    }
    changes.radio.into_iter().for_each(|v| put("radio", Value::Boolean(v)));
    changes.interactive_music.into_iter().for_each(|v| put("interactive_music", Value::Boolean(v)));
    changes.movie_surround.into_iter().for_each(|v| put("movie_surround", Value::Boolean(v)));
    if let Some(v) = changes.traffic {
        put("traffic", Value::Integer(i64::from(v)));
    }
    if let Some(v) = changes.cop_share {
        put("cop_share", Value::Integer(i64::from(v.0)));
    }
    if let Some(v) = changes.traffic_lights {
        put("traffic_lights", Value::Boolean(v));
    }
    if let Some(v) = changes.cop_health_bars {
        put("cop_health_bars", Value::Boolean(v));
    }
    if let Some(v) = changes.skid_marks {
        put("skid_marks", Value::Boolean(v));
    }
    if let Some(v) = changes.collision_sparks {
        put("collision_sparks", Value::Boolean(v));
    }
    if let Some(v) = changes.spark_style {
        put("spark_style", Value::String(v.to_string()));
    }
    if let Some(v) = changes.speed_trails {
        put("speed_trails", Value::Boolean(v));
    }
    if let Some(v) = changes.speed_trail_style {
        put("speed_trail_style", Value::String(v.to_string()));
    }
    changes.enhanced_lamps.into_iter().for_each(|v| put("enhanced_lamps", Value::Boolean(v)));
    changes.enhanced_exhaust.into_iter().for_each(|v| put("enhanced_exhaust", Value::Boolean(v)));
    changes.enhanced_event_rings.into_iter().for_each(|v| put("enhanced_event_rings", Value::Boolean(v)));
    changes.scene_depth_of_field.into_iter().for_each(|v| put("scene_depth_of_field", Value::Boolean(v)));
    changes.exhaust_flames.into_iter().for_each(|v| put("exhaust_flames", Value::Boolean(v)));
    changes.turn_signals.into_iter().for_each(|v| put("turn_signals", Value::Boolean(v)));
    changes.boot_to_menu.into_iter().for_each(|v| put("boot_to_menu", Value::Boolean(v)));
    changes.ug2_bonus.into_iter().for_each(|v| put("ug2_bonus", Value::Boolean(v)));
    changes.rider_gear.into_iter().for_each(|v| put("rider_gear", Value::Boolean(v)));
    changes.air_control.into_iter().for_each(|v| put("air_control", Value::Boolean(v)));
    if let Some(v) = changes.rear_view_mirror {
        put("rear_view_mirror", Value::Boolean(v));
    }
    if let Some(v) = changes.discord {
        put("discord", Value::Boolean(v));
    }
    if let Some(v) = changes.discord_time_played {
        put("discord_time_played", Value::Boolean(v));
    }
    if let Some(v) = changes.discord_join {
        put("discord_join", Value::Boolean(v));
    }
    if let Some(v) = changes.graphics_preset {
        put("graphics_preset", Value::String(v.to_string()));
    }
    if let Some(v) = changes.car_shading {
        put("car_shading", Value::String(v.to_string()));
    }
    if let Some(v) = changes.smoke_quality {
        put("smoke_quality", Value::String(v.to_string()));
    }
    if let Some(v) = changes.smoke_color_mode {
        put("smoke_color_mode", Value::String(v.to_string()));
    }
    if let Some(v) = changes.smoke_color {
        put("smoke_color", Value::String(v.to_string()));
    }
    if let Some(v) = changes.camera_mode {
        put("camera_mode", Value::String(v.to_string()));
    }
    if let Some(v) = changes.transmission {
        put("transmission", Value::String(v.to_string()));
    }
    if let Some(v) = changes.physics_rate_hz {
        anyhow::ensure!(matches!(v, 60 | 144), "physics_rate_hz must be 60 or 144");
        put("physics_rate_hz", Value::Integer(i64::from(v)));
    }
    if let Some(v) = changes.minimap {
        put("minimap", Value::String(v.to_string()));
    }
    for (key, value) in [("free_roam_map_mode", changes.free_roam_map_mode), ("race_map_mode", changes.race_map_mode)] {
        if let Some(mode) = value {
            put(key, Value::String(mode.to_string()));
        }
    }
    if let Some(v) = changes.hud_layout {
        put("hud_layout", Value::String(v.to_string()));
    }
    changes.custom_hud_skin.into_iter().for_each(|v| put("custom_hud_skin", Value::String(v.to_string())));
    let named = [
        ("ui_style", changes.ui_style.map(|v| v.to_string())),
        ("language", changes.language.map(|v| v.to_string())),
        ("world", changes.world.map(|v| v.to_string())),
        ("speed_units", changes.speed_units.map(|v| v.to_string())),
        ("bike_steering", changes.bike_steering.map(|v| v.to_string())),
        ("ui_theme", changes.ui_theme.map(|v| v.to_string())),
        ("post_tonemap", changes.post_tonemap.map(|v| v.to_string())),
    ];
    for (key, value) in named {
        if let Some(v) = value {
            put(key, Value::String(v));
        }
    }
    for (key, value) in super::rider_write::entries(changes) {
        put(key, value);
    }
    if let Some(v) = changes.visual_treatment {
        put("visual_treatment", Value::String(v.to_string()));
    }
    if let Some(v) = changes.reflections {
        put("reflections", Value::String(v.to_string()));
    }
    if let Some(v) = changes.reflection_cube_size {
        put("reflection_cube_size", Value::String(v.to_string()));
    }
    if let Some(v) = changes.reflection_mirror_size {
        put("reflection_mirror_size", Value::String(v.to_string()));
    }
    if let Some(v) = changes.reflection_pow2 {
        put("reflection_pow2", Value::Boolean(v));
    }
    if let Some(v) = changes.mirror_tint {
        put("mirror_tint", Value::String(v.to_string()));
    }
    if let Some(v) = changes.reflection_distance {
        put("reflection_distance", Value::String(v.to_string()));
    }
    if let Some(v) = changes.reflection_lod {
        put("reflection_lod", Value::String(v.to_string()));
    }
    if let Some(v) = changes.reflection_content {
        put("reflection_content", Value::String(v.to_string()));
    }
    if let Some(v) = changes.vehicle_reflection_brightness {
        put("vehicle_reflection_brightness", Value::String(v.to_string()));
    }
    if let Some(v) = changes.shadows {
        put("shadows", Value::String(v.to_string()));
    }
    if let Some(v) = changes.ao {
        put("ao", Value::String(v.to_string()));
    }
    if let Some(v) = changes.ao_intensity {
        put("ao_intensity", Value::Integer(i64::from(v.0)));
    }
    if let Some(v) = changes.ao_compare {
        put("ao_compare", Value::Boolean(v));
    }
    if let Some(v) = changes.ao_method {
        put("ao_method", Value::String(v.to_string()));
    }
    if let Some(v) = changes.ao_depth_mips {
        put("ao_depth_mips", Value::Boolean(v));
    }
    if let Some(v) = changes.texture_filtering {
        put("texture_filtering", Value::String(v.to_string()));
    }
    if let Some(v) = changes.rain_droplet_scale {
        put("rain_droplet_scale", Value::Float(f64::from(v)));
    }
    if let Some(v) = changes.road_reflections {
        put("road_reflections", Value::String(v.to_string()));
    }
    if let Some(v) = changes.road_reflection_resolution {
        put("road_reflection_resolution", Value::String(v.to_string()));
    }
    if let Some(v) = changes.post_aa {
        put("post_aa", Value::String(v.to_string()));
    }
    if let Some(v) = changes.render_scale {
        put("render_scale", Value::Integer(i64::from(v.percent())));
    }
    if let Some(v) = changes.upscaler {
        put("upscaler", Value::String(v.to_string()));
    }
    if let Some(v) = changes.upscale_sharpness {
        put("upscale_sharpness", Value::Integer(i64::from(v.0)));
    }
    if let Some(v) = changes.upscale_quality {
        put("upscale_quality", Value::String(super::auto_upscale::quality_to_file(v)));
    }
    if let Some(v) = changes.ray_tracing {
        put("ray_tracing", Value::String(v.to_string()));
    }
    if let Some(v) = changes.paddle_up {
        put("paddle_up", Value::Integer(i64::from(v)));
    }
    if let Some(v) = changes.paddle_down {
        put("paddle_down", Value::Integer(i64::from(v)));
    }
    for (key, value) in [("manual_clutch", changes.manual_clutch), ("h_shifter", changes.h_shifter)] {
        if let Some(v) = value {
            put(key, Value::Boolean(v));
        }
    }
    if let Some(v) = changes.motion_blur {
        put("motion_blur", Value::Boolean(v));
    }
    if let Some(v) = changes.motion_blur_strength {
        put("motion_blur_strength", Value::Float(f64::from(v)));
    }
    if let Some(v) = changes.grading_strength {
        put("grading_strength", Value::Float(f64::from(v)));
    }
    fe_shadows::put_into(&changes.fe_shadows, &mut put);
    super::net::put_into(&changes.net, &mut put);
    hd_content::merge_into(&mut table, &changes.hd_content);
    custom_fonts::merge_into(&mut table, &changes.custom_fonts);
    super::hud::merge_into(&mut table, &changes.hud_options);
    toml::to_string(&table).context("serializing the config file")
}

/// Applies `changes` to the file at `path`, creating it (and its folder) if needed.
pub fn write(path: &Path, changes: &Partial) -> Result<()> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let text = merge(&super::look::marked(existing), changes).with_context(|| path.display().to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    save_store::replace_file(path, text.as_bytes()).with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;
    use crate::app::pacing::MaxFps;
    use crate::devtools::{ShowMetrics, ShowReadout};
    use crate::settings::{Percent, file};

    #[test]
    fn shadows_round_trip_and_the_higher_layer_wins() {
        use crate::settings::ShadowQuality;
        let changes = Partial { shadows: Some(ShadowQuality::High), ..Default::default() };
        let text = merge("future_option = 42", &changes).unwrap();
        let saved = file::parse(&text, "test");
        assert_eq!(saved, changes);
        let override_layer = Partial { shadows: Some(ShadowQuality::Off), ..Default::default() };
        assert_eq!(crate::settings::Settings::from(override_layer.or(saved)).shadows, ShadowQuality::Off);
    }

    #[test]
    fn tire_toggles_round_trip() {
        let changes = Partial {
            tire_smoke: Some(false),
            skid_marks: Some(true),
            smoke_quality: Some(crate::settings::SmokeQuality::High),
            ..Partial::default()
        };
        assert_eq!(file::parse(&merge("", &changes).unwrap(), "test"), changes);
    }

    #[test]
    fn ambient_occlusion_round_trips_and_higher_layers_override_it() {
        use crate::settings::AoQuality;
        let changes = Partial {
            ao: Some(AoQuality::High),
            ao_intensity: Some(Percent(60)),
            ao_compare: Some(true),
            ao_depth_mips: Some(true),
            ..Default::default()
        };
        let text = merge("future_option = 42", &changes).unwrap();
        assert!(text.contains("future_option = 42"));
        let saved = file::parse(&text, "test");
        assert_eq!(saved, changes);
        let override_layer = Partial { ao: Some(AoQuality::Off), ao_compare: Some(false), ..Default::default() };
        let s = super::super::Settings::from(override_layer.or(saved));
        assert_eq!((s.ao, s.ao_intensity, s.ao_compare), (AoQuality::Off, Percent(60), false));
        assert!(s.ao_depth_mips);
    }

    #[test]
    fn display_settings_round_trip_without_dropping_other_keys() {
        use crate::settings::{Monitor, Resolution, WindowMode};
        let changes = Partial {
            window_mode: Some(WindowMode::Exclusive),
            monitor: Some(Monitor::Index(2)),
            resolution: Some(Resolution::pixels(1920, 1080).unwrap()),
            ..Partial::default()
        };
        let text = merge("future_option = 3", &changes).unwrap();
        assert_eq!(file::parse(&text, "test"), changes);
        assert!(text.contains("future_option = 3"));
    }

    #[test]
    fn keeps_game_dir_and_unknown_keys_and_replaces_the_changed_ones() {
        let before = "game_dir = 'D:/NFS'\nvsync = true\nfuture_option = 3\n";
        let changes = Partial { vsync: Some(false), master_volume: Some(Percent(40)), ..Partial::default() };
        let after = merge(before, &changes).unwrap();
        let table: Table = after.parse().unwrap();
        assert_eq!(table["game_dir"].as_str(), Some("D:/NFS"));
        assert_eq!(table["future_option"].as_integer(), Some(3));
        assert_eq!(table["vsync"].as_bool(), Some(false));
        assert_eq!(table["master_volume"].as_integer(), Some(40));
    }

    #[test]
    fn what_is_written_reads_back() {
        let changes = Partial {
            vsync: Some(false),
            max_fps: Some(MaxFps::from_str("120").unwrap()),
            frame_latency: Some(1),
            present_mode: Some(super::super::PresentMode::Mailbox),
            show_metrics: Some(ShowMetrics::Advanced),
            show_readout: Some(ShowReadout::Full),
            master_volume: Some(Percent(10)),
            music_volume: Some(Percent(20)),
            sfx_volume: Some(Percent(30)),
            engine_volume: Some(Percent(40)),
            speech_volume: Some(Percent(50)),
            hud: Some(false),
            radio: Some(false),
            movie_surround: Some(false),
            traffic_lights: Some(false),
            cop_health_bars: Some(true),
            transmission: Some(crate::settings::Transmission::Manual),
            minimap: Some(crate::settings::MinimapMode::Rotating),
            paddle_up: Some(5),
            paddle_down: Some(6),
            manual_clutch: Some(true),
            h_shifter: Some(true),
            ..Partial::default()
        };
        let text = merge("", &changes).unwrap();
        assert_eq!(file::parse(&text, "test"), changes);
    }

    #[test]
    fn an_unchanged_layer_leaves_the_file_as_data() {
        let before = "game_dir = 'D:/NFS'\n";
        let after = merge(before, &Partial::default()).unwrap();
        assert_eq!(after.parse::<Table>().unwrap(), before.parse::<Table>().unwrap());
    }

    #[test]
    fn a_broken_file_is_not_overwritten() {
        assert!(merge("this is = = not toml", &Partial::default()).is_err());
    }

    #[test]
    fn writes_a_new_file_in_a_new_folder() {
        let dir = std::env::temp_dir().join(format!("nfsmw-settings-test-{}", std::process::id()));
        let path = dir.join("nested").join("config.toml");
        write(&path, &Partial { hud: Some(false), ..Partial::default() }).unwrap();
        assert_eq!(file::read(&path).hud, Some(false));
        write(&path, &Partial { vsync: Some(false), ..Partial::default() }).unwrap();
        let both = file::read(&path);
        assert_eq!((both.hud, both.vsync), (Some(false), Some(false)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
