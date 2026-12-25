//! Category layout for the option screens.
use super::hd_options::HdSetting;
use super::hud_options::HudSetting;
use super::player_row_options::PlayerRow;
use super::rider_options::RiderSetting;
use super::{LABEL_TRANSMISSION, Row, Setting, Title, row};
use crate::frontend::graphics_options::GraphicsSetting;
use crate::frontend::input_options::InputSetting;
use crate::frontend::logic::Category;
use crate::frontend::post_options::PostSetting;
use crate::frontend::renderer_options::RendererSetting;
use crate::settings::MinimapContext;
use crate::settings::game_moments::MomentKind;
use blackbox_gfx::Capabilities;

/// The original's Rearview Mirror row title (`OPT_GAMEPLAY_REARVIEW`).
const LABEL_REARVIEW: u32 = 0x85A6_CE05;
/// The original's Camera row title.
const LABEL_CAMERA: u32 = 0xF6CC_DC5F;
/// The original's Game Moment Camera row title.
const LABEL_GAME_MOMENT_CAMERA: u32 = 0xF26A_5CBF;

/// The rows of a category on a renderer with these capabilities. A row the renderer cannot do (the temporal
/// upscalers' quality mode) is left out; ray tracing is always listed, dimmed and reading "Unavailable" on a
/// renderer without it, so that the player can see it exists. Dependencies of supported options can be dimmed too.
pub fn rows(category: Category, caps: &Capabilities) -> Vec<Row> {
    let renderer_row = |setting: RendererSetting| row(Setting::Renderer(setting), setting.title());
    let offered = |setting: RendererSetting| setting.shown(caps).then(|| renderer_row(setting));
    match category {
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
        ],
        Category::Video => vec![row(Setting::WindowMode, Title::Key("options-window-mode"))]
            .into_iter()
            .chain(offered(RendererSetting::Renderer))
            .chain(offered(RendererSetting::GraphicsApi))
            .chain([
                row(Setting::Vsync, Title::Label(0x6CEB_9CB6)),
                row(Setting::MaxFps, Title::Key("options-frame-limit")),
                row(Setting::Graphics(GraphicsSetting::Style), GraphicsSetting::Style.title()),
                row(Setting::Graphics(GraphicsSetting::Quality), GraphicsSetting::Quality.title()),
                row(Setting::AdvancedGraphics, Title::Key("options-advanced-graphics")),
                row(Setting::RenderScale, Title::Key("options-render-scale")),
                row(Setting::Upscaler, Title::Key("options-upscaler")),
            ])
            .chain(offered(RendererSetting::UpscaleQuality))
            .chain([row(Setting::UpscaleSharpness, Title::Key("options-sharpening"))])
            .chain(offered(RendererSetting::FrameGeneration))
            .chain(
                PostSetting::ALL
                    .into_iter()
                    .filter(|setting| matches!(setting, PostSetting::Aa | PostSetting::MotionBlur))
                    .map(|setting| row(Setting::Post(setting), setting.title())),
            )
            .chain([renderer_row(RendererSetting::RayTracing)])
            .chain(
                GraphicsSetting::ALL
                    .into_iter()
                    .filter(|setting| {
                        matches!(
                            setting,
                            GraphicsSetting::Hdr
                                | GraphicsSetting::ShadowPreset
                                | GraphicsSetting::ReflectionPreset
                                | GraphicsSetting::WorldDetail
                                | GraphicsSetting::CarGeometry
                                | GraphicsSetting::TextureFiltering
                                | GraphicsSetting::AmbientOcclusion
                        ) && setting.shown(caps)
                    })
                    .flat_map(|setting| {
                        [
                            Some(row(Setting::Graphics(setting), setting.title())),
                            (setting == GraphicsSetting::CarGeometry)
                                .then(|| row(Setting::TrafficPreset, Title::Key("options-traffic-range-preset"))),
                        ]
                        .into_iter()
                        .flatten()
                    }),
            )
            .chain([
                row(Setting::TireSmoke, Title::Key("options-tire-smoke")),
                row(Setting::SmokeQuality, Title::Key("options-smoke-quality")),
                row(Setting::SmokeColorMode, Title::Key("options-smoke-color-mode")),
                row(Setting::SmokeColor, Title::Key("options-smoke-color")),
                row(Setting::SkidMarks, Title::Key("options-skid-marks")),
                row(Setting::CollisionSparks, Title::Key("options-collision-sparks")),
                row(Setting::SpeedTrails, Title::Key("options-speed-trails")),
                row(Setting::SpeedTrailStyle, Title::Key("options-speed-trail-style")),
                row(Setting::ExhaustFlames, Title::Key("options-exhaust-flames")),
                row(Setting::CustomFonts, Title::Key("options-custom-fonts")),
                row(Setting::Hd(HdSetting::Fonts), HdSetting::Fonts.title()),
                row(Setting::Hd(HdSetting::Cursor), HdSetting::Cursor.title()),
                row(Setting::Hd(HdSetting::Movies), HdSetting::Movies.title()),
                row(Setting::Metrics, Title::Key("options-performance-overlay")),
            ])
            .collect(),
        Category::Gameplay => gameplay(),
        Category::Player => vec![
            row(Setting::Transmission, Title::Label(LABEL_TRANSMISSION)),
            row(Setting::Camera, Title::Label(LABEL_CAMERA)),
            player_row(PlayerRow::Gauges),
            player_row(PlayerRow::RaceInformation),
            player_row(PlayerRow::SplitTime),
            player_row(PlayerRow::Score),
            player_row(PlayerRow::Leaderboard),
        ],
        Category::Controls => {
            InputSetting::ALL.into_iter().map(|setting| row(Setting::Input(setting), setting.title())).collect()
        }
        // The rows of the Mods page are the mods' own (`bb.menus`), read from the bridge by `widget_menu.rs`.
        Category::Mods => Vec::new(),
        Category::CustomRace => crate::frontend::custom_race::options::rows()
            .into_iter()
            .map(|custom| row(Setting::Custom(custom), Title::Label(custom.title())))
            .collect(),
        // The HUD page: one row per `[custom_hud]` key, the map's orientation, then the speed units after it
        // (docs/specs/custom-hud/menus.md, section 4).
        Category::Hud => HudSetting::ALL
            .into_iter()
            .flat_map(|setting| {
                let units = (setting == HudSetting::MapOrientation)
                    .then(|| row(Setting::SpeedUnits, Title::Key("options-speed-units")));
                [Some(row(Setting::CustomHud(setting), setting.title())), units].into_iter().flatten()
            })
            .collect(),
        // The Discord Rich Presence toggles (`discord/`); the others are dimmed while Discord is off.
        Category::Discord => vec![
            row(Setting::Discord, Title::Key("options-discord-presence")),
            row(Setting::DiscordTimePlayed, Title::Key("options-discord-time-played")),
            row(Setting::DiscordJoin, Title::Key("options-discord-join")),
        ],
    }
}

/// The Gameplay page: its rows. The rider's gear has none: it is bought in a bike's shop (`garage/rider_gear`) or set from the
/// developer tools; the Rider Gear switch is the only row it keeps.
pub(super) fn gameplay() -> Vec<Row> {
    let mut rows = vec![
        row(Setting::HudLayout, Title::Key("options-hud-layout")),
        // The whole HUD at once [ours]; the original only switches its parts (the Player page).
        row(Setting::Hud, Title::Key("options-show-hud")),
        row(Setting::UiStyle, Title::Key("options-hud-style")),
        row(Setting::CustomHudSkin, Title::Key("options-custom-hud-skin")),
        row(Setting::UiTheme, Title::Key("options-hud-theme")),
        row(Setting::SpeedUnits, Title::Key("options-speed-units")),
        // The rider's rows come early, within a scroll of the top: the gear switch, the three riding styles (one per class of
        // bike) and the fingers on the levers (`rider_options.rs`).
        row(Setting::RiderGear, Title::Key("options-rider-gear")),
    ];
    rows.extend(RiderSetting::ALL.into_iter().map(|setting| row(Setting::Rider(setting), setting.title())));
    rows.extend([
        row(Setting::ContextMinimap(MinimapContext::FreeRoam), Title::Key("options-free-roam-map-mode")),
        row(Setting::ContextMinimap(MinimapContext::Race), Title::Key("options-race-map-mode")),
        player_row(PlayerRow::CarDamage),
        row(Setting::RearViewMirror, Title::Label(LABEL_REARVIEW)),
        row(Setting::Autosave, Title::Key("options-autosave")),
        row(Setting::BootToMenu, Title::Key("options-boot-to-menu")),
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
        // The same row as the Player page's, so the camera can be switched from the pause menu's gameplay options too.
        row(Setting::Camera, Title::Label(LABEL_CAMERA)),
        // The general game options live here; the original has no label that names the language row.
        row(Setting::Language, Title::Key("options-language")),
    ]);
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
