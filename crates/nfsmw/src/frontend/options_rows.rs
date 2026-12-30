//! Category layout for the option screens.
use super::hud_options::HudSetting;
use super::player_row_options::PlayerRow;
use super::rider_options::RiderSetting;
use super::{LABEL_TRANSMISSION, Row, Setting, Title, row};
use crate::frontend::input_options::InputSetting;
use crate::frontend::logic::Category;
use crate::settings::game_moments::MomentKind;
use crate::settings::{MinimapContext, UiStyle};
use blackbox_gfx::Capabilities;

/// The original's Rearview Mirror row title (`OPT_GAMEPLAY_REARVIEW`).
const LABEL_REARVIEW: u32 = 0x85A6_CE05;
/// The original's Camera row title.
const LABEL_CAMERA: u32 = 0xF6CC_DC5F;
/// The original's map row titles (`OPT_GAMEPLAY_EXPLORING_MINIMAP`, `OPT_GAMEPLAY_RACING_MINIMAP`).
const LABEL_FREE_ROAM_MAP: u32 = 0xC626_9082;
const LABEL_RACE_MAP: u32 = 0x9FA5_EC9E;
/// The original's Units row title (`OPT_GAMEPLAY_UNITS`).
const LABEL_UNITS: u32 = 0x01E1_9173;
/// The original's Game Moment Camera row title.
const LABEL_GAME_MOMENT_CAMERA: u32 = 0xF26A_5CBF;

/// The rows of a category on a renderer with these capabilities. A row the renderer cannot do (the temporal
/// upscalers' quality mode) is left out; ray tracing is always listed, dimmed and reading "Unavailable" on a
/// renderer without it, so that the player can see it exists. Dependencies of supported options can be dimmed too.
pub fn rows(category: Category, caps: &Capabilities, style: UiStyle) -> Vec<Row> {
    let mut rows = match category {
        Category::Audio => vec![
            row(Setting::MasterVolume, Title::Label(0x2678_2C3E)),
            row(Setting::SfxVolume, Title::Label(0xFD48_7543)),
            row(Setting::EngineVolume, Title::Label(0xA2B1_F888)),
            row(Setting::MenuMusicVolume, Title::Label(0x418E_681D)),
            row(Setting::GameMusicVolume, Title::Key("options-game-music-volume")),
            // The speech volume is the police dispatch's radio, so the row says so (`speech_volume` keeps its key).
            row(Setting::SpeechVolume, Title::Key("options-police-dispatch-volume")),
            player_row(PlayerRow::InteractiveMusic),
            player_row(PlayerRow::EaTrax),
            row(Setting::AudioOutput, Title::Key("options-audio-output")),
            row(Setting::SpeakerTest, Title::Key("options-speaker-test")),
            row(Setting::MovieSurround, Title::Key("options-movie-surround")),
            row(Setting::OpenMusic, Title::Key("options-music-folder")),
            row(Setting::ChooseMusic, Title::Key("options-choose-music")),
            row(Setting::ForgetMusic, Title::Key("options-forget-music")),
        ],
        Category::Video => super::video_rows::first(caps),
        Category::VideoAdvanced => super::video_rows::advanced(caps),
        Category::Gameplay => gameplay(style),
        Category::Player => player(style),
        Category::Controls => {
            InputSetting::ALL.into_iter().map(|setting| row(Setting::Input(setting), setting.title())).collect()
        }
        // The rows of the Mods page are the mods' own (`bb.menus`), read from the bridge by `widget_menu.rs`.
        Category::Mods => Vec::new(),
        Category::CustomRace => crate::frontend::custom_race::options::rows()
            .into_iter()
            .map(|custom| row(Setting::Custom(custom), custom.title()))
            .collect(),
        Category::Hud if style == UiStyle::Original => Vec::new(),
        Category::Hud if style == UiStyle::Custom => custom_hud(),
        // Keep the existing HUD page and its order in Remastered.
        Category::Hud => HudSetting::ALL
            .into_iter()
            .flat_map(|setting| {
                let units = (setting == HudSetting::MapOrientation)
                    .then(|| row(Setting::SpeedUnits, Title::Label(LABEL_UNITS)));
                [Some(row(Setting::CustomHud(setting), setting.remastered_title())), units].into_iter().flatten()
            })
            .collect(),
        // The Discord Rich Presence toggles (`discord/`); the others are dimmed while Discord is off.
        Category::Discord => vec![
            row(Setting::Discord, Title::Key("options-discord-presence")),
            row(Setting::DiscordTimePlayed, Title::Key("options-discord-time-played")),
            row(Setting::DiscordJoin, Title::Key("options-discord-join")),
        ],
    };
    if !cfg!(windows) {
        rows.retain(|row| !matches!(row.setting, Setting::AudioOutput | Setting::SpeakerTest));
    }
    match (category, style) {
        (Category::Audio, UiStyle::Custom) => rows.extend([hud(HudSetting::Sounds), hud(HudSetting::HudVolume)]),
        (Category::CustomRace, UiStyle::Custom) if crate::frontend::custom_race::state::with(|s| s.split.on) => {
            rows.push(row(Setting::HudLayout, Title::Key("options-split-layout")));
        }
        (Category::Controls, UiStyle::Original | UiStyle::Custom) => rows.push(hud(HudSetting::Haptics)),
        _ => {}
    }
    rows
}

fn hud(setting: HudSetting) -> Row {
    row(Setting::CustomHud(setting), setting.title())
}

fn player(style: UiStyle) -> Vec<Row> {
    let mut rows = vec![
        row(Setting::Transmission, Title::Label(LABEL_TRANSMISSION)),
        row(Setting::Camera, Title::Label(LABEL_CAMERA)),
    ];
    if style != UiStyle::Remastered {
        rows.extend([
            hud(HudSetting::CameraShake),
            hud(HudSetting::FovIntensity),
            row(Setting::SpeedUnits, Title::Label(LABEL_UNITS)),
        ]);
    }
    rows.push(player_row(PlayerRow::Gauges));
    if style != UiStyle::Custom {
        rows.push(player_row(PlayerRow::RaceInformation));
    }
    rows.extend([player_row(PlayerRow::SplitTime), player_row(PlayerRow::Score)]);
    if style != UiStyle::Custom {
        rows.push(player_row(PlayerRow::Leaderboard));
    }
    if style == UiStyle::Original {
        rows.extend(map_rows());
    }
    rows
}

fn map_rows() -> [Row; 2] {
    [
        row(Setting::ContextMinimap(MinimapContext::FreeRoam), Title::Label(LABEL_FREE_ROAM_MAP)),
        row(Setting::ContextMinimap(MinimapContext::Race), Title::Label(LABEL_RACE_MAP)),
    ]
}

fn custom_hud() -> Vec<Row> {
    use HudSetting::*;
    let [roam, race] = map_rows();
    vec![
        hud(Preset),
        hud(Scale),
        hud(Opacity),
        hud(TextSize),
        row(Setting::UiTheme, Title::Key("options-accent")),
        hud(MapMode),
        roam,
        race,
        hud(MapZoom),
        hud(MapOpacity),
        hud(Guidance),
        hud(RaceInfo),
        player_row(PlayerRow::RaceInformation),
        player_row(PlayerRow::Leaderboard),
        hud(PursuitInfo),
        hud(FreeRoamExtras),
        hud(WorldMarkers),
        hud(AdvancedTelemetry),
        hud(Notifications),
        hud(Palette),
        hud(HighContrast),
        hud(MotionReduction),
    ]
}

/// The Gameplay page: its rows. The rider's gear has none: it is bought in a bike's shop (`garage/rider_gear`) or set from the
/// developer tools; the Rider Gear switch is the only row it keeps.
fn gameplay(style: UiStyle) -> Vec<Row> {
    let style_row = row(Setting::UiStyle, Title::Key("options-hud-style"));
    let show = row(Setting::Hud, Title::Key("options-show-hud"));
    let layout = row(Setting::HudLayout, Title::Key("options-hud-layout"));
    let skin = row(Setting::CustomHudSkin, Title::Key("options-custom-hud-skin"));
    let mut rows = match style {
        UiStyle::Original => vec![style_row, show, layout, skin],
        UiStyle::Custom => vec![style_row, show],
        UiStyle::Remastered => vec![
            row(Setting::HudLayout, Title::Key("options-remastered-layout")),
            show,
            row(Setting::UiStyle, Title::Key("options-remastered-style")),
            row(Setting::CustomHudSkin, Title::Key("options-remastered-skin")),
            row(Setting::UiTheme, Title::Key("options-hud-theme")),
            row(Setting::SpeedUnits, Title::Label(LABEL_UNITS)),
        ],
    };
    rows.push(row(Setting::RiderGear, Title::Key("options-rider-gear")));
    rows.extend(RiderSetting::ALL.into_iter().map(|setting| row(Setting::Rider(setting), setting.title())));
    if style == UiStyle::Remastered {
        rows.extend([
            row(Setting::ContextMinimap(MinimapContext::FreeRoam), Title::Key("options-remastered-free-map")),
            row(Setting::ContextMinimap(MinimapContext::Race), Title::Key("options-remastered-race-map")),
        ]);
    }
    rows.extend([
        player_row(PlayerRow::CarDamage),
        row(Setting::RearViewMirror, Title::Label(LABEL_REARVIEW)),
        row(Setting::Autosave, Title::Key("options-autosave")),
        row(Setting::BootToMenu, Title::Key("options-boot-to-menu")),
        row(Setting::Ug2Bonus, Title::Key("options-ug2-bonus")),
        // The original's switch, then the kinds it covers [ours], dimmed while it is off.
        row(Setting::GameMomentCamera, Title::Label(LABEL_GAME_MOMENT_CAMERA)),
        moment_row(MomentKind::Breakers),
        moment_row(MomentKind::Pursuit),
        moment_row(MomentKind::Jumps),
        moment_row(MomentKind::Crashes),
        row(Setting::TrafficLights, Title::Key("options-traffic-lights")),
        row(Setting::TurnSignals, Title::Key("options-turn-signals")),
        row(Setting::CopHealthBars, Title::Key("options-cop-health-bars")),
        row(Setting::AirControl, Title::Key("options-air-control")),
    ]);
    if style == UiStyle::Remastered {
        rows.push(row(Setting::Camera, Title::Label(LABEL_CAMERA)));
    }
    rows.push(row(Setting::Language, Title::Key("options-language")));
    // The Free Roam world: only while a mod provides a second world.
    rows.extend(super::world::offered().then(|| row(Setting::World, Title::Key("options-world"))));
    rows
}

fn player_row(setting: PlayerRow) -> Row {
    row(Setting::Player(setting), setting.title())
}

/// The row of one kind of game moment.
fn moment_row(kind: MomentKind) -> Row {
    row(Setting::GameMoment(kind), Title::Key(kind.title_key()))
}
