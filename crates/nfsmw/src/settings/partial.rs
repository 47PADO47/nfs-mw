//! One layer of settings: every field may be unset.

use blackbox_gfx::GraphicsApi;

use super::custom_fonts::CustomFontsLayer;
use super::hd_content::HdContentLayer;
use super::{
    CameraMode, CarShading, Deadzone, GraphicsPreset, HudLayout, MinimapMode, Monitor, PostAa, PostBloom, PostTonemap,
    RenderScale, RendererKind, Resolution, Sensitivity, SmokeQuality, SpeedUnits, Transmission, UiStyle, UiTheme,
    UpscaleMode, WindowMode,
};
use super::{RayTracingLevel, UpscaleQuality};
use crate::app::pacing::MaxFps;
use crate::devtools::{ShowMetrics, ShowReadout};

/// A volume setting in percent, 0 to 100.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Percent(pub u8);

impl Percent {
    /// As a linear amplitude, 0 to 1.
    pub fn amplitude(self) -> f32 {
        f32::from(self.0) / 100.0
    }
}

impl std::str::FromStr for Percent {
    type Err = String;

    /// `70`, `70%` or `0.7`.
    fn from_str(s: &str) -> Result<Self, String> {
        let text = s.trim().trim_end_matches('%');
        let value: f32 = text.parse().map_err(|_| format!("expected a volume from 0 to 100, got {s:?}"))?;
        let percent = if text.contains('.') && value <= 1.0 { value * 100.0 } else { value };
        if !(0.0..=100.0).contains(&percent) {
            return Err(format!("a volume is 0 to 100, got {s:?}"));
        }
        Ok(Percent(percent.round() as u8))
    }
}

impl std::fmt::Display for Percent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The settings one source (command line, environment, config file) sets. Unset fields fall
/// through to the next layer.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Partial {
    pub traffic_policy: Option<super::TrafficPolicy>,
    pub pursuit_options: Option<super::PursuitOptions>,
    pub game_moments: Option<super::game_moments::GameMoments>,
    pub player_rows: Option<super::player_rows::PlayerRows>,
    pub detail: Option<super::DetailSettings>,
    pub appearance: Option<super::Appearance>,
    pub deadzone_mode: Option<super::DeadzoneMode>,
    pub steering_deadzone: Option<Deadzone>,
    pub camera_deadzone: Option<Deadzone>,
    pub trigger_deadzone: Option<Deadzone>,
    pub steering_sensitivity: Option<Sensitivity>,
    pub camera_sensitivity: Option<Sensitivity>,
    pub mouse_sensitivity: Option<Sensitivity>,
    pub invert_camera_y: Option<bool>,
    pub backend: Option<GraphicsApi>,
    pub renderer: Option<RendererKind>,
    pub reflex: Option<super::ReflexMode>,
    pub frame_generation: Option<super::FrameGeneration>,
    pub vsync: Option<bool>,
    pub max_fps: Option<MaxFps>,
    pub frame_latency: Option<u32>,
    pub present_mode: Option<super::PresentMode>,
    pub show_metrics: Option<ShowMetrics>,
    pub window_mode: Option<WindowMode>,
    pub monitor: Option<Monitor>,
    pub resolution: Option<Resolution>,
    pub show_readout: Option<ShowReadout>,
    pub master_volume: Option<Percent>,
    pub music_volume: Option<Percent>,
    pub menu_music_volume: Option<Percent>,
    pub game_music_volume: Option<Percent>,
    pub sfx_volume: Option<Percent>,
    pub engine_volume: Option<Percent>,
    pub speech_volume: Option<Percent>,
    pub audio_output: Option<super::AudioOutput>,
    pub hud: Option<bool>,
    pub tire_smoke: Option<bool>,
    pub radio: Option<bool>,
    pub interactive_music: Option<bool>,
    pub movie_surround: Option<bool>,
    pub skip_intro: Option<bool>,
    pub graphics_preset: Option<GraphicsPreset>,
    pub car_shading: Option<CarShading>,
    pub traffic: Option<u32>,
    pub cop_share: Option<Percent>,
    pub always_rain: Option<bool>,
    pub rain_amount: Option<Percent>,
    /// `GameSpeed`: the multiplier of the physics clock (1 is the original speed).
    pub game_speed: Option<f32>,
    pub physics_rate_hz: Option<u32>,
    /// `WorldAnimationSpeed`: the multiplier of the world animation clock (1 is the original rate).
    pub animation_speed: Option<f32>,
    pub car_scale: Option<f32>,
    /// `NoRevLimiter`: lift the engine's rev limiter.
    pub no_rev_limiter: Option<bool>,
    /// `ShowHUDOnLookBack`: keep the HUD up while looking back.
    pub show_hud_on_look_back: Option<bool>,
    pub traffic_lights: Option<bool>,
    pub cop_health_bars: Option<bool>,
    pub smoke_quality: Option<SmokeQuality>,
    pub smoke_color_mode: Option<super::SmokeColorMode>,
    pub smoke_color: Option<super::SmokeColor>,
    pub skid_marks: Option<bool>,
    pub collision_sparks: Option<bool>,
    pub spark_style: Option<super::SparkStyle>,
    pub speed_trails: Option<bool>,
    pub speed_trail_style: Option<super::SpeedTrailStyle>,
    pub exhaust_flames: Option<bool>,
    pub enhanced_exhaust: Option<bool>,
    pub enhanced_event_rings: Option<bool>,
    pub race_checkpoints: Option<bool>,
    pub gps_guidance: Option<super::GpsGuidance>,
    /// Use the authored camera focus range during in-engine scenes.
    pub scene_depth_of_field: Option<bool>,
    pub enhanced_lamps: Option<bool>,
    pub exhaust_style: Option<super::ExhaustStyle>,
    pub enhanced_weather: Option<super::EnhancedWeather>,
    pub backfire_style: Option<super::BackfireStyle>,
    pub modern_blur: Option<super::ModernBlur>,
    pub spark_tuning: Option<super::SparkTuning>,
    pub tail_trail_style: Option<super::TailTrailStyle>,
    /// Traffic cars signal their turns and lane changes (`[Gameplay] ShowTurnSignals`); off by default.
    pub turn_signals: Option<bool>,
    pub boot_to_menu: Option<bool>,
    /// Pay the Underground 2 bonus without a save of that game; off by default.
    pub ug2_bonus: Option<bool>,
    /// Dress the rider of a bike in the gear the player picked (`rider_gear`); on by default.
    pub rider_gear: Option<bool>,
    /// The throttle alone lifts and holds a bike's wheelie (`easy_wheelie`); on by default.
    pub easy_wheelie: Option<bool>,
    /// Steer a vehicle in the air (`air_control`); off by default.
    pub air_control: Option<bool>,
    /// The live screen of a bike's instrument cluster (`live_dash`); on by default.
    pub live_dash: Option<bool>,
    pub rear_view_mirror: Option<bool>,
    pub discord: Option<bool>,
    pub discord_time_played: Option<bool>,
    pub discord_join: Option<bool>,
    /// Which mods may load (`mods`).
    pub mods: Option<super::mods::ModsMode>,
    pub transmission: Option<Transmission>,
    pub camera_mode: Option<CameraMode>,
    pub minimap: Option<MinimapMode>,
    pub free_roam_map_mode: Option<MinimapMode>,
    pub race_map_mode: Option<MinimapMode>,
    pub hud_layout: Option<HudLayout>,
    /// The Custom HUD's options (`[custom_hud]`).
    pub hud_options: super::hud::HudLayer,
    /// The UI theme (`ui_style`). The legacy `radio_hud` key is mapped onto it by the reader of each layer.
    pub ui_style: Option<UiStyle>,
    /// Whether the CustomHUD plugin's gauge skin is drawn (`custom_hud_skin`).
    pub custom_hud_skin: Option<super::CustomHudSkin>,
    /// The HUD's speed unit (`speed_units`).
    pub speed_units: Option<SpeedUnits>,
    /// How the rider of a bike of each class leans into a corner (`riding_style_road`, `riding_style_motard`, `riding_style_offroad`;
    /// the older `riding_style` key is read as all three).
    pub riding_style_road: Option<super::RidingStyle>,
    pub riding_style_motard: Option<super::RidingStyle>,
    pub riding_style_offroad: Option<super::RidingStyle>,
    /// The fingers on a bike's brake and clutch levers (`brake_fingers`, `clutch_fingers`).
    pub brake_fingers: Option<super::BrakeFingers>,
    pub clutch_fingers: Option<super::ClutchFingers>,
    /// How a bike turns (`bike_steering`).
    pub bike_steering: Option<super::BikeSteering>,
    /// The language tag (`language`).
    pub language: Option<super::LanguageTag>,
    /// The second world to play (`world`).
    pub world: Option<super::world_id::WorldId>,
    /// The palette of the token-driven HUD (`ui_theme`).
    pub ui_theme: Option<UiTheme>,
    pub post_tonemap: Option<PostTonemap>,
    pub post_bloom: Option<PostBloom>,
    pub post_aa: Option<PostAa>,
    pub texture_filtering: Option<super::TextureFiltering>,
    pub rain_droplet_scale: Option<f32>,
    pub road_reflections: Option<super::RoadReflections>,
    pub road_reflection_resolution: Option<super::RoadReflectionResolution>,
    pub visual_treatment: Option<super::VisualTreatment>,
    pub reflections: Option<super::ReflectionQuality>,
    pub reflection_cube_size: Option<super::ReflectionSize>,
    pub reflection_mirror_size: Option<super::ReflectionSize>,
    pub reflection_pow2: Option<bool>,
    pub mirror_tint: Option<super::MirrorTint>,
    /// How far the reflection captures reach (`reflection_distance`).
    pub reflection_distance: Option<blackbox_gfx::reflection::distance::ReflectionDistance>,
    /// The car cube's scenery detail: its own face or the main view's (`reflection_lod`).
    pub reflection_lod: Option<blackbox_gfx::reflection::lod::ReflectionLod>,
    /// What the car cube adds to the scenery (`reflection_content`).
    pub reflection_content: Option<blackbox_gfx::reflection::content::ReflectionContent>,
    /// The vehicles' environment reflection brightness, a factor (`vehicle_reflection_brightness`).
    pub vehicle_reflection_brightness: Option<blackbox_gfx::reflection::brightness::VehicleBrightness>,
    pub shadows: Option<super::ShadowQuality>,
    pub ao: Option<super::AoQuality>,
    pub ao_intensity: Option<Percent>,
    pub ao_compare: Option<bool>,
    pub ao_depth_mips: Option<bool>,
    pub ao_method: Option<super::AoMethod>,
    pub render_scale: Option<RenderScale>,
    pub upscaler: Option<UpscaleMode>,
    pub upscale_sharpness: Option<Percent>,
    pub upscale_quality: Option<UpscaleQuality>,
    pub ray_tracing: Option<RayTracingLevel>,
    pub paddle_up: Option<u32>,
    /// `[Hotkeys] Headlights` of the Extra Options file: a Windows virtual-key code for the headlights.
    pub headlights_key: Option<u32>,
    pub paddle_down: Option<u32>,
    pub manual_clutch: Option<bool>,
    pub h_shifter: Option<bool>,
    /// The high-speed radial blur on or off (`motion_blur`).
    pub motion_blur: Option<bool>,
    /// The radial blur's strength multiplier, 0 to 2 (`motion_blur_strength`).
    pub motion_blur_strength: Option<f32>,
    /// The colour grading strength, 0 to 1 (`grading_strength`).
    pub grading_strength: Option<f32>,
    /// The HD content options (`[hd_content]`).
    pub hd_content: HdContentLayer,
    /// The custom fonts (`[custom_fonts]`).
    pub custom_fonts: CustomFontsLayer,
    /// The front-end shadows (`fe_shadows*`).
    pub fe_shadows: super::fe_shadows::FeShadowsLayer,
    /// The LAN play settings (`net_*`).
    pub net: super::net::NetLayer,
    /// The restored sparks and the speed trail (`[xenon_effects]`).
    pub xenon_effects: super::xenon_effects::XenonEffectsLayer,
}

impl Partial {
    /// This layer, with `lower` filling the fields it leaves unset.
    pub fn or(self, lower: Partial) -> Partial {
        Partial {
            traffic_policy: self.traffic_policy.or(lower.traffic_policy),
            pursuit_options: self.pursuit_options.or(lower.pursuit_options),
            game_moments: self.game_moments.or(lower.game_moments),
            player_rows: self.player_rows.or(lower.player_rows),
            detail: self.detail.or(lower.detail),
            appearance: self.appearance.or(lower.appearance),
            deadzone_mode: self.deadzone_mode.or(lower.deadzone_mode),
            steering_deadzone: self.steering_deadzone.or(lower.steering_deadzone),
            camera_deadzone: self.camera_deadzone.or(lower.camera_deadzone),
            trigger_deadzone: self.trigger_deadzone.or(lower.trigger_deadzone),
            steering_sensitivity: self.steering_sensitivity.or(lower.steering_sensitivity),
            camera_sensitivity: self.camera_sensitivity.or(lower.camera_sensitivity),
            mouse_sensitivity: self.mouse_sensitivity.or(lower.mouse_sensitivity),
            invert_camera_y: self.invert_camera_y.or(lower.invert_camera_y),
            backend: self.backend.or(lower.backend),
            renderer: self.renderer.or(lower.renderer),
            reflex: self.reflex.or(lower.reflex),
            frame_generation: self.frame_generation.or(lower.frame_generation),
            vsync: self.vsync.or(lower.vsync),
            max_fps: self.max_fps.or(lower.max_fps),
            frame_latency: self.frame_latency.or(lower.frame_latency),
            present_mode: self.present_mode.or(lower.present_mode),
            show_metrics: self.show_metrics.or(lower.show_metrics),
            window_mode: self.window_mode.or(lower.window_mode),
            monitor: self.monitor.or(lower.monitor),
            resolution: self.resolution.or(lower.resolution),
            show_readout: self.show_readout.or(lower.show_readout),
            master_volume: self.master_volume.or(lower.master_volume),
            music_volume: self.music_volume.or(lower.music_volume),
            menu_music_volume: self.menu_music_volume.or(self.music_volume).or(lower.menu_music_volume),
            game_music_volume: self.game_music_volume.or(self.music_volume).or(lower.game_music_volume),
            sfx_volume: self.sfx_volume.or(lower.sfx_volume),
            engine_volume: self.engine_volume.or(lower.engine_volume),
            audio_output: self.audio_output.or(lower.audio_output),
            speech_volume: self.speech_volume.or(lower.speech_volume),
            hud: self.hud.or(lower.hud),
            tire_smoke: self.tire_smoke.or(lower.tire_smoke),
            radio: self.radio.or(lower.radio),
            interactive_music: self.interactive_music.or(lower.interactive_music),
            movie_surround: self.movie_surround.or(lower.movie_surround),
            skip_intro: self.skip_intro.or(lower.skip_intro),
            graphics_preset: self.graphics_preset.or(lower.graphics_preset),
            car_shading: self.car_shading.or(lower.car_shading),
            traffic: self.traffic.or(lower.traffic),
            cop_share: self.cop_share.or(lower.cop_share),
            always_rain: self.always_rain.or(lower.always_rain),
            rain_amount: self.rain_amount.or(lower.rain_amount),
            game_speed: self.game_speed.or(lower.game_speed),
            physics_rate_hz: self.physics_rate_hz.or(lower.physics_rate_hz),
            animation_speed: self.animation_speed.or(lower.animation_speed),
            car_scale: self.car_scale.or(lower.car_scale),
            no_rev_limiter: self.no_rev_limiter.or(lower.no_rev_limiter),
            show_hud_on_look_back: self.show_hud_on_look_back.or(lower.show_hud_on_look_back),
            traffic_lights: self.traffic_lights.or(lower.traffic_lights),
            cop_health_bars: self.cop_health_bars.or(lower.cop_health_bars),
            smoke_quality: self.smoke_quality.or(lower.smoke_quality),
            smoke_color_mode: self.smoke_color_mode.or(lower.smoke_color_mode),
            smoke_color: self.smoke_color.or(lower.smoke_color),
            skid_marks: self.skid_marks.or(lower.skid_marks),
            collision_sparks: self.collision_sparks.or(lower.collision_sparks),
            spark_style: self.spark_style.or(lower.spark_style),
            speed_trails: self.speed_trails.or(lower.speed_trails),
            speed_trail_style: self.speed_trail_style.or(lower.speed_trail_style),
            exhaust_flames: self.exhaust_flames.or(lower.exhaust_flames),
            enhanced_exhaust: self.enhanced_exhaust.or(lower.enhanced_exhaust),
            enhanced_event_rings: self.enhanced_event_rings.or(lower.enhanced_event_rings),
            race_checkpoints: self.race_checkpoints.or(lower.race_checkpoints),
            gps_guidance: self.gps_guidance.or(lower.gps_guidance),
            scene_depth_of_field: self.scene_depth_of_field.or(lower.scene_depth_of_field),
            enhanced_lamps: self.enhanced_lamps.or(lower.enhanced_lamps),
            exhaust_style: self.exhaust_style.or(lower.exhaust_style),
            enhanced_weather: self.enhanced_weather.or(lower.enhanced_weather),
            backfire_style: self.backfire_style.or(lower.backfire_style),
            modern_blur: self.modern_blur.or(lower.modern_blur),
            spark_tuning: self.spark_tuning.or(lower.spark_tuning),
            tail_trail_style: self.tail_trail_style.or(lower.tail_trail_style),
            turn_signals: self.turn_signals.or(lower.turn_signals),
            boot_to_menu: self.boot_to_menu.or(lower.boot_to_menu),
            ug2_bonus: self.ug2_bonus.or(lower.ug2_bonus),
            rider_gear: self.rider_gear.or(lower.rider_gear),
            easy_wheelie: self.easy_wheelie.or(lower.easy_wheelie),
            air_control: self.air_control.or(lower.air_control),
            live_dash: self.live_dash.or(lower.live_dash),
            rear_view_mirror: self.rear_view_mirror.or(lower.rear_view_mirror),
            discord: self.discord.or(lower.discord),
            discord_time_played: self.discord_time_played.or(lower.discord_time_played),
            discord_join: self.discord_join.or(lower.discord_join),
            mods: self.mods.or(lower.mods),
            transmission: self.transmission.or(lower.transmission),
            camera_mode: self.camera_mode.or(lower.camera_mode),
            minimap: self.minimap.or(lower.minimap),
            free_roam_map_mode: self.free_roam_map_mode.or(self.minimap).or(lower.free_roam_map_mode),
            race_map_mode: self.race_map_mode.or(self.minimap).or(lower.race_map_mode),
            hud_layout: self.hud_layout.or(lower.hud_layout),
            hud_options: self.hud_options.or(lower.hud_options),
            ui_style: self.ui_style.or(lower.ui_style),
            custom_hud_skin: self.custom_hud_skin.or(lower.custom_hud_skin),
            speed_units: self.speed_units.or(lower.speed_units),
            riding_style_road: self.riding_style_road.or(lower.riding_style_road),
            riding_style_motard: self.riding_style_motard.or(lower.riding_style_motard),
            riding_style_offroad: self.riding_style_offroad.or(lower.riding_style_offroad),
            brake_fingers: self.brake_fingers.or(lower.brake_fingers),
            clutch_fingers: self.clutch_fingers.or(lower.clutch_fingers),
            bike_steering: self.bike_steering.or(lower.bike_steering),
            language: self.language.or(lower.language),
            world: self.world.or(lower.world),
            ui_theme: self.ui_theme.or(lower.ui_theme),
            post_tonemap: self.post_tonemap.or(lower.post_tonemap),
            post_bloom: self.post_bloom.or(lower.post_bloom),
            post_aa: self.post_aa.or(lower.post_aa),
            texture_filtering: self.texture_filtering.or(lower.texture_filtering),
            rain_droplet_scale: self.rain_droplet_scale.or(lower.rain_droplet_scale),
            road_reflections: self.road_reflections.or(lower.road_reflections),
            road_reflection_resolution: self.road_reflection_resolution.or(lower.road_reflection_resolution),
            visual_treatment: self.visual_treatment.or(lower.visual_treatment),
            reflections: self.reflections.or(lower.reflections),
            reflection_cube_size: self.reflection_cube_size.or(lower.reflection_cube_size),
            reflection_mirror_size: self.reflection_mirror_size.or(lower.reflection_mirror_size),
            reflection_pow2: self.reflection_pow2.or(lower.reflection_pow2),
            mirror_tint: self.mirror_tint.or(lower.mirror_tint),
            reflection_distance: self.reflection_distance.or(lower.reflection_distance),
            reflection_lod: self.reflection_lod.or(lower.reflection_lod),
            reflection_content: self.reflection_content.or(lower.reflection_content),
            vehicle_reflection_brightness: self.vehicle_reflection_brightness.or(lower.vehicle_reflection_brightness),
            shadows: self.shadows.or(lower.shadows),
            ao: self.ao.or(lower.ao),
            ao_intensity: self.ao_intensity.or(lower.ao_intensity),
            ao_compare: self.ao_compare.or(lower.ao_compare),
            ao_depth_mips: self.ao_depth_mips.or(lower.ao_depth_mips),
            ao_method: self.ao_method.or(lower.ao_method),
            render_scale: self.render_scale.or(lower.render_scale),
            upscaler: self.upscaler.or(lower.upscaler),
            upscale_sharpness: self.upscale_sharpness.or(lower.upscale_sharpness),
            upscale_quality: self.upscale_quality.or(lower.upscale_quality),
            ray_tracing: self.ray_tracing.or(lower.ray_tracing),
            paddle_up: self.paddle_up.or(lower.paddle_up),
            headlights_key: self.headlights_key.or(lower.headlights_key),
            paddle_down: self.paddle_down.or(lower.paddle_down),
            manual_clutch: self.manual_clutch.or(lower.manual_clutch),
            h_shifter: self.h_shifter.or(lower.h_shifter),
            motion_blur: self.motion_blur.or(lower.motion_blur),
            motion_blur_strength: self.motion_blur_strength.or(lower.motion_blur_strength),
            grading_strength: self.grading_strength.or(lower.grading_strength),
            hd_content: self.hd_content.or(lower.hd_content),
            custom_fonts: self.custom_fonts.or(lower.custom_fonts),
            fe_shadows: self.fe_shadows.or(lower.fe_shadows),
            net: self.net.or(lower.net),
            xenon_effects: self.xenon_effects.or(lower.xenon_effects),
        }
    }
}

/// Parse a boolean written as `1/0`, `true/false`, `on/off` or `yes/no`.
pub fn parse_bool(s: &str) -> Result<bool, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => Ok(true),
        "0" | "false" | "off" | "no" => Ok(false),
        _ => Err(format!("expected on or off, got {s:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper_layer_wins_and_gaps_fall_through() {
        let cli = Partial { backend: Some(GraphicsApi::Gl), ..Partial::default() };
        let file = Partial { backend: Some(GraphicsApi::Vulkan), vsync: Some(false), ..Partial::default() };
        let merged = cli.or(file);
        assert_eq!(merged.backend, Some(GraphicsApi::Gl));
        assert_eq!(merged.vsync, Some(false));
        assert_eq!(merged.max_fps, None);
    }

    #[test]
    fn volumes_read_percent_or_fraction() {
        assert_eq!("70".parse(), Ok(Percent(70)));
        assert_eq!("70%".parse(), Ok(Percent(70)));
        assert_eq!("0.5".parse(), Ok(Percent(50)));
        assert_eq!("1".parse(), Ok(Percent(1)));
        assert!("101".parse::<Percent>().is_err());
        assert!("loud".parse::<Percent>().is_err());
    }

    #[test]
    fn booleans() {
        assert_eq!(parse_bool("On"), Ok(true));
        assert_eq!(parse_bool("0"), Ok(false));
        assert!(parse_bool("maybe").is_err());
    }
}
