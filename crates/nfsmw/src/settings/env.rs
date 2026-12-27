//! Settings from environment variables.

use std::str::FromStr;

use super::BikeClass;
use super::custom_fonts;
use super::fe_shadows;
use super::hd_content;
use super::partial::{Partial, Percent, parse_bool};
use super::{
    CameraMode, CarShading, Deadzone, GraphicsPreset, HudLayout, MinimapMode, RadioHudStyle, Sensitivity, SpeedUnits,
    Transmission, UiStyle,
};
use super::{
    Monitor, PostAa, PostBloom, PostTonemap, RayTracingLevel, RenderScale, RendererKind, Resolution, SmokeQuality,
    UpscaleMode, UpscaleQuality, WindowMode,
};
use crate::app::pacing::MaxFps;
use crate::devtools::{ShowMetrics, ShowReadout};

pub const BACKEND: &str = "NFSMW_BACKEND";
pub const RENDERER: &str = "NFSMW_RENDERER";
pub const VSYNC: &str = "NFSMW_VSYNC";
pub const MAX_FPS: &str = "NFSMW_MAX_FPS";
pub const FRAME_LATENCY: &str = "NFSMW_FRAME_LATENCY";
pub const PRESENT_MODE: &str = "NFSMW_PRESENT_MODE";
pub const SHOW_METRICS: &str = "NFSMW_SHOW_METRICS";
pub const WINDOW_MODE: &str = "NFSMW_WINDOW_MODE";
pub const MONITOR: &str = "NFSMW_MONITOR";
pub const RESOLUTION: &str = "NFSMW_RESOLUTION";
pub const SHOW_READOUT: &str = "NFSMW_SHOW_READOUT";
pub const MASTER_VOLUME: &str = "NFSMW_MASTER_VOLUME";
pub const MUSIC_VOLUME: &str = "NFSMW_MUSIC_VOLUME";
pub const MENU_MUSIC_VOLUME: &str = "NFSMW_MENU_MUSIC_VOLUME";
pub const GAME_MUSIC_VOLUME: &str = "NFSMW_GAME_MUSIC_VOLUME";
pub const SFX_VOLUME: &str = "NFSMW_SFX_VOLUME";
pub const ENGINE_VOLUME: &str = "NFSMW_ENGINE_VOLUME";
pub const SPEECH_VOLUME: &str = "NFSMW_SPEECH_VOLUME";
pub const HUD: &str = "NFSMW_HUD";
pub const TIRE_SMOKE: &str = "NFSMW_TIRE_SMOKE";
pub const RADIO: &str = "NFSMW_RADIO";
pub const SKIP_INTRO: &str = "NFSMW_SKIP_INTRO";
pub const GRAPHICS_PRESET: &str = "NFSMW_GRAPHICS_PRESET";
pub const CAR_SHADING: &str = "NFSMW_CAR_SHADING";
pub const TRAFFIC: &str = "NFSMW_TRAFFIC";
pub const COP_SHARE: &str = "NFSMW_COP_SHARE";
pub const TRAFFIC_LIGHTS: &str = "NFSMW_TRAFFIC_LIGHTS";
pub const COP_HEALTH_BARS: &str = "NFSMW_COP_HEALTH_BARS";
pub const SMOKE_QUALITY: &str = "NFSMW_SMOKE_QUALITY";
pub const SMOKE_COLOR_MODE: &str = "NFSMW_SMOKE_COLOR_MODE";
pub const SMOKE_COLOR: &str = "NFSMW_SMOKE_COLOR";
pub const SKID_MARKS: &str = "NFSMW_SKID_MARKS";
pub const COLLISION_SPARKS: &str = "NFSMW_COLLISION_SPARKS";
pub const SPARK_STYLE: &str = "NFSMW_SPARK_STYLE";
pub const SPEED_TRAILS: &str = "NFSMW_SPEED_TRAILS";
pub const SPEED_TRAIL_STYLE: &str = "NFSMW_SPEED_TRAIL_STYLE";
pub const EXHAUST_FLAMES: &str = "NFSMW_EXHAUST_FLAMES";
pub const REAR_VIEW_MIRROR: &str = "NFSMW_REAR_VIEW_MIRROR";
pub const DISCORD: &str = "NFSMW_DISCORD";
pub const DISCORD_TIME_PLAYED: &str = "NFSMW_DISCORD_TIME_PLAYED";
pub const DISCORD_JOIN: &str = "NFSMW_DISCORD_JOIN";
pub const MODS: &str = "NFSMW_MODS";
pub const TRANSMISSION: &str = "NFSMW_TRANSMISSION";
pub const PHYSICS_RATE_HZ: &str = "NFSMW_PHYSICS_RATE_HZ";
pub const CAMERA_MODE: &str = "NFSMW_CAMERA_MODE";
pub const MINIMAP: &str = "NFSMW_MINIMAP";
pub const FREE_ROAM_MAP_MODE: &str = "NFSMW_FREE_ROAM_MAP_MODE";
pub const RACE_MAP_MODE: &str = "NFSMW_RACE_MAP_MODE";
pub const HUD_LAYOUT: &str = "NFSMW_HUD_LAYOUT";
pub const UI_STYLE: &str = "NFSMW_UI_STYLE";
pub const CUSTOM_HUD_SKIN: &str = "NFSMW_CUSTOM_HUD_SKIN";
pub const SPEED_UNITS: &str = "NFSMW_SPEED_UNITS";
/// The riding style of every class at once (the variable of the single setting this was before the three of `BikeClass::env`).
pub const RIDING_STYLE: &str = "NFSMW_RIDING_STYLE";
pub const BRAKE_FINGERS: &str = "NFSMW_BRAKE_FINGERS";
pub const CLUTCH_FINGERS: &str = "NFSMW_CLUTCH_FINGERS";
pub const BIKE_STEERING: &str = "NFSMW_BIKE_STEERING";
pub const LANGUAGE: &str = "NFSMW_LANGUAGE";
pub const WORLD: &str = "NFSMW_WORLD";
/// The legacy radio switch. Read only when `NFSMW_UI_STYLE` is unset or invalid.
pub const RADIO_HUD: &str = "NFSMW_RADIO_HUD";
pub const POST_TONEMAP: &str = "NFSMW_POST_TONEMAP";
pub const POST_BLOOM: &str = "NFSMW_POST_BLOOM";
pub const REFLECTIONS: &str = "NFSMW_REFLECTIONS";
pub const REFLECTION_CUBE_SIZE: &str = "NFSMW_REFLECTION_CUBE_SIZE";
pub const REFLECTION_MIRROR_SIZE: &str = "NFSMW_REFLECTION_MIRROR_SIZE";
pub const REFLECTION_POW2: &str = "NFSMW_REFLECTION_POW2";
pub const MIRROR_TINT: &str = "NFSMW_MIRROR_TINT";
pub const REFLECTION_DISTANCE: &str = "NFSMW_REFLECTION_DISTANCE";
pub const REFLECTION_LOD: &str = "NFSMW_REFLECTION_LOD";
pub const REFLECTION_CONTENT: &str = "NFSMW_REFLECTION_CONTENT";
pub const VEHICLE_REFLECTION_BRIGHTNESS: &str = "NFSMW_VEHICLE_REFLECTION_BRIGHTNESS";
pub const SHADOWS: &str = "NFSMW_SHADOWS";
pub const AO: &str = "NFSMW_AO";
pub const AO_INTENSITY: &str = "NFSMW_AO_INTENSITY";
pub const AO_COMPARE: &str = "NFSMW_AO_COMPARE";
pub const AO_DEPTH_MIPS: &str = "NFSMW_AO_DEPTH_MIPS";
pub const AO_METHOD: &str = "NFSMW_AO_METHOD";
pub const POST_AA: &str = "NFSMW_POST_AA";
pub const TEXTURE_FILTERING: &str = "NFSMW_TEXTURE_FILTERING";
pub const RENDER_SCALE: &str = "NFSMW_RENDER_SCALE";
pub const UPSCALER: &str = "NFSMW_UPSCALER";
pub const UPSCALE_SHARPNESS: &str = "NFSMW_UPSCALE_SHARPNESS";
pub const UPSCALE_QUALITY: &str = "NFSMW_UPSCALE_QUALITY";
pub const RAY_TRACING: &str = "NFSMW_RAY_TRACING";
pub const PADDLE_UP: &str = "NFSMW_PADDLE_UP";
pub const PADDLE_DOWN: &str = "NFSMW_PADDLE_DOWN";
pub const MANUAL_CLUTCH: &str = "NFSMW_MANUAL_CLUTCH";
pub const H_SHIFTER: &str = "NFSMW_H_SHIFTER";
pub const MOTION_BLUR: &str = "NFSMW_MOTION_BLUR";
pub const MOTION_BLUR_STRENGTH: &str = "NFSMW_MOTION_BLUR_STRENGTH";
pub const GRADING_STRENGTH: &str = "NFSMW_GRADING_STRENGTH";

/// Read the layer through `get`, so tests need not touch the process environment. A value that
/// does not parse is reported and ignored.
pub fn read(get: impl Fn(&str) -> Option<String>) -> Partial {
    Partial {
        ui_theme: None,
        traffic_policy: None,
        pursuit_options: None,
        game_moments: None,
        player_rows: None,
        interactive_music: None,
        movie_surround: None,
        detail: None,
        appearance: None,
        always_rain: None,
        rain_amount: None,
        game_speed: None,
        physics_rate_hz: value(&get, PHYSICS_RATE_HZ, super::parse_physics_rate),
        animation_speed: None,
        car_scale: None,
        headlights_key: None,
        no_rev_limiter: None,
        show_hud_on_look_back: None,
        deadzone_mode: value(&get, "NFSMW_DEADZONE_MODE", super::DeadzoneMode::from_str),
        steering_deadzone: value(&get, "NFSMW_STEERING_DEADZONE", Deadzone::from_str),
        camera_deadzone: value(&get, "NFSMW_CAMERA_DEADZONE", Deadzone::from_str),
        trigger_deadzone: value(&get, "NFSMW_TRIGGER_DEADZONE", Deadzone::from_str),
        steering_sensitivity: value(&get, "NFSMW_STEERING_SENSITIVITY", Sensitivity::from_str),
        camera_sensitivity: value(&get, "NFSMW_CAMERA_SENSITIVITY", Sensitivity::from_str),
        mouse_sensitivity: value(&get, "NFSMW_MOUSE_SENSITIVITY", Sensitivity::from_str),
        invert_camera_y: value(&get, "NFSMW_INVERT_CAMERA_Y", parse_bool),
        backend: value(&get, BACKEND, |s| s.parse().map_err(|e| format!("{e}"))),
        renderer: value(&get, RENDERER, RendererKind::from_str),
        reflex: value(&get, "NFSMW_REFLEX", super::ReflexMode::from_str),
        frame_generation: value(&get, "NFSMW_FRAME_GENERATION", super::FrameGeneration::from_str),
        vsync: value(&get, VSYNC, parse_bool),
        max_fps: value(&get, MAX_FPS, MaxFps::from_str),
        frame_latency: value(&get, FRAME_LATENCY, super::parse_frame_latency),
        present_mode: value(&get, PRESENT_MODE, super::PresentMode::from_str),
        show_metrics: value(&get, SHOW_METRICS, ShowMetrics::from_str),
        window_mode: value(&get, WINDOW_MODE, WindowMode::from_str),
        monitor: value(&get, MONITOR, Monitor::from_str),
        resolution: value(&get, RESOLUTION, Resolution::from_str),
        show_readout: value(&get, SHOW_READOUT, ShowReadout::from_str),
        master_volume: value(&get, MASTER_VOLUME, Percent::from_str),
        music_volume: value(&get, MUSIC_VOLUME, Percent::from_str),
        menu_music_volume: value(&get, MENU_MUSIC_VOLUME, Percent::from_str),
        game_music_volume: value(&get, GAME_MUSIC_VOLUME, Percent::from_str),
        sfx_volume: value(&get, SFX_VOLUME, Percent::from_str),
        engine_volume: value(&get, ENGINE_VOLUME, Percent::from_str),
        audio_output: None,
        speech_volume: value(&get, SPEECH_VOLUME, Percent::from_str),
        hud: value(&get, HUD, parse_bool),
        tire_smoke: value(&get, TIRE_SMOKE, parse_bool),
        radio: value(&get, RADIO, parse_bool),
        skip_intro: value(&get, SKIP_INTRO, parse_bool),
        graphics_preset: value(&get, GRAPHICS_PRESET, GraphicsPreset::from_str),
        car_shading: value(&get, CAR_SHADING, CarShading::from_str),
        traffic: value(&get, TRAFFIC, |s| s.trim().parse::<u32>().map_err(|e| e.to_string())),
        cop_share: value(&get, COP_SHARE, Percent::from_str),
        traffic_lights: value(&get, TRAFFIC_LIGHTS, parse_bool),
        cop_health_bars: value(&get, COP_HEALTH_BARS, parse_bool),
        smoke_quality: value(&get, SMOKE_QUALITY, SmokeQuality::from_str),
        smoke_color_mode: value(&get, SMOKE_COLOR_MODE, super::SmokeColorMode::from_str),
        smoke_color: value(&get, SMOKE_COLOR, super::SmokeColor::from_str),
        skid_marks: value(&get, SKID_MARKS, parse_bool),
        collision_sparks: value(&get, COLLISION_SPARKS, parse_bool),
        spark_style: value(&get, SPARK_STYLE, super::SparkStyle::from_str),
        speed_trails: value(&get, SPEED_TRAILS, parse_bool),
        speed_trail_style: value(&get, SPEED_TRAIL_STYLE, super::SpeedTrailStyle::from_str),
        exhaust_flames: value(&get, EXHAUST_FLAMES, parse_bool),
        enhanced_exhaust: value(&get, "NFSMW_ENHANCED_EXHAUST", parse_bool),
        enhanced_event_rings: value(&get, "NFSMW_ENHANCED_EVENT_RINGS", parse_bool),
        race_checkpoints: None,
        gps_guidance: None,
        scene_depth_of_field: value(&get, "NFSMW_SCENE_DEPTH_OF_FIELD", parse_bool),
        enhanced_lamps: None,
        exhaust_style: None,
        enhanced_weather: None,
        backfire_style: None,
        spark_tuning: None,
        modern_blur: None,
        tail_trail_style: None,
        turn_signals: None,
        boot_to_menu: None,
        ug2_bonus: None,
        rider_gear: value(&get, "NFSMW_RIDER_GEAR", parse_bool),
        easy_wheelie: value(&get, "NFSMW_EASY_WHEELIE", parse_bool),
        air_control: value(&get, "NFSMW_AIR_CONTROL", parse_bool),
        live_dash: value(&get, "NFSMW_LIVE_DASH", parse_bool),
        rear_view_mirror: value(&get, REAR_VIEW_MIRROR, parse_bool),
        discord: value(&get, DISCORD, parse_bool),
        discord_time_played: value(&get, DISCORD_TIME_PLAYED, parse_bool),
        discord_join: value(&get, DISCORD_JOIN, parse_bool),
        mods: value(&get, MODS, super::mods::ModsMode::from_str),
        transmission: value(&get, TRANSMISSION, Transmission::from_str),
        camera_mode: value(&get, CAMERA_MODE, CameraMode::from_str),
        minimap: value(&get, MINIMAP, MinimapMode::from_str),
        free_roam_map_mode: value(&get, FREE_ROAM_MAP_MODE, MinimapMode::from_str),
        race_map_mode: value(&get, RACE_MAP_MODE, MinimapMode::from_str),
        hud_layout: value(&get, HUD_LAYOUT, HudLayout::from_str),
        ui_style: value(&get, UI_STYLE, UiStyle::from_str)
            .or_else(|| value(&get, RADIO_HUD, RadioHudStyle::from_str).map(UiStyle::from)),
        custom_hud_skin: value(&get, CUSTOM_HUD_SKIN, super::CustomHudSkin::from_str),
        speed_units: value(&get, SPEED_UNITS, SpeedUnits::from_str),
        riding_style_road: riding_style(&get, BikeClass::Road),
        riding_style_motard: riding_style(&get, BikeClass::Motard),
        riding_style_offroad: riding_style(&get, BikeClass::Offroad),
        brake_fingers: value(&get, BRAKE_FINGERS, super::BrakeFingers::from_str),
        clutch_fingers: value(&get, CLUTCH_FINGERS, super::ClutchFingers::from_str),
        bike_steering: value(&get, BIKE_STEERING, super::BikeSteering::from_str),
        language: value(&get, LANGUAGE, super::LanguageTag::from_str),
        world: value(&get, WORLD, super::world_id::WorldId::from_str),
        post_tonemap: value(&get, POST_TONEMAP, PostTonemap::from_str),
        post_bloom: value(&get, POST_BLOOM, PostBloom::from_str),
        visual_treatment: value(&get, "NFSMW_VISUAL_TREATMENT", super::VisualTreatment::from_str),
        post_aa: value(&get, POST_AA, PostAa::from_str),
        texture_filtering: value(&get, TEXTURE_FILTERING, super::TextureFiltering::from_str),
        reflections: value(&get, REFLECTIONS, super::ReflectionQuality::from_str),
        rain_droplet_scale: value(&get, "NFSMW_RAIN_DROPLET_SCALE", |s| s.parse::<f32>().map_err(|e| e.to_string())),
        road_reflections: value(&get, "NFSMW_ROAD_REFLECTIONS", super::RoadReflections::from_str),
        road_reflection_resolution: value(
            &get,
            "NFSMW_ROAD_REFLECTION_RESOLUTION",
            super::RoadReflectionResolution::from_str,
        ),
        reflection_cube_size: value(&get, REFLECTION_CUBE_SIZE, super::ReflectionSize::from_str),
        reflection_mirror_size: value(&get, REFLECTION_MIRROR_SIZE, super::ReflectionSize::from_str),
        reflection_pow2: value(&get, REFLECTION_POW2, parse_bool),
        mirror_tint: value(&get, MIRROR_TINT, super::MirrorTint::from_str),
        reflection_distance: value(
            &get,
            REFLECTION_DISTANCE,
            blackbox_gfx::reflection::distance::ReflectionDistance::from_str,
        ),
        reflection_lod: value(&get, REFLECTION_LOD, blackbox_gfx::reflection::lod::ReflectionLod::from_str),
        reflection_content: value(
            &get,
            REFLECTION_CONTENT,
            blackbox_gfx::reflection::content::ReflectionContent::from_str,
        ),
        vehicle_reflection_brightness: value(
            &get,
            VEHICLE_REFLECTION_BRIGHTNESS,
            blackbox_gfx::reflection::brightness::VehicleBrightness::from_str,
        ),
        shadows: value(&get, SHADOWS, super::ShadowQuality::from_str),
        ao: value(&get, AO, super::AoQuality::from_str),
        ao_intensity: value(&get, AO_INTENSITY, Percent::from_str),
        ao_compare: value(&get, AO_COMPARE, parse_bool),
        ao_depth_mips: value(&get, AO_DEPTH_MIPS, parse_bool),
        ao_method: value(&get, AO_METHOD, super::AoMethod::from_str),
        render_scale: value(&get, RENDER_SCALE, RenderScale::from_str),
        upscaler: value(&get, UPSCALER, UpscaleMode::from_str),
        upscale_sharpness: value(&get, UPSCALE_SHARPNESS, Percent::from_str),
        upscale_quality: value(&get, UPSCALE_QUALITY, UpscaleQuality::from_str),
        ray_tracing: value(&get, RAY_TRACING, RayTracingLevel::from_str),
        paddle_up: value(&get, PADDLE_UP, |s| s.trim().parse::<u32>().map_err(|e| e.to_string())),
        paddle_down: value(&get, PADDLE_DOWN, |s| s.trim().parse::<u32>().map_err(|e| e.to_string())),
        manual_clutch: value(&get, MANUAL_CLUTCH, parse_bool),
        h_shifter: value(&get, H_SHIFTER, parse_bool),
        motion_blur: value(&get, MOTION_BLUR, parse_bool),
        motion_blur_strength: value(&get, MOTION_BLUR_STRENGTH, |s| s.trim().parse::<f32>().map_err(|e| e.to_string())),
        grading_strength: value(&get, GRADING_STRENGTH, super::grading::parse_strength),
        hd_content: hd_content::from_env(&get),
        custom_fonts: custom_fonts::from_env(&get),
        fe_shadows: fe_shadows::from_env(&get),
        net: super::net::from_env(&get),
        xenon_effects: Default::default(), // config file only
        hud_options: Default::default(),   // config file and console only
    }
}

/// The riding style of a class of bike: its own variable, else the one for all of them.
fn riding_style(get: &impl Fn(&str) -> Option<String>, class: BikeClass) -> Option<super::RidingStyle> {
    value(get, class.env(), super::RidingStyle::from_str)
        .or_else(|| value(get, RIDING_STYLE, super::RidingStyle::from_str))
}

fn value<T>(get: &impl Fn(&str) -> Option<String>, name: &str, parse: impl Fn(&str) -> Result<T, String>) -> Option<T> {
    let text = get(name)?;
    match parse(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            log::warn!("ignoring {name}: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use blackbox_gfx::GraphicsApi;

    use super::*;

    fn layer(pairs: &[(&str, &str)]) -> Partial {
        let map: HashMap<_, _> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        read(|name| map.get(name).cloned())
    }

    #[test]
    fn reads_every_setting() {
        let p = layer(&[(BACKEND, "dx12"), (VSYNC, "off"), (MAX_FPS, "60"), (SHOW_METRICS, "advanced")]);
        assert_eq!(p.show_metrics, Some(ShowMetrics::Advanced));
        assert_eq!(p.backend, Some(GraphicsApi::Dx12));
        assert_eq!(p.vsync, Some(false));
        assert_eq!(p.max_fps, Some("60".parse::<MaxFps>().unwrap()));
    }

    #[test]
    fn reads_the_readout_level() {
        assert_eq!(layer(&[(SHOW_READOUT, "full")]).show_readout, Some(ShowReadout::Full));
        assert_eq!(layer(&[(SHOW_READOUT, "loud")]).show_readout, None);
    }

    #[test]
    fn reads_the_volumes() {
        let p = layer(&[(MASTER_VOLUME, "50"), (MUSIC_VOLUME, "20%"), (SFX_VOLUME, "loud")]);
        assert_eq!((p.master_volume, p.music_volume), (Some(Percent(50)), Some(Percent(20))));
        assert_eq!((p.sfx_volume, p.engine_volume), (None, None));
        assert_eq!(layer(&[(SPEECH_VOLUME, "35")]).speech_volume, Some(Percent(35)));
        assert_eq!(p.speech_volume, None);
    }

    #[test]
    fn reads_the_transmission() {
        assert_eq!(layer(&[(TRANSMISSION, "manual")]).transmission, Some(Transmission::Manual));
        assert_eq!(layer(&[(TRANSMISSION, "sport")]).transmission, None);
        let p = layer(&[(PADDLE_UP, "12"), (PADDLE_DOWN, "left")]);
        assert_eq!((p.paddle_up, p.paddle_down), (Some(12), None));
    }

    #[test]
    fn reads_the_wheel_switches() {
        let p = layer(&[(MANUAL_CLUTCH, "on"), (H_SHIFTER, "0")]);
        assert_eq!((p.manual_clutch, p.h_shifter), (Some(true), Some(false)));
        let bad = layer(&[(MANUAL_CLUTCH, "pedal")]);
        assert_eq!(bad.manual_clutch, None);
    }

    #[test]
    fn reads_the_skip_intro_switch() {
        assert_eq!(layer(&[(SKIP_INTRO, "on")]).skip_intro, Some(true));
        assert_eq!(layer(&[(SKIP_INTRO, "0")]).skip_intro, Some(false));
        assert_eq!(layer(&[(SKIP_INTRO, "later")]).skip_intro, None);
    }

    #[test]
    fn reads_the_minimap_mode() {
        assert_eq!(layer(&[(MINIMAP, "rotating")]).minimap, Some(MinimapMode::Rotating));
        assert_eq!(layer(&[(MINIMAP, "off")]).minimap, Some(MinimapMode::Off));
        assert_eq!(layer(&[(MINIMAP, "zoomed")]).minimap, None);
    }

    #[test]
    fn unset_and_invalid_values_stay_unset() {
        assert_eq!(layer(&[]), Partial::default());
        assert_eq!(layer(&[(BACKEND, "dx11"), (VSYNC, "maybe"), (MAX_FPS, "fast")]), Partial::default());
    }
}
