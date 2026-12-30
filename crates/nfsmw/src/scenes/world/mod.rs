//! The streamed city: a free-fly camera, or a car to drive with a chase camera.
mod ai;
pub(crate) mod ambient_fx;
pub(crate) mod bike_assist;
mod body_ground;
mod breaker_icons;
mod breaker_visuals;
mod camera_bike;
mod camera_choice;
mod camera_cycle;
mod camera_original;
mod camera_pose;
pub(crate) mod car_damage;
mod car_light_flares;
mod car_lights;
mod car_loader;
mod career;
pub(crate) use career::BinSnapshot;
mod cargo;
mod commands;
mod dash_feed;
mod day;
pub(crate) use day::DayClock;
mod detail;
mod detector;
#[cfg(test)]
mod determinism_tests;
pub(crate) mod drive;
mod drive_input;
mod effects;
mod entry;
mod entry_zones;
#[cfg(test)]
mod entry_zones_tests;
mod environment;
mod events;
mod exhaust;
mod explosion_fx;
mod extra_options;
mod extra_view;
pub(crate) mod feed;
mod finish_flares;
mod frame;
mod frame_systems;
mod full_cycle;
mod garage;
mod lamp_sensor;
mod mesh_animation;
mod pursuit_look;
pub(crate) use garage::career_preview_selection;
pub(crate) use garage::catalog as garage_catalog;
pub(crate) use garage::native_my_car_handle;
mod city_glow;
mod city_weather;
mod gps;
mod ground;
mod heli_wash;
mod hud;
mod hud_context;
mod hud_map_icons;
mod hud_marks;
mod hud_nav;
mod hud_pursuit;
#[cfg(test)]
mod installed_turn;
mod keys;
mod lighting;
mod lightning;
pub(crate) mod materials;
mod mod_hooks;
mod moment;
mod moment_cams;
pub mod moment_cams_world;
mod moment_world;
pub mod net;
#[cfg(feature = "multiplayer")]
pub mod net_client;
mod nis;
mod nitrous_screen;
mod photo_flash;
mod photo_shot;
pub mod players;
mod tail_light_trails;
pub(crate) mod texture_stream;
#[cfg(test)]
pub(crate) use ai::{ArrestFixture, handbrake, open_arrest_fixture};
use car_loader::load_car;
mod focus;
mod focus_feed;
mod grading_feed;
mod object_geometry;
mod open;
mod open_packs;
pub use open::WorldLoad;
pub use prepared::StartCars;
mod damage_effects;
mod environment_lights;
mod impact_effects;
mod local_lights;
#[cfg(test)]
mod performance_tests;
mod prepared;
#[cfg(test)]
mod prologue_scene_tests;
mod prop_effects;
mod props;
mod pursuit_trace;
mod race;
#[cfg(test)]
mod race_course_run_tests;
#[cfg(test)]
mod race_restart_tests;
mod racer_appearance;
mod readiness;
mod rear_view;
mod reflections;
mod reflections_visibility;
mod residency;
mod resident;
mod road;
mod rotor;
mod scene;
mod scene_effects;
mod scene_hud;
mod scene_space;
mod scenery_groups;
mod session_rules;
mod status_line;
pub(crate) mod time_trial;
pub(crate) use session_rules::{SessionRules, ViewSource};
mod car_environment;
mod carbon;
mod shadow_feed;
mod simulation;
mod sky;
mod sky_panorama;
mod sound;
mod space;
mod state_hash;
use state_hash::StateHasher;
mod speech_look;
mod speed_trails;
mod split;
mod start;
#[cfg(test)]
mod step_bench_tests;
mod story_movie;
mod sun;
mod teardown;
mod ui_panels;
mod update;
mod vehicle_effects;
mod visibility;
mod wet_reflections;
mod zone;

use anyhow::{Context, Result};
use blackbox_gfx::{FrameParams, Instance, RenderBackend};
use game_install::GameDir;
use glam::Vec3;
use nfsmw_data::car::physics::PhysicsData;
use nfsmw_data::world::{DEFAULT_TRACK, PropCatalog, Streamer, WorldIndex, load_global_textures};

use crate::input::ActionState;
use crate::settings::CameraMode;
use crate::viewer::Scene;
use crate::viewer::camera::{CameraCut, FlyCamera};
use drive::MarkerMeshes;
use residency::Residency;

pub struct Options {
    pub at: Option<[f32; 2]>,
    pub height: f32,
    pub heading: f32,
    pub pitch: f32,
    /// Where the fog is complete, in metres.
    pub fog_distance: f32,
    pub wait_for_load: bool,
    /// Drive a car from the start.
    pub drive: Option<DriveOptions>,
}

pub struct DriveOptions {
    /// Car folder (a unique prefix is enough), with a preset ride after a colon (`BMWM3GTRE46:M3GTRCAREERSTART`).
    pub car: String,
    /// A scripted driver (`--drive-script`).
    pub script: Option<String>,
}

/// Which camera is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    /// The free-fly camera.
    Fly,
    /// The chase camera behind the car.
    Chase,
}

pub struct WorldScene {
    extra: crate::extra_options::State,
    /// The F5 pursuit trace recorder (`pursuit_trace/`).
    pursuit_trace: pursuit_trace::PursuitTrace,
    detail: detail::DetailState,
    garage: crate::garage::Model,
    garage_open: bool,
    /// A tools overlay (F5, F8) is open; with the preference on, the world pauses as the testing pause does.
    overlay_open: bool,
    garage_backdrop: Option<crate::frontend::GarageBackdrop>,
    garage_exit: Option<nfsmw_data::gameplay::Placement>,
    audio_environment: Option<crate::audio::environment_context::EnvironmentMap>,
    common_sounds: Vec<crate::audio::CommonEvent>,
    sound_speedbreaker_active: bool,
    dir: GameDir,
    track: String,
    camera: FlyCamera,
    residency: Residency,
    /// Start position, for the ground estimate.
    start: [f32; 2],
    /// Height above the ground to place the camera at once the start area has loaded.
    start_height: f32,
    grounded: bool,
    wait_for_load: bool,
    fog_distance: f32,
    visible: Vec<Instance>,
    /// What the rear-view mirror sees: the same world, without the player's car.
    rear_visible: Vec<Instance>,
    car_environment: car_environment::CarEnvironment,
    shadow_feed: shadow_feed::ShadowFeed,
    original_shadows: bool,
    original_sky: bool,
    /// Night amount, moonlight share and cloud block for `surface_light` (`sky.rs`).
    moonlight: [f32; 3],
    colour_treatment: Option<blackbox_gfx::ColourTreatment>,
    time_of_day: Option<nfsmw_data::time_of_day::LightingBanks>,
    atmosphere: lighting::Clouds,
    /// The seven original gameplay views, from the install's `camerainfo` data.
    camera_environment: camera_original::Environment,
    original_camera: crate::viewer::camera::original::Timeline,
    camera_ground: blackbox_collision::ground_reference::GroundReferenceCache,
    original_player_step: Option<u32>,
    gain_map: Option<blackbox_gfx::RgbaImage>,
    breaker_visuals: breaker_visuals::Presentation,
    pursuit_look: pursuit_look::PursuitLook,
    reflection_faces: [Vec<Instance>; 6],
    reflection_scratch: reflections_visibility::Scratch,
    reflection_last: Option<reflections::CaptureStamp>,
    wet_road: wet_reflections::WetRoad,
    storm: lightning::Storm,
    race_sky: race::sky::RaceSky,
    city_weather: city_weather::CityWeather,
    /// How long the weather still moves while an open panel holds the world still, seconds.
    weather_settling: f32,
    /// Seconds since the scene started, for texture animations.
    clock: f32,
    environment_lights: environment_lights::EnvironmentLights,
    street_glows: Vec<local_lights::StreetGlow>,
    fixture_emission: local_lights::Emission,
    local_scratch: local_lights::Scratch,
    searchlight: local_lights::searchlight::Searchlight,
    sun: sun::Sun,
    /// The day-night clock: the hour of day, the sun for it and the lights.
    day: day::DayClock,
    night_headlights_restore: Option<bool>,
    /// The aspect ratio the physics camera uses (set by each frame).
    physics_aspect: f32,
    /// The aspect ratio of the last frame drawn (`frame.rs`), for the HUD's camera (`camera_choice.rs`).
    drawn_aspect: f32,
    /// The HUD's events of the frame (`feed/hud.rs`).
    hud_feed: feed::HudFeed,
    /// The one fixed timeline of the player, the traffic and the object contacts (see `update_simulation`).
    physics_clock: drive::FixedClock,
    speedbreaker_clock: drive::SpeedbreakerClock,
    view: View,
    pending_car: Option<start::PendingCar>,
    /// Models read behind the loading screen for the cars this start puts on the road (`prepared.rs`).
    prepared_cars: prepared::PreparedCars,
    /// The players' cars; the lead (player 1) is the only one outside co-op (`players/`, ADR 0010).
    players: players::Players,
    /// The world's car render keys, shared with the traffic models it uploads (keys.rs).
    car_keys: std::rc::Rc<keys::CarKeys>,
    /// The rules a multiplayer session changes; the defaults are single player's (`session_rules.rs`).
    rules: session_rules::SessionRules,
    /// Computer-driven cars, when the track has a road network.
    traffic: Option<ai::TrafficWorld>,
    /// The roads the Custom map draws, built from the traffic's road network when the world opened (`hud/map_roads`).
    map_roads: Option<crate::hud::MapRoadsHandle>,
    /// Minimap blips that do not come from the traffic: the race starts and the interiors, made once at open
    /// (`hud::static_blips`). Nothing clears this list, so a later addition stays until it is removed here.
    pub map_blips: Vec<crate::hud::MapBlip>,
    /// The races, their triggers and their opponents, when the install's gameplay data could be read.
    /// The icons of the race starts with the race each marks; which show is decided each frame (`hud.rs`).
    race_starts: Vec<(usize, crate::hud::MapBlip)>,
    gameplay: Option<std::sync::Arc<nfsmw_data::gameplay::GameplayData>>,
    /// The race being run, if any (`race/`).
    race: Option<race::RaceSession>,
    trial_model: Option<Box<time_trial::Model>>,
    drive_preset: Option<String>,
    /// The fade to black of the prologue's breakdown (`race/chase_fade.rs`).
    screen_fade: race::chase_fade::ScreenFade,
    /// An unattended race run: the race the command line asked for, the autopilot, the race trace and the tick count
    /// (`race/unattended.rs`). It does nothing unless the run was started with its options.
    unattended: race::Unattended,
    /// A race to start as soon as the car is there (a quick race asked for it, `queue_race`).
    queued_race: Option<(String, race::RaceOptions)>,
    /// The race, options and course `queued_race` runs again when the post-race screen's Restart queued it: it starts as
    /// a restart, past its intro (`race/restart.rs`).
    queued_again: Option<race::RestartKit>,
    /// The two players of the split-screen race `queued_race` starts (`race/split.rs`); `None` for a one-player race.
    queued_split: Option<SplitSetup>,
    /// The network seats racing as people beside the lead, in grid order: racer `n + 1` is `race_people[n]`
    /// (`players/race.rs`). Empty outside a race with remote players.
    race_people: Vec<players::PlayerId>,
    /// The next race stages on the grid and waits for [`WorldScene::release_staged_race`] instead of counting down by
    /// itself (`race/hold.rs`). A server sets it before it starts the session's race.
    race_hold: bool,
    /// Nobody drives the lead's car in the next race (a dedicated server's idle car): it stands on the grid as a
    /// computer racer, so the race does not wait for it (`race/hold.rs`).
    race_lead_idle: bool,
    /// The split-screen match being played: the second player's actions and camera (`split/`).
    split: Option<split::SplitState>,
    /// The bottom half's draw list and cut, for a split-screen race or co-op (`split/view.rs`).
    second_view: split::SecondView,
    /// Each co-op guest's actions this frame; the lead reads the frame's own input (`players/inputs.rs`).
    inputs: players::inputs::Inputs,
    /// The co-op session in play (`players/coop.rs`); `None` outside co-op.
    coop: Option<players::coop::CoopSession>,
    /// A co-op session the front end asked for, started on the next frame.
    queued_coop: Option<players::coop::CoopSetup>,
    /// Co-op ends on the next frame, when the front end's End Co-op asked for it (`players/coop.rs`).
    end_coop_queued: bool,
    /// What the mods set about the races and what they can read of them (`race/mods.rs`).
    race_mods: race::mods::RaceMods,
    /// Minimap blips the mods placed (`bb.map`), set each frame by the mods' systems and merged after `map_blips`.
    pub mod_blips: Vec<crate::hud::MapBlip>,
    /// The effects of the nitrous variant the player chose, if it is a mod's (`scene_effects.rs`), and the follower of the
    /// burn that fades its screen effects.
    nitrous_fx: Option<std::sync::Arc<blackbox_modding::content::NitrousProfile>>,
    /// The colour grading of the variant the player chose and what picks its grade each frame (`grading_feed.rs`).
    grading: grading_feed::GradingFeed,
    /// The loops of the wind variant the player chose, if it is a mod's (`scene_effects.rs`): the car's sound plays them.
    wind_fx: Option<std::sync::Arc<blackbox_modding::content::WindProfile>>,
    nitrous_screen: nitrous_screen::NitrousScreen,
    /// The career being played, if any, and what it asks of the front end (`career/`).
    career: career::WorldCareer,
    /// The scenery groups switched on (`scenery_groups.rs`); the career opens and closes the region gates through it.
    scenery_groups: scenery_groups::SceneryGroups,
    /// The entry zones (auto shops, safe houses, race starts) and the interact card (`entry.rs`).
    entry: entry::Entry,
    /// The `traffic`, `cop_share` settings as last told, and a count typed in the console that replaces them.
    traffic_setting: crate::settings::TrafficSettings,
    lamp_meshes: Option<ai::LampMeshes>,
    traffic_manual: Option<usize>,
    /// The car last driven, for `drive` without a name.
    last_car: String,
    /// How the cops describe the car being driven (`speech_look.rs`).
    speech_look: std::cell::RefCell<speech_look::Cache>,
    /// Car physics data, road grips and the gameplay database.
    physics: PhysicsData,
    tire_effects: [bool; 2],
    vehicle_effects: [bool; 2],
    speed_trail_style: crate::settings::SpeedTrailStyle,
    exhaust_flames: bool,
    spark_style: crate::settings::SparkStyle,
    smoke_quality: crate::settings::SmokeQuality,
    /// The tire smoke variant the player chose, if it is a mod's (`scene_effects.rs`).
    tire_smoke_variant: Option<std::sync::Arc<blackbox_modding::content::TireSmokeProfile>>,
    /// The skid mark variant the player chose, if it is a mod's (`scene_effects.rs`).
    skid_marks_variant: Option<std::sync::Arc<blackbox_modding::content::SkidMarksProfile>>,
    /// The splashes of the rain on the road, when the player chose a mod's variant (`effects/rain_splash.rs`).
    rain_splash: effects::rain_splash::RainSplash,
    /// The panoramic sky of the sky variant the player chose, if it is a mod's (`sky_panorama.rs`).
    panorama: sky_panorama::PanoramaSky,
    panorama_profile: Option<std::sync::Arc<blackbox_modding::content::SkyProfile>>,
    rain: crate::weather::rain::Rain,
    /// The wind each player view hands to the scenery sway (`docs/specs/scenery-sway.md`).
    wind: crate::weather::wind::Wind,
    /// The petrol station's explosion effect, started by the scenery physics.
    explosions: explosion_fx::ExplosionFx,
    /// The helicopter's rotor wash on the ground (`heli_wash.rs`).
    heli_wash: heli_wash::HeliWash,
    /// The flares at the running race's finish line (`finish_flares.rs`).
    finish_flares: finish_flares::FinishFlares,
    ambient_fx: ambient_fx::AmbientFx,
    mesh_animations: mesh_animation::MeshAnimations,
    object_fx: prop_effects::ObjectFx,
    car_damage_fx: damage_effects::DamageEffects,
    impact_fx: impact_effects::ImpactEffects,
    /// The physics clock multiplier (Extra Options `GameSpeed`).
    tuning: crate::settings::WorldTuning,
    car_shading: crate::settings::CarShading,
    shadow_quality: blackbox_gfx::ShadowQuality,
    /// `debug collisions` is on: the car's contact points are drawn.
    markers_on: bool,
    /// The meshes of the contact markers, uploaded the first time they are asked for.
    marker_meshes: Option<MarkerMeshes>,
    /// The GPS route to a point on the road, and the arrow that shows it.
    guide: gps::Guide,
    /// The free camera jumped (a new scene, the camera toggle, `goto`, the start settling on the ground).
    cut: CameraCut,
    /// When the car started waiting for a road (no physics while it waits).
    waiting_since: Option<drive_input::RoadWait>,
    /// The gameplay camera the setting picked; only used while driving.
    camera_mode: CameraMode,
    /// The extra camera view a mod registered, when the setting picked one (`extra_view.rs`).
    extra_view: extra_view::ExtraViewState,
    /// The cop health bars: their state, the bars of the last step and their texture (`effects/cop_health.rs`).
    cop_health: effects::cop_health::CopHealthBars,
    /// The cinematic moment of a pursuit breaker, when one plays (`moment.rs`).
    moment: moment::Moment,
    /// The game moment cameras: the pursuit-start, jump and crash shots (`moment_cams_world.rs`).
    moment_shots: moment_cams_world::MomentShots,
    /// The NIS cutscene player: the camera of a cutscene scene while it plays (`nis/`).
    nis: nis::NisPlayer,
    /// The movie the world plays over its view, and the tutorials seen (`story_movie.rs`).
    story_movie: story_movie::StoryMovie,
    /// The camera of the win photo while the post-race screen shows it (`photo_shot.rs`).
    photo_shot: Option<photo_shot::PhotoShot>,
    /// The pursuit breakers' minimap icons (`breaker_icons.rs`).
    breaker_icons: breaker_icons::BreakerIcons,
    /// The multiplayer client this world runs for, if any (`net_client/`): the server owns its rules.
    #[cfg(feature = "multiplayer")]
    net_client: Option<net_client::ClientMode>,
}

/// Leaving the free camera more than this far (metres) from the car brings the car to the camera.
const FLOWN_AWAY: f32 = 25.0;

const CLEAR: [f32; 3] = [0.55, 0.63, 0.72];

pub(crate) use race::base_skill;
pub(crate) use race::scene_report::report_json as nis_report_json;
/// The car `drive` picks when none was named.
pub use race::{MAX_RACERS, RaceOptions, SplitSetup};

pub const DEFAULT_CAR: &str = "BMWM3GTR";
