//! The rows of the option screens and how each changes a setting (docs/specs/frontend-menus.md, section 3.1).
//! The labels are the original language keys where one exists, else messages (`i18n/en/options*.ftl`).

use std::str::FromStr;

use super::graphics_options::GraphicsSetting;
use super::graphics_page::PageSetting;
use super::ids::{LABEL_OFF, LABEL_ON};
use super::input_options::InputSetting;
use super::post_options::PostSetting;
use super::renderer_options::RendererSetting;
use crate::app::pacing::MaxFps;
use crate::devtools::ShowMetrics;
use crate::i18n::Args;
use crate::settings::{
    CameraMode, HudLayout, MinimapMode, Partial, Percent, Settings, SmokeQuality, SpeedUnits, UiStyle, UiTheme,
    UpscaleMode, WindowMode,
};

/// A setting a row edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    AdvancedGraphics,
    TrafficPreset,
    MasterVolume,
    SfxVolume,
    EngineVolume,
    MenuMusicVolume,
    GameMusicVolume,
    SpeechVolume,
    Vsync,
    MaxFps,
    Metrics,
    Hud,
    WindowMode,
    TireSmoke,
    SkidMarks,
    CollisionSparks,
    SpeedTrails,
    SpeedTrailStyle,
    ExhaustFlames,
    CustomFonts,
    TurnSignals,
    TrafficLights,
    BootToMenu,
    Ug2Bonus,
    RiderGear,
    CopHealthBars,
    /// Steer a vehicle in the air (`air_control`, `docs/specs/air-control.md`).
    AirControl,
    RearViewMirror,
    Autosave,
    SmokeQuality,
    SmokeColorMode,
    SmokeColor,
    Transmission,
    Camera,
    Discord,
    DiscordTimePlayed,
    DiscordJoin,
    /// The original's Game Moment Camera switch, and one kind of moment (`settings/game_moments.rs`).
    GameMomentCamera,
    GameMoment(crate::settings::game_moments::MomentKind),
    /// A row of the original that `player_row_options.rs` holds.
    Player(PlayerRow),
    Input(InputSetting),
    Hd(hd_options::HdSetting),
    /// A row of the HUD page: a `[custom_hud]` key, or the map's orientation (`hud_options.rs`).
    CustomHud(hud_options::HudSetting),
    Post(PostSetting),
    Graphics(GraphicsSetting),
    Page(PageSetting),
    Renderer(RendererSetting),
    HudLayout,
    UiStyle,
    /// The CustomHUD plugin's gauge skin: Auto or Off (`settings/custom_hud_skin.rs`).
    CustomHudSkin,
    SpeedUnits,
    /// A rider row: the riding style of a class of bike, the fingers on the levers (`rider_options.rs`).
    Rider(rider_options::RiderSetting),
    UiTheme,
    ContextMinimap(crate::settings::MinimapContext),
    RenderScale,
    Upscaler,
    UpscaleSharpness,
    /// The game's language (`options_language.rs`): its choices are the languages on offer, not a fixed list.
    Language,
    /// The Free Roam world (`options_world.rs`): the city or a second world a mod provides.
    World,
    /// A row of the custom race's options (`custom_race/settings.rs`); its value is the session's, not a setting.
    Custom(super::custom_race::settings::Row),
    /// A row a mod added to the Mods page (`bb.menus`), by its handle; its label, value and control come from the bridge.
    Mod(u64),
    /// The on/off switch of a listed mod, by its position in the mod manager's list (`mod_options.rs`).
    ModManaged(usize),
    /// The UI theme the Mods page chooses among the mods' themes (`bb.ui`), or the built-in style. Its value is kept by
    /// the bridge, not the settings (`mod_options.rs`).
    ModTheme,
    /// An option of the gameplay settings that the options model holds (`bb.settings`), by its position in the model: the
    /// nitrous variant, and the options mods added (`mod_options.rs`).
    GameplayOption(usize),
    /// Section titles (`options_sections.rs`), never selected or pressed: the game's, a mod's by its place among its titles.
    Heading,
    ModHeading(usize),
}

/// What a row's title shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Title {
    /// A key of the language table.
    Label(u32),
    /// A message of the rewrite's catalogue, for a setting the original has no label for. A Mods row's id is empty: its
    /// label comes from the mod (`mod_options::shown`).
    Key(&'static str),
}

impl Title {
    /// The title in the current language: a catalogue title's message, or a game label's text (empty when no table
    /// has it).
    pub fn text(self) -> String {
        match self {
            Title::Label(label) => crate::i18n::game(label).unwrap_or_default(),
            Title::Key(id) => crate::i18n::text(id, &Args::new()),
        }
    }
}

/// What a row's data shows: a key of the language table, or text already in the current language (a catalogue
/// message, a number, a name). Data is read each time the row is drawn, so a language change shows at once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Data {
    Label(u32),
    Text(String),
}

/// A value from the rewrite's catalogue, in the current language.
pub(super) fn message(id: &'static str) -> Data {
    Data::Text(crate::i18n::text(id, &Args::new()))
}

/// The value a test expects for the English word: the original's On, Off and Auto are game labels (the tests load no
/// game table), every other word is the catalogue's English text.
#[cfg(test)]
pub(super) fn shown(english: &str) -> Data {
    match english {
        "On" => Data::Label(LABEL_ON),
        "Off" => Data::Label(LABEL_OFF),
        "Auto" => Data::Label(LABEL_AUTO),
        _ => Data::Text(english.into()),
    }
}

/// A slider moves a value from 0 to 100; a toggle cycles through values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Slider(u8),
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub setting: Setting,
    pub title: Title,
}

const fn row(setting: Setting, title: Title) -> Row {
    Row { setting, title }
}

#[path = "options_rows.rs"]
mod category_rows;

#[path = "autosave_option.rs"]
pub(super) mod autosave;
#[cfg(test)]
pub use sections::{page, rows};
#[path = "options_caps.rs"]
mod caps_rows;
#[path = "hd_options.rs"]
pub(super) mod hd_options;
#[path = "hud_options.rs"]
pub(super) mod hud_options;
#[path = "player_row_options.rs"]
mod player_row_options;
#[path = "rider_options.rs"]
pub(super) mod rider_options;
pub use player_row_options::PlayerRow;
#[path = "options_steps.rs"]
mod steps;
use steps::{cycle, next_scale, nudge, on_off, turn};
#[path = "options_data.rs"]
mod data;
#[path = "options_language.rs"]
mod language;
#[path = "minimap_options.rs"]
mod map_options;
#[path = "options_sections.rs"]
pub mod sections;
#[path = "video_rows.rs"]
mod video_rows;
#[path = "options_world.rs"]
mod world;

/// The original's `COMMON_AUTO` ("Auto"): the automatic transmission, and the Auto value of every row that has one.
pub(super) const LABEL_AUTO: u32 = 0x8CD5_32A0;

/// The original's Transmission row: its title and the two values (docs/specs/vehicle-manual-shifting.md, section 1).
const LABEL_TRANSMISSION: u32 = 0xD314_07E7;
const LABEL_AUTOMATIC: u32 = LABEL_AUTO;
const LABEL_MANUAL: u32 = 0x317D_3005;

/// Frame limits the row cycles through.
const FRAME_LIMITS: [&str; 6] = ["unlocked", "30", "60", "120", "144", "240"];
const UPSCALERS: [UpscaleMode; 6] = [
    UpscaleMode::Off,
    UpscaleMode::Bilinear,
    UpscaleMode::Fsr1,
    UpscaleMode::Fsr3,
    UpscaleMode::Fsr4,
    UpscaleMode::Dlss,
];
const METRICS: [ShowMetrics; 3] = [ShowMetrics::Off, ShowMetrics::Basic, ShowMetrics::Advanced];
const WINDOW_MODES: [WindowMode; 3] = [WindowMode::Windowed, WindowMode::Borderless, WindowMode::Exclusive];
/// The most values any row cycles through; `advance` gives up after that many steps.
const MAX_VALUES: usize = 16;

fn percent_of(s: &Settings, setting: Setting) -> Option<Percent> {
    Some(match setting {
        Setting::MasterVolume => s.master_volume,
        Setting::SfxVolume => s.sfx_volume,
        Setting::EngineVolume => s.engine_volume,
        Setting::MenuMusicVolume => s.menu_music_volume,
        Setting::GameMusicVolume => s.game_music_volume,
        Setting::SpeechVolume => s.speech_volume,
        Setting::Graphics(GraphicsSetting::AoIntensity) => s.ao_intensity,
        _ => return None,
    })
}

impl Setting {
    pub fn control(self, s: &Settings) -> Control {
        if let Setting::CustomHud(setting) = self {
            return setting.control(s);
        }
        percent_of(s, self).map_or(Control::Toggle, |p| Control::Slider(p.0))
    }

    /// Whether the row can be changed now. A disabled one shows its value, dimmed, and can still be selected.
    pub fn enabled(self, s: &Settings) -> bool {
        match self {
            // With vsync on the display paces the frames, so the limiter is greyed out.
            Setting::MaxFps => !s.vsync,
            Setting::Autosave => crate::career::CareerHandle::shared().is_loaded(),
            Setting::Custom(row) => super::custom_race::options::enabled(row),
            Setting::Graphics(setting) => setting.enabled(s),
            Setting::Page(setting) => setting.enabled(s),
            Setting::Post(PostSetting::Aa) => !s.upscaler.upscaler().is_temporal(),
            Setting::SmokeQuality | Setting::SmokeColorMode => s.tire_smoke,
            Setting::SmokeColor => s.tire_smoke && s.smoke_color_mode != crate::settings::SmokeColorMode::Off,
            // The time played and the join invite are part of the Discord presence, so they are dimmed while that is off.
            Setting::DiscordTimePlayed | Setting::DiscordJoin => s.discord,
            // The kinds of game moment are dimmed while the Game Moment Camera is off.
            Setting::GameMoment(_) => s.game_moments.camera,
            Setting::Player(PlayerRow::RaceInformation | PlayerRow::Leaderboard) if s.ui_style == UiStyle::Custom => {
                s.hud_options.race_info
            }
            Setting::CustomHud(setting) => setting.enabled(s),
            Setting::RenderScale => matches!(s.upscaler, UpscaleMode::Bilinear | UpscaleMode::Fsr1),
            // The upscalers that sharpen: FSR 1 (its RCAS pass) and FSR 3 (the RCAS of its own pipeline).
            Setting::UpscaleSharpness => matches!(s.upscaler, UpscaleMode::Fsr1 | UpscaleMode::Fsr3),
            Setting::Renderer(RendererSetting::UpscaleQuality) => s.upscaler.upscaler().is_temporal(),
            _ => true,
        }
    }

    /// Moves the setting one step (`forward`: right, else left) and records the change for the config file.
    /// Returns whether the value changed (a slider at its end does not).
    #[cfg(test)]
    pub fn step(self, s: &mut Settings, changed: &mut Partial, forward: bool) -> bool {
        if self == Setting::AdvancedGraphics || !self.enabled(s) {
            return false;
        }
        let moved = self.step_value(s, changed, forward);
        // Changing one setting a preset covers leaves the preset behind: the row then reads Custom.
        if s.settle_preset() {
            changed.graphics_preset = Some(crate::settings::GraphicsPreset::Custom);
        }
        moved
    }

    fn step_value(self, s: &mut Settings, changed: &mut Partial, forward: bool) -> bool {
        macro_rules! toggle {
            ($s:ident, $c:ident, $field:ident) => {{
                $s.$field = !$s.$field;
                $c.$field = Some($s.$field);
            }};
        }
        let before = *s;
        match self {
            Setting::AdvancedGraphics | Setting::Autosave => return false,
            // A Mods row's value lives in its mod (`mod_options.rs`), and the theme choice in the bridge.
            Setting::Mod(_) | Setting::ModManaged(_) | Setting::ModTheme | Setting::GameplayOption(_) => return false,
            Setting::Heading | Setting::ModHeading(_) => return false,
            Setting::Custom(row) => {
                super::custom_race::options::step(row, forward);
                return true;
            }
            Setting::Player(row) => return row.step(s, changed, forward),
            Setting::Input(setting) => return setting.step(s, changed, forward),
            Setting::Post(setting) => return setting.step(s, changed, forward),
            Setting::Graphics(setting) => return setting.step(s, changed, forward),
            Setting::Page(setting) => return setting.step(s, changed, forward),
            Setting::Renderer(setting) => return setting.step(s, changed, forward),
            Setting::Hd(setting) => return setting.step(s, changed, forward),
            Setting::CustomHud(setting) => return setting.step(s, changed, forward),
            Setting::Language => return language::step(s, changed, forward),
            Setting::World => return world::step(s, changed, forward),
            Setting::HudLayout => {
                let layouts = [HudLayout::Pc, HudLayout::Classic, HudLayout::Xbox360];
                let at = layouts.iter().position(|layout| *layout == s.hud_layout).unwrap_or(0);
                s.hud_layout = layouts[cycle(at, layouts.len(), forward)];
                changed.hud_layout = Some(s.hud_layout);
            }
            Setting::UiStyle => {
                let at = UiStyle::ALL.iter().position(|style| *style == s.ui_style).unwrap_or(0);
                s.ui_style = UiStyle::ALL[cycle(at, UiStyle::ALL.len(), forward)];
                changed.ui_style = Some(s.ui_style);
            }
            Setting::CustomHudSkin => {
                let all = crate::settings::CustomHudSkin::ALL;
                let at = all.iter().position(|choice| *choice == s.custom_hud_skin).unwrap_or(0);
                s.custom_hud_skin = all[cycle(at, all.len(), forward)];
                changed.custom_hud_skin = Some(s.custom_hud_skin);
            }
            Setting::SpeedUnits => {
                let at = SpeedUnits::ALL.iter().position(|units| *units == s.speed_units).unwrap_or(0);
                s.speed_units = SpeedUnits::ALL[cycle(at, SpeedUnits::ALL.len(), forward)];
                changed.speed_units = Some(s.speed_units);
            }
            Setting::Rider(setting) => return setting.step(s, changed, forward),
            Setting::UiTheme => {
                let at = UiTheme::ALL.iter().position(|theme| *theme == s.ui_theme).unwrap_or(0);
                s.ui_theme = UiTheme::ALL[cycle(at, UiTheme::ALL.len(), forward)];
                changed.ui_theme = Some(s.ui_theme);
            }
            Setting::ContextMinimap(context) => map_options::step(context, s, changed, forward),
            Setting::RenderScale => {
                s.render_scale = next_scale(s.render_scale, forward);
                changed.render_scale = Some(s.render_scale);
            }
            Setting::Upscaler => {
                let at = UPSCALERS.iter().position(|m| *m == s.upscaler).unwrap_or(0);
                s.upscaler = UPSCALERS[cycle(at, UPSCALERS.len(), forward)];
                changed.upscaler = Some(s.upscaler);
            }
            Setting::UpscaleSharpness => {
                s.upscale_sharpness = steps::next_sharpening(s.upscale_sharpness, forward);
                changed.upscale_sharpness = Some(s.upscale_sharpness);
            }
            Setting::MasterVolume => {
                s.master_volume = nudge(s.master_volume, forward);
                changed.master_volume = Some(s.master_volume);
            }
            Setting::SfxVolume => {
                s.sfx_volume = nudge(s.sfx_volume, forward);
                changed.sfx_volume = Some(s.sfx_volume);
            }
            Setting::EngineVolume => {
                s.engine_volume = nudge(s.engine_volume, forward);
                changed.engine_volume = Some(s.engine_volume);
            }
            Setting::MenuMusicVolume => {
                s.menu_music_volume = nudge(s.menu_music_volume, forward);
                changed.menu_music_volume = Some(s.menu_music_volume);
            }
            Setting::GameMusicVolume => {
                s.game_music_volume = nudge(s.game_music_volume, forward);
                changed.game_music_volume = Some(s.game_music_volume);
            }
            Setting::SpeechVolume => {
                s.speech_volume = nudge(s.speech_volume, forward);
                changed.speech_volume = Some(s.speech_volume);
            }
            Setting::Vsync => toggle!(s, changed, vsync),
            Setting::Hud => toggle!(s, changed, hud),
            Setting::TireSmoke => toggle!(s, changed, tire_smoke),
            Setting::SkidMarks => toggle!(s, changed, skid_marks),
            Setting::CollisionSparks => {
                let at = match (s.collision_sparks, s.spark_style) {
                    (false, _) => 0,
                    (true, crate::settings::SparkStyle::OriginalPc) => 1,
                    (true, crate::settings::SparkStyle::RestoredExperimental) => 2,
                    (true, crate::settings::SparkStyle::Enhanced) => 3,
                };
                let next = cycle(at, 4, forward);
                s.collision_sparks = next != 0;
                s.spark_style = match next {
                    2 => crate::settings::SparkStyle::RestoredExperimental,
                    3 => crate::settings::SparkStyle::Enhanced,
                    _ => crate::settings::SparkStyle::OriginalPc,
                };
                changed.collision_sparks = Some(s.collision_sparks);
                changed.spark_style = Some(s.spark_style);
            }
            Setting::SpeedTrails => toggle!(s, changed, speed_trails),
            Setting::SpeedTrailStyle => {
                s.speed_trail_style = match s.speed_trail_style {
                    crate::settings::SpeedTrailStyle::Streaks => crate::settings::SpeedTrailStyle::Car,
                    crate::settings::SpeedTrailStyle::Car => crate::settings::SpeedTrailStyle::Streaks,
                };
                changed.speed_trail_style = Some(s.speed_trail_style);
            }
            Setting::ExhaustFlames => toggle!(s, changed, exhaust_flames),
            Setting::CustomFonts => {
                s.custom_fonts.enabled = !s.custom_fonts.enabled;
                changed.custom_fonts.enabled = Some(s.custom_fonts.enabled);
            }
            Setting::BootToMenu => toggle!(s, changed, boot_to_menu),
            Setting::Ug2Bonus => toggle!(s, changed, ug2_bonus),
            Setting::TurnSignals => toggle!(s, changed, turn_signals),
            Setting::TrafficLights => toggle!(s, changed, traffic_lights),
            Setting::RiderGear => toggle!(s, changed, rider_gear),
            Setting::CopHealthBars => toggle!(s, changed, cop_health_bars),
            Setting::AirControl => toggle!(s, changed, air_control),
            Setting::RearViewMirror => toggle!(s, changed, rear_view_mirror),
            Setting::Discord => toggle!(s, changed, discord),
            Setting::DiscordTimePlayed => toggle!(s, changed, discord_time_played),
            Setting::DiscordJoin => toggle!(s, changed, discord_join),
            Setting::GameMomentCamera => {
                s.game_moments.camera = !s.game_moments.camera;
                changed.game_moments = Some(s.game_moments);
            }
            Setting::GameMoment(kind) => {
                let on = s.game_moments.kind_mut(kind);
                *on = !*on;
                changed.game_moments = Some(s.game_moments);
            }
            Setting::TrafficPreset => {
                let choices = crate::settings::TrafficPreset::ALL;
                let at = choices.iter().position(|p| *p == s.traffic_preset()).unwrap_or(0);
                s.select_traffic_preset(choices[cycle(at, choices.len(), forward)]);
                changed.traffic = Some(s.traffic);
                changed.traffic_policy = Some(s.traffic_policy);
            }
            Setting::Transmission => {
                s.transmission = s.transmission.other();
                changed.transmission = Some(s.transmission);
            }
            Setting::Camera => {
                // The game's cameras, then the mods' views that fit the car being driven.
                s.camera_mode = crate::modding::camera_views::step_choice(s.camera_mode, forward);
                changed.camera_mode = Some(s.camera_mode);
            }
            Setting::MaxFps => {
                let at = FRAME_LIMITS.iter().position(|l| MaxFps::from_str(l).is_ok_and(|m| m == s.max_fps));
                let next = cycle(at.unwrap_or(0), FRAME_LIMITS.len(), forward);
                if let Ok(limit) = MaxFps::from_str(FRAME_LIMITS[next]) {
                    s.max_fps = limit;
                    changed.max_fps = Some(limit);
                }
            }
            Setting::Metrics => {
                let at = METRICS.iter().position(|m| *m == s.show_metrics).unwrap_or(0);
                s.show_metrics = METRICS[cycle(at, METRICS.len(), forward)];
                changed.show_metrics = Some(s.show_metrics);
            }
            Setting::WindowMode => {
                let at = WINDOW_MODES.iter().position(|m| *m == s.window_mode).unwrap_or(0);
                s.window_mode = WINDOW_MODES[cycle(at, WINDOW_MODES.len(), forward)];
                changed.window_mode = Some(s.window_mode);
            }
            Setting::SmokeQuality => {
                s.smoke_quality = match s.smoke_quality {
                    SmokeQuality::Standard => SmokeQuality::High,
                    SmokeQuality::High => SmokeQuality::Standard,
                };
                changed.smoke_quality = Some(s.smoke_quality);
            }
            Setting::SmokeColorMode => {
                let steps = crate::settings::SmokeColorMode::ALL.len();
                s.smoke_color_mode = turn(s.smoke_color_mode, steps, forward, |mode| mode.next());
                changed.smoke_color_mode = Some(s.smoke_color_mode);
            }
            Setting::SmokeColor => {
                let steps = crate::settings::SMOKE_PALETTE.len();
                s.smoke_color = turn(s.smoke_color, steps, forward, |color| color.next());
                changed.smoke_color = Some(s.smoke_color);
            }
        }
        before != *s
    }
}

#[cfg(test)]
#[path = "options_tests.rs"]
mod tests;

#[path = "options_effective.rs"]
mod effective;
