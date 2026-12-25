//! Where the launcher finds things: the game beside it, the player's files, and the launcher's own choices (`launcher.toml`, next to
//! the game's config file).

use std::path::{Path, PathBuf};

use nfsmw_data::game::SPEC;

/// The game's program, which lies beside the launcher.
#[cfg(windows)]
const GAME_FILE: &str = "nfsmw.exe";
#[cfg(not(windows))]
const GAME_FILE: &str = "nfsmw";

/// A folder as the player knows it from their own system.
pub fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) { text.replace('/', "\\") } else { text }
}

/// Every place the launcher reads or writes.
#[derive(Debug, Clone)]
pub struct Paths {
    /// The game's config file.
    pub config: PathBuf,
    /// The launcher's own choices.
    pub launcher: PathBuf,
    pub logs: PathBuf,
    /// The game's program; it may not be there.
    pub game: PathBuf,
    /// The folder the launcher and the game are in.
    pub build: PathBuf,
}

impl Paths {
    /// `None` when this system has no folder for the player's settings.
    pub fn find() -> Option<Self> {
        let config = nfsmw_config::config_path()?;
        let build = std::env::current_exe().ok()?.parent()?.to_path_buf();
        Some(Self {
            launcher: config.with_file_name("launcher.toml"),
            logs: game_install::log_dir(&SPEC).unwrap_or_else(|| config.with_file_name("logs")),
            game: build.join(GAME_FILE),
            config,
            build,
        })
    }

    /// The folder new mods go to: the one the player chose, else `mods` next to the config file, which the game always reads.
    pub fn mods(&self, chosen: Option<&Path>) -> PathBuf {
        let own = || self.config.with_file_name(nfsmw_config::modding::policy::MODS_FOLDER);
        chosen.map_or_else(own, Path::to_path_buf)
    }
}
