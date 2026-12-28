//! Settings, layered: command line > environment > per-user config file > defaults.
//!
//! Each source produces a [`Partial`]; [`Settings::load`] merges them. The settings menu and the console write the file layer.

#[macro_use]
mod names;

mod audio_output;
pub use audio_output::AudioOutput;
pub mod appearance;
pub use appearance::{Appearance, Quality as GraphicsQuality, VisualStyle};
pub mod availability;
pub mod bartender;
mod camera_mode;
mod car_shading;
#[cfg(test)]
mod car_shading_tests;
mod career_layer;
mod controls;
#[cfg(test)]
mod controls_tests;
pub mod custom_fonts;
pub mod custom_music;
mod defaults;
pub use defaults::*;
pub mod detail;
#[cfg(test)]
mod discord_tests;
pub mod eatrax;
mod effective;
mod enhanced_weather;
mod exhaust_style;
mod street_flame;
pub use enhanced_weather::{EnhancedWeather, RainStyle};
mod day_time;
mod weather_mode;
pub use day_time::DayTime;
pub use exhaust_style::{ExhaustStyle, FlameKind};
pub use street_flame::StreetFlame;
pub use weather_mode::WeatherMode;
mod backfire_style;
pub use backfire_style::BackfireStyle;
mod spark_tuning;
mod tail_trail_style;
pub use spark_tuning::SparkTuning;
pub use tail_trail_style::{TailPreview, TailTrailStyle, TrailPreset, TrailShape};
mod env;
#[cfg(test)]
mod exhaust_flames_tests;
pub(crate) mod extra_options;
pub mod fairbusts;
pub mod fe_shadows;
#[cfg(test)]
mod fe_shadows_tests;
pub(crate) mod file;
#[cfg(test)]
mod filtering_tests;
pub use detail::{CarGeometry, DetailSettings, WorldDetail};
mod graphics;
mod latency;
pub use latency::{FrameGeneration, PresentMode, ReflexMode, Swapchain, parse_frame_latency};
pub mod grading;
mod graphics_preset;
#[cfg(test)]
mod graphics_preset_tests;
#[cfg(test)]
mod graphics_tests;
pub mod hd_content;
pub mod helicopter;
pub mod helicopter_lists;
mod navigation;
pub use navigation::GpsGuidance;
pub mod hud;
mod hud_layout;
#[cfg(test)]
mod hud_layout_tests;
mod language;
pub mod levels;
mod load;
pub mod look;
mod minimap;
mod old_bloom;
pub use nfsmw_config::settings::mods;
pub mod modern_blur;
pub mod mods_load;
pub mod motion_blur;
#[cfg(test)]
mod motion_blur_tests;
pub mod net;
mod partial;
pub mod physics_rate;
pub(crate) mod world_id;
pub use physics_rate::{DEFAULT_PHYSICS_RATE_HZ, parse_physics_rate};
pub mod game_moments;
pub mod player_rows;
pub mod pursuit_options;
pub use pursuit_options::PursuitOptions;
mod post;
#[cfg(test)]
mod post_tests;
mod radio_hud;
mod ray_tracing;
#[cfg(test)]
mod ray_tracing_tests;
#[cfg(test)]
mod rear_view_mirror_tests;
pub mod reflection_extra;
pub mod reflection_res;
#[cfg(test)]
mod reflection_res_tests;
mod renderer;
mod road_reflections;
pub use road_reflections::{RoadReflectionResolution, RoadReflections};
mod bike_steering;
mod fingers;
#[cfg(test)]
mod renderer_tests;
mod rider_write;
mod riding_style;
mod smoke_color;
#[cfg(test)]
mod smoke_color_tests;
mod smoke_quality;
#[cfg(test)]
mod smoke_quality_tests;
mod spark_style;
mod speed_trail_style;
mod speed_units;
pub mod speedbreaker;
#[cfg(test)]
mod speedbreaker_tests;
#[cfg(test)]
pub(crate) mod test_caps;
#[cfg(test)]
mod tire_tests;
pub mod traffic_policy;
pub use traffic_policy::{PopulationPreset, TrafficPolicy, TrafficPreset};
mod auto_upscale;
mod custom_hud_skin;
#[cfg(test)]
mod traffic_compat;
mod traffic_settings;
mod transmission;
#[cfg(test)]
mod treatment_tests;
mod ui_style;
#[cfg(test)]
mod ui_style_tests;
mod ui_theme;
mod upscale;
mod upscale_quality;
#[cfg(test)]
mod upscale_quality_tests;
#[cfg(test)]
mod upscale_tests;
#[cfg(test)]
mod vehicle_effects_tests;
mod wheel;
pub mod xenon_effects;
pub use xenon_effects::XenonEffects;
mod window;
pub(crate) mod write;
pub use auto_upscale::{output as picture_size, settle as settle_upscaling, tell as tell_launcher};
pub use bike_steering::BikeSteering;
use blackbox_gfx::GraphicsApi;
pub use blackbox_gfx::reflection::{MirrorTint, ReflectionSize};
pub use blackbox_gfx::{AoMethod, AoQuality, ReflectionQuality, ShadowQuality, TextureFiltering};
pub use camera_mode::{CameraMode, ViewKey};
pub use car_shading::CarShading;
pub use career_layer::{CareerLayer, units_in_use};
pub use controls::{Controls, Deadzone, DeadzoneMode, Sensitivity};
pub use custom_hud_skin::CustomHudSkin;
pub use custom_music::{CustomContext, CustomMode, CustomMusic, Sources as CustomSources};
pub use fingers::{BrakeFingers, ClutchFingers};
pub use graphics_preset::GraphicsPreset;
pub use hud_layout::HudLayout;
pub use language::LanguageTag;
pub use minimap::{MinimapContext, MinimapMode};
pub use modern_blur::{BlurStyle, ModernBlur};
pub use motion_blur::MotionBlur;
pub use partial::{Partial, Percent, parse_bool};
pub use post::{PostAa, PostTonemap, VisualTreatment, post_effects};
pub use radio_hud::RadioHudStyle;
pub use ray_tracing::RayTracingLevel;
pub use renderer::RendererKind;
pub use riding_style::{BikeClass, RidingStyle};
pub use smoke_color::{PALETTE as SMOKE_PALETTE, SmokeColor, SmokeColorMode, SmokeTint};
pub use smoke_quality::SmokeQuality;
pub use spark_style::SparkStyle;
pub use speed_trail_style::SpeedTrailStyle;
pub use speed_units::SpeedUnits;
pub use speedbreaker::SpeedbreakerTuning;
pub use traffic_settings::TrafficSettings;
pub use transmission::Transmission;
pub use ui_style::UiStyle;
pub use ui_theme::UiTheme;
pub use upscale::{RenderScale, UpscaleMode};
pub use upscale_quality::UpscaleQuality;
pub use wheel::WheelOptions;
pub use window::{Monitor, Resolution, WindowMode};
pub use write::write as write_file;

use crate::app::pacing::MaxFps;
use crate::devtools::{ShowMetrics, ShowReadout};

/// The resolved settings.
#[derive(bevy_ecs::resource::Resource, Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub traffic_policy: TrafficPolicy,
    pub pursuit_options: PursuitOptions,
    pub game_moments: game_moments::GameMoments,
    /// The original's HUD and damage switches (`[player_options]`).
    pub player_rows: player_rows::PlayerRows,
    pub detail: DetailSettings,
    pub appearance: Appearance,
    pub controls: Controls,
    pub backend: GraphicsApi,
    /// Who draws: the native `blackbox` renderer (default) or `bevy`; applies after a restart.
    pub renderer: RendererKind,
    pub reflex: ReflexMode,
    pub frame_generation: FrameGeneration,
    pub vsync: bool,
    pub max_fps: MaxFps,
    pub swapchain: Swapchain,
    pub show_metrics: ShowMetrics,
    pub window_mode: WindowMode,
    pub monitor: Monitor,
    pub resolution: Resolution,
    /// How much of the scene's debug readout is drawn next to the original HUD.
    pub show_readout: ShowReadout,
    pub master_volume: Percent,
    pub music_volume: Percent,
    pub menu_music_volume: Percent,
    pub game_music_volume: Percent,
    pub sfx_volume: Percent,
    pub engine_volume: Percent,
    /// The police dispatch's radio lines.
    pub speech_volume: Percent,
    pub audio_output: AudioOutput,
    /// The Speedbreaker tunables from `NFSMWSpeedFixerSettings.ini` next to the config file. Not a [`Partial`] layer.
    pub speedbreaker: SpeedbreakerTuning,
    /// Draw the in-game HUD while driving (the free camera never shows it).
    pub hud: bool,
    /// Draw smoke from the driven car's loaded tire contacts.
    pub tire_smoke: bool,
    /// Play the radio while driving (the `radio` console command still works when it is off).
    pub radio: bool,
    /// The pursuit music takes the songs' place during a chase (the original's Interactive Music).
    pub interactive_music: bool,
    /// Use the imported 5.1 movie mix on compatible speaker outputs.
    pub movie_surround: bool,
    /// Start at the main menu instead of the boot movies and the title screen (the `--skip-boot` flag).
    pub skip_intro: bool,
    /// The preset the settings it covers still match, else `Custom` (see [`GraphicsPreset`]).
    pub graphics_preset: GraphicsPreset,
    /// How cars are shaded: glossy (default) or the single-light shading of everything else.
    pub car_shading: CarShading,
    /// Active vehicle budget, including player, police and trailers (0 stops new traffic).
    pub traffic: u32,
    /// Of those cars, the share that are patrol cops, in percent.
    pub cop_share: Percent,
    /// Whether the traffic obeys traffic lights at junctions (a rewrite extension: the original has none).
    pub traffic_lights: bool,
    /// A health bar above each cop car that chases the player (a rewrite extension; off by default).
    pub cop_health_bars: bool,
    /// Rain on every track (Extra Options `AlwaysRain`).
    pub always_rain: bool,
    /// The rain amount, 0 to 100 percent of the original.
    pub rain_amount: Percent,
    /// The physics clock multiplier, 0.1 to 4 (Extra Options `GameSpeed`).
    pub game_speed: f32,
    pub physics_rate_hz: u32,
    /// The world animation rate, 0.1 to 4 (Extra Options `WorldAnimationSpeed`).
    pub animation_speed: f32,
    /// The player car's model scale, 0.25 to 4 (Extra Options `CarScale`).
    pub car_scale: f32,
    /// The HUD stays up while looking back (Extra Options `ShowHUDOnLookBack`).
    pub show_hud_on_look_back: bool,
    /// Lift the engine's rev limiter (Extra Options `NoRevLimiter`).
    pub no_rev_limiter: bool,
    /// Optional smoke presentation quality; standard retains the default cost and look.
    pub smoke_quality: SmokeQuality,
    /// How the tire smoke is coloured (`Off`: white, as the game draws it) and with what.
    pub smoke_color_mode: SmokeColorMode,
    pub smoke_color: SmokeColor,
    /// Draw bounded, ground-following tire marks.
    pub skid_marks: bool,
    /// Collision particles, using the selected spark style.
    pub collision_sparks: bool,
    pub spark_style: SparkStyle,
    /// Experimental high-speed effect: on or off, and which effect (`speed_trail_style`).
    pub speed_trails: bool,
    pub speed_trail_style: SpeedTrailStyle,
    /// Flames at the tail pipes: gear-change blow-off and lift-off backfire. Nothing is loaded when off.
    pub exhaust_flames: bool,
    pub enhanced_exhaust: bool,
    /// Draw the activity marker rings as glowing shells instead of the original textured bands (blackbox only).
    pub enhanced_event_rings: bool,
    /// Show the next race gate on the map.
    pub race_checkpoints: bool,
    pub gps_guidance: GpsGuidance,
    /// Use the authored camera focus range during in-engine scenes.
    pub scene_depth_of_field: bool,
    /// Enhanced lamp surfaces and marker glow in custom car shading.
    pub enhanced_lamps: bool,
    pub exhaust_style: ExhaustStyle,
    pub enhanced_weather: EnhancedWeather,
    pub backfire_style: BackfireStyle,
    pub spark_tuning: SparkTuning,
    pub tail_trail_style: TailTrailStyle,
    /// Show turn signals on cars while steering (a rewrite extension, off by default).
    pub turn_signals: bool,
    pub boot_to_menu: bool,
    /// Pay the Underground 2 bonus to a career without a save of that game (`career/ug2_bonus.rs`), off by default.
    pub ug2_bonus: bool,
    /// Dress the rider of a bike in the gear the player picked and offer the gear in the garage (a mod's catalogue, `docs/specs/ride6-rider-gear.md`).
    pub rider_gear: bool,
    /// The throttle alone lifts and holds a bike's wheelie (a game-specific assist, `docs/specs/ride6-wheelie-throttle.md`); off is the reference's behaviour.
    pub easy_wheelie: bool,
    /// A vehicle with no wheel on the ground can be steered in the air with the stick or the keys (pitch and roll), Q and E or the other stick
    /// (spin) and the mouse, as in the open-world games of the genre (`docs/specs/air-control.md`); off by default, for the player's vehicle only.
    pub air_control: bool,
    /// The instrument cluster of a bike shows its speed, gear and revs live (`docs/modding/ride6-bike-dash.md`); off keeps the picture of the bike at rest.
    pub live_dash: bool,
    /// The rear-view mirror in the HUD (the rear view captured from the car, with the radar under it).
    pub rear_view_mirror: bool,
    /// Show the game in Discord Rich Presence (the local Discord client; silently skipped when it is not running).
    pub discord: bool,
    /// Show the elapsed play time in Discord Rich Presence (needs `discord`).
    pub discord_time_played: bool,
    /// Let Discord friends join a LAN game you are in from your presence (needs `discord`).
    pub discord_join: bool,
    /// Who changes gear: the box (default) or the player.
    pub transmission: Transmission,
    pub camera_mode: CameraMode,
    /// How the HUD's minimap is shown: fixed (default), rotating or off.
    pub minimap: MinimapMode,
    pub free_roam_map_mode: Option<MinimapMode>,
    pub race_map_mode: Option<MinimapMode>,
    /// Placement and scale of the in-game HUD.
    pub hud_layout: HudLayout,
    /// The Custom HUD's options (`[custom_hud]`): preset, size, map, information, accessibility, camera, haptics, volume.
    pub hud_options: hud::HudSettings,
    /// The look of all HUD and menu UI: the original (default), Remastered (its own cluster, minimap, menus and world map),
    /// or Custom (`docs/decisions/0013-custom-hud.md`). A slot a look does not fill falls back to Original. Replaces the old
    /// `radio_hud` key (`docs/specs/ui-themes.md` section 11).
    pub ui_style: UiStyle,
    /// The CustomHUD plugin's gauge skin over the Original HUD's gauges (`custom_hud_skin`, `docs/specs/custom-hud-gauges.md`).
    pub custom_hud_skin: CustomHudSkin,
    /// The unit speed is shown in on every HUD look (`speed_units`). Display only.
    pub speed_units: SpeedUnits,
    /// How the rider of a road bike (superbike, naked, classic) leans into a corner (`riding_style_road`: balanced, shoulders out or old
    /// school); the same for a supermoto (`riding_style_motard`) and for a touring, adventure, enduro bike or scooter
    /// (`riding_style_offroad`).
    pub riding_style_road: RidingStyle,
    pub riding_style_motard: RidingStyle,
    pub riding_style_offroad: RidingStyle,
    /// How many fingers pull a bike's brake lever (`brake_fingers`: 1, 2 or 4) and its clutch lever (`clutch_fingers`: 2 or 4).
    pub brake_fingers: BrakeFingers,
    pub clutch_fingers: ClutchFingers,
    /// How a bike turns (`bike_steering`: this game's arcade steering or the reference game's), read when a bike is loaded.
    pub bike_steering: BikeSteering,
    /// The language the player picked (`language`); unset, the registry's or the system's (`i18n::start`).
    pub language: Option<LanguageTag>,
    /// The second world to play instead of the city (`world`, `--world`); unset or `rockport` is the city.
    pub world: Option<world_id::WorldId>,
    /// The palette of the token-driven HUD. Applies only when `ui_style` is not Original.
    pub ui_theme: UiTheme,
    /// Post-processing, all off by default: the tone-mapping curve and anti-aliasing.
    pub post_tonemap: PostTonemap,
    pub post_aa: PostAa,
    pub texture_filtering: TextureFiltering,
    pub rain_droplet_scale: f32,
    pub road_reflections: RoadReflections,
    pub road_reflection_resolution: RoadReflectionResolution,
    pub visual_treatment: VisualTreatment,
    pub reflections: ReflectionQuality,
    /// Car cube face size and rear-view mirror picture size: auto, a percentage of the base, or pixels.
    pub reflection_cube_size: ReflectionSize,
    pub reflection_mirror_size: ReflectionSize,
    /// Round the car cube faces down to a power of two.
    pub reflection_pow2: bool,
    /// Multiplies the rear-view mirror picture: off, or a colour.
    pub mirror_tint: MirrorTint,
    pub reflection_extra: reflection_extra::ReflectionExtra,
    /// Experimental contact occlusion; presets never enable it implicitly.
    pub shadows: ShadowQuality,
    pub ao: AoQuality,
    pub ao_intensity: Percent,
    pub ao_compare: bool,
    pub ao_depth_mips: bool,
    pub ao_method: AoMethod,
    /// The 3D scene's size in percent of the output size per axis, and the filter that scales it back up.
    pub render_scale: RenderScale,
    pub upscaler: UpscaleMode,
    /// FSR 1 sharpening, 0 to 100 percent.
    pub upscale_sharpness: Percent,
    /// How far a temporal upscaler (fsr3, fsr4, dlss) renders below the output size.
    pub upscale_quality: UpscaleQuality,
    /// Ray-traced lighting (bevy renderer only); off to on needs a restart.
    pub ray_tracing: RayTracingLevel,
    /// Gamepad button codes of a steering wheel's shift paddles (`GamepadButton::Other`), if the player gave them.
    pub paddle_up: Option<u32>,
    /// The headlights hotkey as a Windows virtual-key code (Extra Options `[Hotkeys] Headlights`); `None` is H.
    pub headlights_key: Option<u32>,
    pub paddle_down: Option<u32>,
    /// A clutch pedal is bound (the `clutch` action): while it is pressed the clutch stays open. Off by default.
    pub manual_clutch: bool,
    /// A gear selector that holds a gear (an H-pattern shifter) is bound to the `gear_*` actions. Off by default.
    pub h_shifter: bool,
    /// The high-speed radial blur on or off (`motion_blur`); off draws none.
    pub motion_blur: bool,
    /// The radial blur's strength multiplier, 0 to 2 (`motion_blur_strength`); 1 is the curve as it is.
    pub motion_blur_strength: f32,
    /// The velocity blur that can take the radial one's place (`[modern_motion_blur]`).
    pub modern_blur: ModernBlur,
    /// How far the colour grading of a mod's variant goes from the frame's own colour, 0 to 1 (`grading_strength`); 1 is the
    /// grade as the mod made it. Without a grading variant chosen (`grading_variant`) it does nothing.
    pub grading_strength: f32,
    /// The HD content options: HD font glyphs, the HD pointer hotspot and HD movie framing (`[hd_content]`).
    pub hd_content: hd_content::HdContent,
    /// The custom fonts: fonts from a folder, per resolution tier (`[custom_fonts]`, `docs/specs/custom-fonts.md`).
    pub custom_fonts: custom_fonts::CustomFonts,
    /// The front-end shadows share the driving shadow settings unless explicitly disabled (`docs/specs/fe-shadows.md`).
    pub fe_shadows: fe_shadows::FeShadows,
    /// The LAN play settings: name, port, snapshot rate, interpolation delay, the overlay line, the identity file.
    pub net: net::NetSettings,
    /// The restored sparks and the speed trail: thresholds, intensities, rates, caps and cutscene/nitrous/shadow options.
    pub xenon_effects: XenonEffects,
}

mod from_partial;
#[cfg(test)]
mod known_tests;
#[cfg(test)]
mod launcher_tests;
#[cfg(test)]
mod mods_tests;
mod music_volume;
#[cfg(test)]
mod tests;
mod world_tuning;
#[cfg(test)]
mod xenon_effects_tests;
pub use world_tuning::WorldTuning;

/// Enabled for players. Stock runs clear this in parity::stock.
const DEFAULT_SCENE_DEPTH_OF_FIELD: bool = true;

#[cfg(test)]
#[test]
fn scene_depth_of_field_round_trip() {
    assert_eq!(Settings::from(Partial::default()).scene_depth_of_field, DEFAULT_SCENE_DEPTH_OF_FIELD);
    for value in [true, false] {
        let changes = Partial { scene_depth_of_field: Some(value), ..Default::default() };
        let text = write::merge("", &changes).unwrap();
        let resolved = Settings::from(file::parse(&text, "scene optics"));
        assert_eq!(resolved.scene_depth_of_field, value);
        let mut stock = resolved;
        crate::parity::stock::force_settings(&mut stock);
        assert!(!stock.scene_depth_of_field);
    }
}
