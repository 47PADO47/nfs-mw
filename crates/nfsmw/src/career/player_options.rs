//! The settings of one career: `options.toml` next to its profile file (`docs/specs/career-player-options.md`). It is
//! written once when the career is new, or when a save of the original game is loaded for the first time; a career
//! without the file keeps using the player's own settings.
//!
//! The file has the form of the config file, so it is read and written by the same code (`settings/file.rs`,
//! `settings/write.rs`), limited to the keys of [`Partial::career_keys`].

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use nfsmw_career::save::{PlayerOptions, ProfileSave};

use super::ProfileDir;
use crate::settings::game_moments::GameMoments;
use crate::settings::player_rows::{PlayerRows, SplitTime};
use crate::settings::{CameraMode, MinimapMode, Partial, SpeedUnits, Transmission};

/// The file's name in the folder of the profile.
const FILE_NAME: &str = "options.toml";

impl ProfileDir {
    /// The settings file of `alias`. Does not create it, and does not check that it exists.
    pub fn options_path(&self, alias: &str) -> Result<PathBuf> {
        let mods = self.mod_data_dir(alias)?;
        // Imported and command-line aliases can include dots. The profile itself is named after its alias.
        if alias.trim_end_matches(['.', ' ']).eq_ignore_ascii_case(FILE_NAME) {
            return Ok(mods.with_file_name("player-options.toml"));
        }
        Ok(mods.with_file_name(FILE_NAME))
    }
}

/// Gives the new career `alias` the original's settings for a new profile, in the units the player uses. A file that
/// cannot be written leaves the career on the player's own settings.
pub fn create(profiles: &ProfileDir, alias: &str) {
    create_in(profiles, alias, crate::settings::units_in_use());
}

fn create_in(profiles: &ProfileDir, alias: &str, units: Option<SpeedUnits>) {
    let options = new_options(units, crate::i18n::current().is_english());
    let written = profiles.options_path(alias).and_then(|path| replace(&path, options));
    if let Err(e) = written {
        log::warn!("the career {alias} uses the general settings: {e:#}");
    }
}

/// The original's options for a new profile. Its units follow the language; here they do so only for a player who has set
/// nothing yet.
fn new_options(units: Option<SpeedUnits>, english: bool) -> PlayerOptions {
    let original = PlayerOptions::new_profile(english);
    PlayerOptions { metric: units.map_or(original.metric, |units| units == SpeedUnits::Metric), ..original }
}

/// Takes over the options kept in `profile`, a save of the original game that this build has no copy of yet. A settings
/// file that is already there stays as it is.
pub fn import(profiles: &ProfileDir, alias: &str, profile: &[u8]) -> Result<()> {
    let path = profiles.options_path(alias)?;
    if path.exists() || profiles.path(alias).exists() {
        return Ok(());
    }
    let save = ProfileSave::parse(profile).context("reading the profile file")?;
    replace(&path, save.player_options())
}

/// The settings kept at `path`; `None` without a file, or with one that cannot be read.
pub fn read(path: &Path) -> Option<Partial> {
    if !path.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(path)
        .map_err(anyhow::Error::from)
        .and_then(|text| text.parse::<toml::Table>().map(|_| text).map_err(anyhow::Error::from));
    match text {
        Ok(text) => Some(crate::settings::file::parse(&text, &path.display().to_string()).career_keys()),
        Err(e) => {
            log::warn!("the career uses the general settings, {} cannot be read: {e}", path.display());
            None
        }
    }
}

/// Writes a whole new file over whatever a deleted career of the same name left.
fn replace(path: &Path, options: PlayerOptions) -> Result<()> {
    let text = crate::settings::write::merge("", &layer(options))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

/// The original's options as settings of this build.
fn layer(options: PlayerOptions) -> Partial {
    Partial {
        camera_mode: Some(camera(options.camera)),
        transmission: Some(match options.manual_transmission {
            true => Transmission::Manual,
            false => Transmission::Automatic,
        }),
        rear_view_mirror: Some(options.rear_view_mirror),
        speed_units: Some(match options.metric {
            true => SpeedUnits::Metric,
            false => SpeedUnits::Imperial,
        }),
        free_roam_map_mode: Some(map_mode(options.free_roam_map)),
        race_map_mode: Some(map_mode(options.race_map)),
        game_moments: Some(GameMoments { camera: options.game_moments, ..GameMoments::default() }),
        player_rows: Some(PlayerRows {
            gauges: options.gauges,
            race_information: options.race_information,
            score: options.score,
            leaderboard: options.leaderboard,
            split_time: SplitTime::ALL.get(usize::from(options.split_time)).copied().unwrap_or_default(),
            car_damage: options.car_damage,
        }),
        ..Partial::default()
    }
}

fn camera(value: u8) -> CameraMode {
    match value {
        0 => CameraMode::Bumper,
        1 => CameraMode::Hood,
        3 => CameraMode::Far,
        4 => CameraMode::SuperFar,
        5 => CameraMode::Drift,
        6 => CameraMode::Pursuit,
        _ => CameraMode::Close,
    }
}

fn map_mode(value: u8) -> MinimapMode {
    match value {
        1 => MinimapMode::Rotating,
        2 => MinimapMode::Off,
        _ => MinimapMode::Fixed,
    }
}

#[cfg(test)]
#[path = "player_options_tests.rs"]
mod tests;
