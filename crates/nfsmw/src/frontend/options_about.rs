//! What each option does, in a line or two: a list look shows it beside the rows (`ui/theme/custom/menu/list.rs`). The
//! original's option pages have no such text.

use super::custom_race::settings::Row;
use super::options::hud_options::HudSetting;
use super::options::rider_options::RiderSetting;
use super::options::{PlayerRow, Setting};
use crate::frontend::graphics_options::GraphicsSetting;
use crate::frontend::graphics_page::PageSetting;
use crate::frontend::graphics_switches::Switch;
use crate::frontend::input_options::InputSetting;
use crate::frontend::needs::Running;
use crate::frontend::post_options::PostSetting;
use crate::frontend::renderer_options::RendererSetting;
use crate::i18n::t;
use crate::settings::MinimapContext;
use crate::settings::Settings;
use crate::settings::game_moments::MomentKind;
use crate::settings::levels::Group;

/// The help of a row as it is now: why it cannot be changed, if so, and what it does. The reason is first, because a
/// narrow screen has room for one line.
pub fn help(setting: Setting, s: &Settings, running: &Running) -> String {
    let reason = setting.missing(s, running).map(|need| need.text()).unwrap_or_default();
    [reason, about(setting)].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// What `setting` does; empty for a row with nothing to say about it (a mod's, a section title, a race's rule).
pub fn about(setting: Setting) -> String {
    match setting {
        Setting::MasterVolume => t!("options-about-master-volume"),
        Setting::SfxVolume => t!("options-about-sfx-volume"),
        Setting::EngineVolume => t!("options-about-engine-volume"),
        Setting::MenuMusicVolume => t!("options-about-menu-music"),
        Setting::GameMusicVolume => t!("options-about-game-music"),
        Setting::SpeechVolume => t!("options-about-police-dispatch"),
        Setting::OpenMusic => t!("options-about-music-folder"),
        Setting::ChooseMusic => t!("options-about-choose-music"),
        Setting::ForgetMusic => t!("options-about-forget-music"),
        Setting::AudioOutput => t!("options-about-audio-output"),
        Setting::SpeakerTest => t!("options-about-speaker-test"),
        Setting::MovieSurround => t!("options-about-movie-surround"),
        Setting::Custom(Row::TimeTrial) => t!("options-time-trial-help"),
        Setting::Custom(Row::Ghost) => t!("options-ghost-help"),
        Setting::Custom(Row::Heat) => t!("options-about-race-police"),
        Setting::Custom(Row::Time) => t!("options-about-race-time"),
        Setting::Custom(Row::Weather) => t!("options-about-race-weather"),
        Setting::WindowMode => t!("options-about-window-mode"),
        Setting::Vsync => t!("options-about-vsync"),
        Setting::MaxFps => t!("options-about-frame-limit"),
        Setting::AdvancedGraphics => t!("options-about-advanced-graphics"),
        Setting::TrafficPreset => t!("options-about-traffic-range"),
        Setting::RenderScale => t!("options-about-render-scale"),
        Setting::Upscaler => t!("options-about-upscaler"),
        Setting::UpscaleSharpness => t!("options-about-sharpening"),
        Setting::Metrics => t!("options-about-metrics"),
        Setting::TireSmoke => t!("options-about-tire-smoke"),
        Setting::SmokeQuality => t!("options-about-smoke-quality"),
        Setting::SmokeColorMode => t!("options-about-smoke-color-mode"),
        Setting::SmokeColor => t!("options-about-smoke-color"),
        Setting::SkidMarks => t!("options-about-skid-marks"),
        Setting::CollisionSparks => t!("options-about-collision-sparks"),
        Setting::SpeedTrails => t!("options-about-speed-trails"),
        Setting::SpeedTrailStyle => t!("options-about-speed-trail-style"),
        Setting::ExhaustFlames => t!("options-about-exhaust-flames"),
        Setting::EnhancedExhaust => t!("options-about-enhanced-exhaust"),
        Setting::Graphics(GraphicsSetting::Style) => t!("options-about-visual-style"),
        Setting::Graphics(GraphicsSetting::Quality) => t!("options-about-overall-quality"),
        Setting::Graphics(GraphicsSetting::Hdr) => t!("options-about-hdr"),
        Setting::Graphics(GraphicsSetting::ShadowPreset) => t!("options-about-shadow-quality"),
        Setting::Graphics(GraphicsSetting::ReflectionPreset) => t!("options-about-reflection-quality"),
        Setting::Graphics(GraphicsSetting::WorldDetail) => t!("options-about-world-detail"),
        Setting::Graphics(GraphicsSetting::CarGeometry) => t!("options-about-car-detail"),
        Setting::Graphics(GraphicsSetting::TextureFiltering) => t!("options-about-texture-filtering"),
        Setting::Graphics(GraphicsSetting::AmbientOcclusion) => t!("options-about-ambient-occlusion"),
        Setting::Post(PostSetting::Aa) => t!("options-about-anti-aliasing"),
        Setting::Post(PostSetting::MotionBlur) => t!("options-about-motion-blur"),
        Setting::Renderer(RendererSetting::Renderer) => t!("options-about-renderer"),
        Setting::Renderer(RendererSetting::GraphicsApi) => t!("options-about-graphics-api"),
        Setting::Renderer(RendererSetting::UpscaleQuality) => t!("options-about-upscale-quality"),
        Setting::Renderer(RendererSetting::FrameGeneration) => t!("options-about-frame-generation"),
        Setting::Renderer(RendererSetting::RayTracing) => t!("options-about-ray-tracing"),
        Setting::Page(page) => about_page(page),
        Setting::Transmission => t!("options-about-transmission"),
        Setting::Camera => t!("options-about-camera"),
        Setting::Hud => t!("options-about-show-hud"),
        Setting::Player(PlayerRow::Gauges) => t!("options-about-gauges"),
        Setting::Player(PlayerRow::RaceInformation) => t!("options-about-race-readout"),
        Setting::Player(PlayerRow::Leaderboard) => t!("options-about-leaderboard"),
        Setting::Player(PlayerRow::Score) => t!("options-about-score"),
        Setting::Player(PlayerRow::SplitTime) => t!("options-about-split-time"),
        Setting::HudLayout => t!("options-about-hud-layout"),
        Setting::UiStyle => t!("options-about-ui-style"),
        Setting::CustomHudSkin => t!("options-about-gauge-skin"),
        Setting::UiTheme => t!("options-about-ui-theme"),
        Setting::SpeedUnits => t!("options-about-speed-units"),
        Setting::RiderGear => t!("options-about-rider-gear"),
        Setting::Rider(RiderSetting::Style(_)) => t!("options-about-riding-style"),
        Setting::Rider(RiderSetting::BrakeFingers | RiderSetting::ClutchFingers) => t!("options-about-lever-fingers"),
        Setting::ContextMinimap(MinimapContext::FreeRoam) => t!("options-about-free-roam-map"),
        Setting::ContextMinimap(MinimapContext::Race) => t!("options-about-race-map"),
        Setting::RearViewMirror => t!("options-about-mirror"),
        Setting::Autosave => t!("options-about-autosave"),
        Setting::BootToMenu => t!("options-about-boot-to-menu"),
        Setting::Ug2Bonus => t!("options-about-ug2-bonus"),
        Setting::GameMomentCamera => t!("options-about-moment-camera"),
        Setting::GameMoment(MomentKind::Breakers) => t!("options-about-moment-breakers"),
        Setting::GameMoment(MomentKind::Pursuit) => t!("options-about-moment-pursuit"),
        Setting::GameMoment(MomentKind::Jumps) => t!("options-about-moment-jumps"),
        Setting::GameMoment(MomentKind::Crashes) => t!("options-about-moment-crashes"),
        Setting::TurnSignals => t!("options-about-turn-signals"),
        Setting::CopHealthBars => t!("options-about-cop-health"),
        Setting::AirControl => t!("options-about-air-control"),
        Setting::Language => t!("options-about-language"),
        Setting::World => t!("options-about-world"),
        Setting::Discord => t!("options-about-discord"),
        Setting::DiscordTimePlayed => t!("options-about-discord-time"),
        Setting::DiscordJoin => t!("options-about-discord-join"),
        Setting::Input(InputSetting::DeadzoneMode) => t!("options-about-deadzone-mode"),
        Setting::Input(InputSetting::SteeringDeadzone) => t!("options-about-steering-deadzone"),
        Setting::Input(InputSetting::CameraDeadzone) => t!("options-about-camera-deadzone"),
        Setting::Input(InputSetting::TriggerDeadzone) => t!("options-about-trigger-deadzone"),
        Setting::Input(InputSetting::SteeringSensitivity) => t!("options-about-steering-sensitivity"),
        Setting::Input(InputSetting::CameraSensitivity) => t!("options-about-camera-sensitivity"),
        Setting::Input(InputSetting::MouseSensitivity) => t!("options-about-mouse-sensitivity"),
        Setting::Input(InputSetting::InvertCameraY) => t!("options-about-invert-camera"),
        Setting::CustomHud(hud) => about_hud(hud),
        _ => String::new(),
    }
}

/// The rows of the Video pages that stand for more or less than one setting, with what they cost where that was measured.
fn about_page(page: PageSetting) -> String {
    match page {
        PageSetting::Look => t!("options-about-visual-style"),
        PageSetting::Level(Group::Shadows) => t!("options-about-shadow-quality"),
        PageSetting::Level(Group::Reflections) => t!("options-about-reflection-quality"),
        PageSetting::Level(Group::Lamps) => t!("options-about-lamp-quality"),
        PageSetting::Level(Group::Surface) => t!("options-about-surface-quality"),
        PageSetting::Level(Group::Ambient) => t!("options-about-ambient-occlusion"),
        PageSetting::Level(Group::World) => t!("options-about-world-detail"),
        PageSetting::Level(Group::Car) => t!("options-about-car-detail"),
        PageSetting::RayTracing => t!("options-about-ray-tracing"),
        PageSetting::MotionBlur => t!("options-about-motion-blur-style"),
        PageSetting::MotionBlurStrength => t!("options-about-motion-blur-strength"),
        PageSetting::NightBrightness => t!("options-about-night-brightness"),
        PageSetting::Bloom => t!("options-about-bloom"),
        PageSetting::Vignette => t!("options-about-vignette"),
        PageSetting::Reflex => t!("options-about-reflex"),
        PageSetting::DlssModel => t!("options-about-dlss-model"),
        PageSetting::HdrBrightness => t!("options-about-hdr-brightness"),
        PageSetting::Switch(switch) => about_switch(switch),
        _ => String::new(),
    }
}

fn about_switch(switch: Switch) -> String {
    match switch {
        Switch::RayReconstruction => t!("options-about-ray-reconstruction"),
        Switch::RayReflections => t!("options-about-ray-reflections"),
        Switch::RayShadows => t!("options-about-ray-shadows"),
        Switch::BounceLight => t!("options-about-bounce-light"),
        Switch::RayTextures => t!("options-about-ray-textures"),
        Switch::DrawDistance => t!("options-about-draw-distance"),
        Switch::SoftShadows => t!("options-about-soft-shadows"),
        Switch::ContactShadows => t!("options-about-contact-shadows"),
        Switch::WetRoads => t!("options-about-wet-roads"),
        Switch::RoadReflections => t!("options-about-road-reflections"),
        Switch::LayeredCarPaint => t!("options-about-layered-car-paint"),
        Switch::SunShafts => t!("options-about-sun-shafts"),
        Switch::LitFog => t!("options-about-lit-fog"),
        Switch::HighlightRollOff => t!("options-about-highlight-roll-off"),
    }
}

/// Help for the driving display, including the settings on Player, Audio and Control Options.
fn about_hud(setting: HudSetting) -> String {
    match setting {
        HudSetting::Preset => t!("options-about-hud-preset"),
        HudSetting::Scale => t!("options-about-hud-scale"),
        HudSetting::Opacity => t!("options-about-hud-opacity"),
        HudSetting::TextSize => t!("options-about-hud-text-size"),
        HudSetting::Guidance => t!("options-about-hud-gps-guidance"),
        HudSetting::MapMode => t!("options-about-hud-map-mode"),
        HudSetting::MapOpacity => t!("options-about-hud-map-opacity"),
        HudSetting::MapZoom => t!("options-about-hud-map-zoom"),
        HudSetting::MapOrientation => t!("options-about-hud-map-orientation"),
        HudSetting::AdvancedTelemetry => t!("options-about-hud-telemetry"),
        HudSetting::WorldMarkers => t!("options-about-hud-world-markers"),
        HudSetting::RaceInfo => t!("options-about-hud-race-info"),
        HudSetting::PursuitInfo => t!("options-about-hud-pursuit-info"),
        HudSetting::FreeRoamExtras => t!("options-about-hud-free-roam-extras"),
        HudSetting::Notifications => t!("options-about-hud-notifications"),
        HudSetting::Sounds => t!("options-about-hud-sounds"),
        HudSetting::HighContrast => t!("options-about-hud-high-contrast"),
        HudSetting::Palette => t!("options-about-hud-palette"),
        HudSetting::MotionReduction => t!("options-about-hud-motion-reduction"),
        HudSetting::CameraShake => t!("options-about-hud-camera-shake"),
        HudSetting::FovIntensity => t!("options-about-hud-fov-intensity"),
        HudSetting::Haptics => t!("options-about-hud-haptics"),
        HudSetting::HudVolume => t!("options-about-hud-volume"),
    }
}
