//! The parts of the game's settings that a tool outside the game reads and writes too: which mods may load, what they are and need,
//! their settings, and where the other games are. The game uses these same functions, so both always agree about the config file.
//! Nothing here starts a mod or draws anything.

pub mod carbon_city;
pub mod modding;
pub mod settings;

/// The per-user config file (it may not exist yet).
pub fn config_path() -> Option<std::path::PathBuf> {
    game_install::config_file_path(&nfsmw_data::game::SPEC)
}
