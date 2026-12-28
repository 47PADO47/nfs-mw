//! The NIS cutscene player of the world. A scene's camera track plays in place of the gameplay camera while the world
//! stands still, for the scene's clock. Spec: `docs/specs/nis-player.md` and `nis-player-2.md`.
//!
//! The scene's cars are driven from their animation channels: `cars.rs` reads the channels and their poses, and
//! `car_world.rs` gives them the player's and the traffic's cars each frame. Characters come next. The scene's event
//! sequence runs in `events.rs`, and what its events do (the flash, the overlay, a phone call, an effect) in `handlers.rs`.
//! The player is `player.rs`, its camera `camera.rs`, the console `command.rs`, and the world's side `world.rs`.
//! `car_world.rs` gives them the player's and the traffic's cars each frame. The characters (the actors of the arrest
//! scenes, skinned models driven by their clips) are in `characters.rs`, their light in `light.rs`. The player is
//! `player.rs`, its camera
//! `camera.rs`, the console `command.rs`, and the world's side `world.rs`.

#[cfg(test)]
mod arrest_scene_tests;
mod camera;
mod camera_motion;
mod capture;
mod car_events;
mod car_memory;
mod car_state;
mod car_world;
mod cars;
mod characters;
mod coast;
mod command;
mod cop_cars;
mod cop_wait;
mod events;
mod tyre_smoke;
pub(super) use events::SceneLighting;
mod flight;
mod handlers;
mod intro_grid;
mod kind;
mod landing;
mod light;
mod loading;
mod object_cues;
mod opening_crash;
mod player;
mod race_grid;
pub(super) mod report;
mod road_pose;
mod scene_list;
mod skin;
mod sprung;
mod world;

pub(super) use cars::Target;
pub(super) use command::nis_command;
pub(super) use kind::NisKind;
pub(super) use player::NisPlayer;
pub(super) use race_grid::{intro_grid, rolling_intro_grid};
