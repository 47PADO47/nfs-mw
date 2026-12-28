//! The front end: the original FEng menu packages, the game flow around them (boot movies, the title screen, the
//! main menu, free roam, the pause menu) and the screens' own logic. The packages are run by `blackbox-feng` and
//! drawn by the shared presenter in `ui`. Spec: `docs/specs/frontend-menus.md`.

mod alias_menu;
mod blackboard;
mod browse;
mod camera_board;
mod camera_move;
mod camera_pose;
mod camera_rig;
mod captions;
mod car_card;
mod car_title;
mod career_screens;
pub(crate) use career_screens::{preview, rival_races};
mod career_settings;
// The challenge series screen (`docs/specs/challenge-series.md`); the world records its wins.
pub(crate) mod challenge_series;
mod confirm;
mod controller_remap;
mod controller_unplugged;
mod controls_layout;
mod controls_pages;
mod controls_screen;
mod credits;
mod disabled;
pub mod dump;
mod factory;
mod feature_presets;
mod flow;
pub(crate) mod graphics_options;
pub(crate) mod graphics_page;
pub(crate) mod graphics_switches;
mod icon_about;
mod icon_items;
mod icon_menu;
mod icon_strip;
mod icon_window;
mod ids;
// The ticket after a bust (`docs/specs/busted-sequence.md`); the flow opens it (`flow.rs`).
mod backdrop_light;
pub(crate) mod custom_race;
mod footer;
mod garage_scene;
mod garage_ui;
mod heat_meter;
mod infractions;
pub(crate) mod input_options;
mod jukebox;
// LAN play: the menu path, the lobby, the session HUD and the `NetFrontend` seam (`docs/specs/multiplayer/frontend.md`).
pub(crate) mod lan;
mod loading;
mod loading_tips;
mod logic;
mod look;
mod mod_options;
mod name_entry;
pub(crate) mod needs;
pub(crate) mod options;
mod options_about;
mod pending;
mod photo;
mod plugin;
mod plugin_keys;
mod pointer;
pub(crate) mod post_options;
mod post_race;
mod prompt_layout;
mod prompts;
mod pursuit_pages;
mod pursuit_results;
mod quick_play;
pub(crate) use quick_play::text::mode_icon;
mod quick_race;
pub(crate) mod renderer_options;
mod rewards;
mod room;
mod room_floor;
mod room_fx;
mod room_materials;
mod scene;
mod screens;
mod script;
mod scroll_bar;
mod scroller;
mod sound_rules;
mod splash;
mod stage;
mod stat_bars;
mod step_budget;
mod text_wrap;
mod widget_layout;
mod widget_menu;
// The shared option widgets. The advanced controls screen that uses them is not wired to its package yet.
#[allow(dead_code)]
mod widgets;
// The world map: opened from free roam with M, drawn by the devtools pass (`docs/specs/world-map.md`).
pub(crate) mod world_map;

#[cfg(test)]
mod bust_resume_tests;
#[cfg(test)]
mod capability_tests;
#[cfg(test)]
mod disabled_rows_tests;
#[cfg(test)]
mod exhaust_flames_tests;
#[cfg(test)]
mod flow_movie_tests;
#[cfg(test)]
mod garage_flow_tests;
#[cfg(test)]
mod garage_request_tests;
#[cfg(test)]
mod hud_layout_tests;
#[cfg(test)]
mod menu_rows_tests;
#[cfg(test)]
mod speed_units_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_style_tests;
#[cfg(test)]
mod upscale_tests;
#[cfg(test)]
mod vehicle_effects_tests;

pub use browse::Browse;
pub use camera_rig::CameraRig;
pub use flow::{Frontend, Start};
pub(crate) use garage_scene::{
    lock_blurb as garage_lock_blurb, quick_view as garage_quick_view, validate_selection as validate_garage_unlocks,
};
pub use logic::{Args, Category};
pub use look::Look;
pub use plugin::{FrontendPlugin, map_pointer_on_picture};
pub use scene::MenuScene;
pub(crate) use scene::garage::{GarageBackdrop, GarageStage};
#[cfg(test)]
pub(crate) use scene::{Pausable, PauseFlag};
pub use script::UiScript;

#[cfg(test)]
mod extra_options_tests;
