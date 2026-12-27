//! Settings from the per-user config file.
//!
//! The file is TOML and is shared with `game_dir` (read by `game-install`). Each key is read on its
//! own, so one bad value does not discard the others.

use std::path::Path;
use std::str::FromStr;

use toml::{Table, Value};

use super::BikeClass;
use super::custom_fonts;
use super::fe_shadows;
use super::hd_content;
use super::partial::{Partial, Percent};
use super::{
    CameraMode, CarShading, Deadzone, GraphicsPreset, HudLayout, MinimapMode, RadioHudStyle, Sensitivity, SpeedUnits,
    Transmission, UiStyle, UiTheme,
};
use super::{
    Monitor, PostAa, PostBloom, PostTonemap, RayTracingLevel, RenderScale, RendererKind, Resolution, SmokeQuality,
    UpscaleMode, UpscaleQuality, WindowMode,
};
use crate::app::pacing::MaxFps;
use crate::devtools::{ShowMetrics, ShowReadout};

/// Read the layer from `path`. A missing file is an empty layer; a broken one is reported and ignored.
pub fn read(path: &Path) -> Partial {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text, &path.display().to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Partial::default(),
        Err(e) => {
            log::warn!("cannot read {}: {e}", path.display());
            Partial::default()
        }
    }
}

/// Parse the file's text. `origin` names the file in warnings.
pub fn parse(text: &str, origin: &str) -> Partial {
    let table = match text.parse::<Table>() {
        Ok(t) => t,
        Err(e) => {
            log::warn!("ignoring {origin}: {e}");
            return Partial::default();
        }
    };
    let nav = table.get("navigation").and_then(Value::as_table);
    Partial {
        reflex: field(&table, origin, "reflex", |v| text_of(v)?.parse()),
        frame_generation: field(&table, origin, "frame_generation", |v| text_of(v)?.parse()),
        traffic_policy: table.get("traffic_tuning").and_then(|v| super::TrafficPolicy::read(v, origin)),
        pursuit_options: table.get("pursuit_options").and_then(|v| super::PursuitOptions::read(v, origin)),
        game_moments: table.get("game_moments").and_then(|v| super::game_moments::GameMoments::read(v, origin)),
        player_rows: table.get("player_options").and_then(|v| super::player_rows::PlayerRows::read(v, origin)),
        detail: table.get("detail").and_then(|v| super::DetailSettings::read(v, origin)),
        appearance: table.get("appearance").and_then(|v| super::Appearance::read(v, origin)),
        always_rain: None,
        rain_amount: None,
        game_speed: None,
        physics_rate_hz: field(&table, origin, "physics_rate_hz", |v| match v {
            Value::Integer(n) => super::parse_physics_rate(&n.to_string()),
            other => super::parse_physics_rate(text_of(other)?),
        }),
        animation_speed: None,
        car_scale: None,
        headlights_key: None,
        no_rev_limiter: None,
        show_hud_on_look_back: None,
        deadzone_mode: field(&table, origin, "deadzone_mode", |v| super::DeadzoneMode::from_str(text_of(v)?)),
        steering_deadzone: field(&table, origin, "steering_deadzone", |v| {
            Deadzone::from_str(&v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))
        }),
        camera_deadzone: field(&table, origin, "camera_deadzone", |v| {
            Deadzone::from_str(&v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))
        }),
        trigger_deadzone: field(&table, origin, "trigger_deadzone", |v| {
            Deadzone::from_str(&v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))
        }),
        steering_sensitivity: field(&table, origin, "steering_sensitivity", |v| {
            Sensitivity::from_str(&v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))
        }),
        camera_sensitivity: field(&table, origin, "camera_sensitivity", |v| {
            Sensitivity::from_str(&v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))
        }),
        mouse_sensitivity: field(&table, origin, "mouse_sensitivity", |v| {
            Sensitivity::from_str(&v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))
        }),
        invert_camera_y: field(&table, origin, "invert_camera_y", boolean),
        backend: field(&table, origin, "backend", |v| text_of(v)?.parse().map_err(|e| format!("{e}"))),
        renderer: field(&table, origin, "renderer", |v| RendererKind::from_str(text_of(v)?)),
        vsync: field(&table, origin, "vsync", |v| v.as_bool().ok_or_else(|| "expected true or false".to_owned())),
        max_fps: field(&table, origin, "max_fps", |v| match v {
            Value::Integer(n) => MaxFps::from_str(&n.to_string()),
            other => MaxFps::from_str(text_of(other)?),
        }),
        frame_latency: field(&table, origin, "frame_latency", |v| match v {
            Value::Integer(n) => super::parse_frame_latency(&n.to_string()),
            other => super::parse_frame_latency(text_of(other)?),
        }),
        present_mode: field(&table, origin, "present_mode", |v| super::PresentMode::from_str(text_of(v)?)),
        show_metrics: field(&table, origin, "show_metrics", |v| ShowMetrics::from_str(text_of(v)?)),
        window_mode: field(&table, origin, "window_mode", |v| WindowMode::from_str(text_of(v)?)),
        monitor: field(&table, origin, "monitor", |v| match v {
            Value::Integer(n) => Monitor::from_str(&n.to_string()),
            other => Monitor::from_str(text_of(other)?),
        }),
        resolution: field(&table, origin, "resolution", |v| Resolution::from_str(text_of(v)?)),
        show_readout: field(&table, origin, "show_readout", |v| ShowReadout::from_str(text_of(v)?)),
        master_volume: field(&table, origin, "master_volume", percent),
        music_volume: field(&table, origin, "music_volume", percent),
        menu_music_volume: field(&table, origin, "menu_music_volume", percent),
        game_music_volume: field(&table, origin, "game_music_volume", percent),
        sfx_volume: field(&table, origin, "sfx_volume", percent),
        engine_volume: field(&table, origin, "engine_volume", percent),
        audio_output: table
            .get("audio_output")
            .and_then(Value::as_table)
            .and_then(|output| field(output, origin, "mode", |v| text_of(v)?.parse())),
        speech_volume: field(&table, origin, "speech_volume", percent),
        hud: field(&table, origin, "hud", |v| v.as_bool().ok_or_else(|| "expected true or false".to_owned())),
        tire_smoke: field(&table, origin, "tire_smoke", boolean),
        radio: field(&table, origin, "radio", boolean),
        interactive_music: field(&table, origin, "interactive_music", boolean),
        movie_surround: field(&table, origin, "movie_surround", boolean),
        skip_intro: field(&table, origin, "skip_intro", boolean),
        graphics_preset: field(&table, origin, "graphics_preset", |v| GraphicsPreset::from_str(text_of(v)?)),
        car_shading: field(&table, origin, "car_shading", |v| CarShading::from_str(text_of(v)?)),
        traffic: field(&table, origin, "traffic", count),
        cop_share: field(&table, origin, "cop_share", percent),
        traffic_lights: field(&table, origin, "traffic_lights", boolean),
        cop_health_bars: field(&table, origin, "cop_health_bars", boolean),
        smoke_quality: field(&table, origin, "smoke_quality", |v| SmokeQuality::from_str(text_of(v)?)),
        smoke_color_mode: field(&table, origin, "smoke_color_mode", |v| super::SmokeColorMode::from_str(text_of(v)?)),
        smoke_color: field(&table, origin, "smoke_color", |v| super::SmokeColor::from_str(text_of(v)?)),
        skid_marks: field(&table, origin, "skid_marks", boolean),
        collision_sparks: field(&table, origin, "collision_sparks", boolean),
        spark_style: field(&table, origin, "spark_style", |v| super::SparkStyle::from_str(text_of(v)?)),
        speed_trails: field(&table, origin, "speed_trails", boolean),
        speed_trail_style: field(&table, origin, "speed_trail_style", |v| {
            super::SpeedTrailStyle::from_str(text_of(v)?)
        }),
        exhaust_flames: field(&table, origin, "exhaust_flames", boolean),
        enhanced_exhaust: field(&table, origin, "enhanced_exhaust", boolean),
        enhanced_event_rings: field(&table, origin, "enhanced_event_rings", boolean),
        race_checkpoints: nav.and_then(|table| field(table, origin, "race_checkpoints", boolean)),
        gps_guidance: nav.and_then(|table| field(table, origin, "gps_guidance", |v| text_of(v)?.parse())),
        scene_depth_of_field: field(&table, origin, "scene_depth_of_field", boolean),
        enhanced_lamps: field(&table, origin, "enhanced_lamps", boolean),
        exhaust_style: super::exhaust_style::parse(&table),
        enhanced_weather: super::enhanced_weather::parse(&table),
        backfire_style: table.get("backfire_style").and_then(super::backfire_style::parse),
        modern_blur: table.get(super::modern_blur::TABLE).and_then(|v| super::ModernBlur::read(v, origin)),
        spark_tuning: table.get("spark_tuning").and_then(super::spark_tuning::parse),
        tail_trail_style: table.get("tail_trail_style").and_then(super::tail_trail_style::parse),
        turn_signals: field(&table, origin, "turn_signals", boolean),
        boot_to_menu: field(&table, origin, "boot_to_menu", boolean),
        ug2_bonus: field(&table, origin, "ug2_bonus", boolean),
        rider_gear: field(&table, origin, "rider_gear", boolean),
        easy_wheelie: field(&table, origin, "easy_wheelie", boolean),
        air_control: field(&table, origin, "air_control", boolean),
        live_dash: field(&table, origin, "live_dash", boolean),
        rear_view_mirror: field(&table, origin, "rear_view_mirror", boolean),
        discord: field(&table, origin, "discord", boolean),
        discord_time_played: field(&table, origin, "discord_time_played", boolean),
        discord_join: field(&table, origin, "discord_join", boolean),
        mods: super::mods::read_mode(&table, origin),
        transmission: field(&table, origin, "transmission", |v| Transmission::from_str(text_of(v)?)),
        camera_mode: field(&table, origin, "camera_mode", |v| CameraMode::from_str(text_of(v)?)),
        minimap: field(&table, origin, "minimap", |v| MinimapMode::from_str(text_of(v)?)),
        free_roam_map_mode: field(&table, origin, "free_roam_map_mode", |v| MinimapMode::from_str(text_of(v)?)),
        race_map_mode: field(&table, origin, "race_map_mode", |v| MinimapMode::from_str(text_of(v)?)),
        hud_layout: field(&table, origin, "hud_layout", |v| HudLayout::from_str(text_of(v)?)),
        hud_options: super::hud::read(&table, origin),
        // `radio_hud` is the legacy key: read only when this file sets no `ui_style` (`docs/specs/ui-themes.md` section 11).
        ui_theme: field(&table, origin, "ui_theme", |v| UiTheme::from_str(text_of(v)?)),
        ui_style: field(&table, origin, "ui_style", |v| UiStyle::from_str(text_of(v)?)).or_else(|| {
            field(&table, origin, "radio_hud", |v| RadioHudStyle::from_str(text_of(v)?).map(UiStyle::from))
        }),
        custom_hud_skin: field(&table, origin, "custom_hud_skin", |v| super::CustomHudSkin::from_str(text_of(v)?)),
        speed_units: field(&table, origin, "speed_units", |v| SpeedUnits::from_str(text_of(v)?)),
        riding_style_road: riding_style(&table, origin, BikeClass::Road),
        riding_style_motard: riding_style(&table, origin, BikeClass::Motard),
        riding_style_offroad: riding_style(&table, origin, BikeClass::Offroad),
        brake_fingers: field(&table, origin, "brake_fingers", |v| {
            super::BrakeFingers::from_str(&v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))
        }),
        clutch_fingers: field(&table, origin, "clutch_fingers", |v| {
            super::ClutchFingers::from_str(&v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()))
        }),
        bike_steering: field(&table, origin, "bike_steering", |v| super::BikeSteering::from_str(text_of(v)?)),
        language: field(&table, origin, "language", |v| super::LanguageTag::from_str(text_of(v)?)),
        world: field(&table, origin, "world", |v| super::world_id::WorldId::from_str(text_of(v)?)),
        post_tonemap: field(&table, origin, "post_tonemap", |v| PostTonemap::from_str(text_of(v)?)),
        post_bloom: field(&table, origin, "post_bloom", |v| PostBloom::from_str(text_of(v)?)),
        visual_treatment: field(&table, origin, "visual_treatment", |v| super::VisualTreatment::from_str(text_of(v)?)),
        post_aa: field(&table, origin, "post_aa", |v| PostAa::from_str(text_of(v)?)),
        texture_filtering: field(&table, origin, "texture_filtering", |v| {
            super::TextureFiltering::from_str(text_of(v)?)
        }),
        reflections: field(&table, origin, "reflections", |v| super::ReflectionQuality::from_str(text_of(v)?)),
        rain_droplet_scale: field(&table, origin, "rain_droplet_scale", number),
        road_reflections: field(&table, origin, "road_reflections", |v| super::RoadReflections::from_str(text_of(v)?)),
        road_reflection_resolution: field(&table, origin, "road_reflection_resolution", |v| {
            super::RoadReflectionResolution::from_str(text_of(v)?)
        }),
        reflection_cube_size: field(&table, origin, "reflection_cube_size", super::reflection_res::size_from_toml),
        reflection_mirror_size: field(&table, origin, "reflection_mirror_size", super::reflection_res::size_from_toml),
        reflection_pow2: field(&table, origin, "reflection_pow2", boolean),
        mirror_tint: field(&table, origin, "mirror_tint", super::reflection_res::tint_from_toml),
        reflection_distance: field(&table, origin, "reflection_distance", |v| {
            blackbox_gfx::reflection::distance::ReflectionDistance::from_str(text_of(v)?)
        }),
        reflection_lod: field(&table, origin, "reflection_lod", |v| {
            blackbox_gfx::reflection::lod::ReflectionLod::from_str(text_of(v)?)
        }),
        reflection_content: field(&table, origin, "reflection_content", |v| {
            blackbox_gfx::reflection::content::ReflectionContent::from_str(text_of(v)?)
        }),
        vehicle_reflection_brightness: field(
            &table,
            origin,
            "vehicle_reflection_brightness",
            super::reflection_extra::brightness_from_toml,
        ),
        shadows: field(&table, origin, "shadows", |v| super::ShadowQuality::from_str(text_of(v)?)),
        ao: field(&table, origin, "ao", |v| super::AoQuality::from_str(text_of(v)?)),
        ao_intensity: field(&table, origin, "ao_intensity", percent),
        ao_compare: field(&table, origin, "ao_compare", boolean),
        ao_depth_mips: field(&table, origin, "ao_depth_mips", boolean),
        ao_method: field(&table, origin, "ao_method", |v| super::AoMethod::from_str(text_of(v)?)),
        render_scale: field(&table, origin, "render_scale", |v| match v {
            Value::Integer(n) => RenderScale::from_str(&n.to_string()),
            Value::Float(f) => RenderScale::from_str(&format!("{f:?}")),
            other => RenderScale::from_str(text_of(other)?),
        }),
        upscaler: field(&table, origin, "upscaler", |v| UpscaleMode::from_str(text_of(v)?)),
        upscale_sharpness: field(&table, origin, "upscale_sharpness", percent),
        upscale_quality: field(&table, origin, "upscale_quality", |v| UpscaleQuality::from_str(text_of(v)?)),
        ray_tracing: field(&table, origin, "ray_tracing", |v| RayTracingLevel::from_str(text_of(v)?)),
        paddle_up: field(&table, origin, "paddle_up", button_code),
        paddle_down: field(&table, origin, "paddle_down", button_code),
        manual_clutch: field(&table, origin, "manual_clutch", boolean),
        h_shifter: field(&table, origin, "h_shifter", boolean),
        motion_blur: field(&table, origin, "motion_blur", boolean),
        motion_blur_strength: field(&table, origin, "motion_blur_strength", number),
        grading_strength: field(&table, origin, "grading_strength", number),
        hd_content: hd_content::read(&table),
        custom_fonts: custom_fonts::read(&table),
        fe_shadows: fe_shadows::read(&table, origin),
        net: super::net::read(&table, origin),
        xenon_effects: super::xenon_effects::read(&table),
    }
}

/// Read `key` through `convert`; a value of the wrong kind is reported and ignored.
fn field<T>(table: &Table, origin: &str, key: &str, convert: impl Fn(&Value) -> Result<T, String>) -> Option<T> {
    convert(table.get(key)?).map_err(|e| log::warn!("{origin}: ignoring `{key}`: {e}")).ok()
}

/// The riding style of a class of bike: its own key, else the single `riding_style` key this setting was before there were three.
fn riding_style(table: &Table, origin: &str, class: BikeClass) -> Option<super::RidingStyle> {
    let parse = |v: &Value| super::RidingStyle::from_str(text_of(v)?);
    field(table, origin, class.key(), parse).or_else(|| field(table, origin, "riding_style", parse))
}

fn boolean(v: &Value) -> Result<bool, String> {
    v.as_bool().ok_or_else(|| "expected true or false".to_owned())
}

/// A plain number, whole or fractional.
fn number(v: &Value) -> Result<f32, String> {
    let n = match v {
        Value::Integer(n) => *n as f64,
        Value::Float(f) => *f,
        _ => return Err("expected a number".to_owned()),
    };
    Ok(n as f32)
}

/// A volume written as a number (`70`, `0.7`) or a string (`"70%"`).
fn percent(v: &Value) -> Result<Percent, String> {
    match v {
        Value::Integer(n) => Percent::from_str(&n.to_string()),
        Value::Float(f) => Percent::from_str(&format!("{f:?}")),
        other => Percent::from_str(text_of(other)?),
    }
}

/// A count of cars: a whole number from 0 up.
fn count(v: &Value) -> Result<u32, String> {
    let n = v.as_integer().ok_or_else(|| "expected a number of cars".to_owned())?;
    u32::try_from(n).map_err(|_| format!("{n} is not a number of cars"))
}

/// A gamepad button code: a whole number from 0 up.
fn button_code(v: &Value) -> Result<u32, String> {
    let n = v.as_integer().ok_or_else(|| "expected a button code".to_owned())?;
    u32::try_from(n).map_err(|_| format!("{n} is not a button code"))
}

fn text_of(v: &Value) -> Result<&str, String> {
    v.as_str().ok_or_else(|| "expected a string".to_owned())
}

#[cfg(test)]
mod tests {
    use blackbox_gfx::GraphicsApi;

    use super::*;

    #[test]
    fn reads_values_and_leaves_game_dir_alone() {
        let p = parse("game_dir = 'D:/NFS'\nbackend = 'vulkan'\nvsync = false\nmax_fps = 144\n", "test");
        assert_eq!(p.backend, Some(GraphicsApi::Vulkan));
        assert_eq!(p.vsync, Some(false));
        assert_eq!(p.max_fps, Some(MaxFps::from_str("144").unwrap()));
        assert_eq!(parse("max_fps = 'unlocked'", "test").max_fps, Some(MaxFps::default()));
    }

    #[test]
    fn world_map_checkpoint_setting_defaults_off_and_preserves_other_navigation_settings() {
        use crate::settings::{Settings, WorldTuning, write};
        let original = "[navigation]\nother = 17\n";
        let defaults = Settings::from(parse(original, "test"));
        assert!(!WorldTuning::from(&defaults).race_checkpoints);
        let layer = Partial { race_checkpoints: Some(true), ..Default::default() };
        let saved = write::merge(original, &layer).unwrap();
        assert!(saved.contains("other = 17"));
        assert_eq!(parse(&saved, "test"), layer);
        let changed = Settings::from(layer);
        assert!(WorldTuning::from(&changed).race_checkpoints);
        assert_eq!(changed.graphics_layer().race_checkpoints, Some(true));
    }

    #[test]
    fn reads_the_skip_intro_switch() {
        assert_eq!(parse("skip_intro = true\n", "test").skip_intro, Some(true));
        assert_eq!(parse("skip_intro = 'yes'\n", "test").skip_intro, None);
    }

    #[test]
    fn reads_volumes_as_numbers_or_text() {
        let p = parse("master_volume = 70\nmusic_volume = 0.25\nsfx_volume = '40%'\nengine_volume = 300\n", "test");
        assert_eq!(
            (p.master_volume, p.music_volume, p.sfx_volume),
            (Some(Percent(70)), Some(Percent(25)), Some(Percent(40)))
        );
        assert_eq!(p.engine_volume, None);
        assert_eq!(parse("speech_volume = 60\n", "test").speech_volume, Some(Percent(60)));
    }

    #[test]
    fn reads_the_readout_level() {
        assert_eq!(parse("show_readout = 'off'", "test").show_readout, Some(ShowReadout::Off));
        assert_eq!(parse("show_readout = 3", "test").show_readout, None);
    }

    #[test]
    fn reads_the_hud_switch() {
        assert_eq!(
            parse(
                "hud = false
",
                "test"
            )
            .hud,
            Some(false)
        );
        assert_eq!(
            parse(
                "hud = 'maybe'
",
                "test"
            )
            .hud,
            None
        );
    }

    #[test]
    fn reads_the_minimap_mode() {
        assert_eq!(parse("minimap = 'rotating'", "test").minimap, Some(MinimapMode::Rotating));
        assert_eq!(parse("minimap = 'off'", "test").minimap, Some(MinimapMode::Off));
        assert_eq!(parse("minimap = true", "test").minimap, None);
    }

    #[test]
    fn reads_the_transmission() {
        assert_eq!(parse("transmission = 'manual'", "test").transmission, Some(Transmission::Manual));
        assert_eq!(parse("transmission = 'automatic'", "test").transmission, Some(Transmission::Automatic));
        assert_eq!(parse("transmission = 3", "test").transmission, None);
        let p = parse(
            "paddle_up = 7
paddle_down = -1",
            "test",
        );
        assert_eq!((p.paddle_up, p.paddle_down), (Some(7), None));
    }

    #[test]
    fn reads_the_wheel_switches() {
        let p = parse("manual_clutch = true\nh_shifter = false", "test");
        assert_eq!((p.manual_clutch, p.h_shifter), (Some(true), Some(false)));
        let bad = parse("manual_clutch = 'yes'\nh_shifter = 1", "test");
        assert_eq!((bad.manual_clutch, bad.h_shifter), (None, None));
    }

    #[test]
    fn a_bad_value_does_not_discard_the_others() {
        let p = parse("backend = 'dx11'\nvsync = false\n", "test");
        assert_eq!(p.backend, None);
        assert_eq!(p.vsync, Some(false));
    }

    #[test]
    fn broken_or_missing_files_are_empty() {
        assert_eq!(parse("this is = = not toml", "test"), Partial::default());
        assert_eq!(read(Path::new("does/not/exist.toml")), Partial::default());
    }
}
