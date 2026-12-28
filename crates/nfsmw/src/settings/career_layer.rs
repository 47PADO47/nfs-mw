//! The settings a career keeps for itself, laid over the player's own while that career is played
//! (`docs/specs/career-player-options.md`). Order of the sources: command line, environment, the career's file, config
//! file.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{MinimapMode, Partial, Settings, SpeedUnits, write_file};

/// The career keys the command line or the environment sets: they hold in every career.
static PINNED: OnceLock<Partial> = OnceLock::new();
/// A career with its own settings is played: [`Settings::save`] leaves its keys out of the config file.
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Remembers the career keys that `given` (command line over environment) sets for this run.
pub(super) fn pin(given: Partial) {
    let both_maps = given.minimap;
    let _ = PINNED.set(Partial {
        free_roam_map_mode: given.free_roam_map_mode.or(both_maps),
        race_map_mode: given.race_map_mode.or(both_maps),
        ..given.career_keys()
    });
}

/// `changes` without the keys the played career keeps itself.
pub(super) fn for_config_file(changes: &Partial) -> Partial {
    match ACTIVE.load(Ordering::Relaxed) {
        true => changes.without_career_keys(),
        false => *changes,
    }
}

/// The speed units the player uses; `None` for a player who has set nothing at all yet.
pub fn units_in_use() -> Option<SpeedUnits> {
    let pinned = PINNED.get().and_then(|pinned| pinned.speed_units);
    let saved = Settings::config_path().map(|path| super::file::read(&path)).unwrap_or_default();
    units_of(pinned, &saved, SpeedUnits::current())
}

/// `current` counts as the player's choice once any setting is saved: metric is the default, so a player who likes it has
/// no reason to store it.
fn units_of(pinned: Option<SpeedUnits>, saved: &Partial, current: SpeedUnits) -> Option<SpeedUnits> {
    let untouched = *saved == super::file::parse("", "") && current == SpeedUnits::default();
    pinned.or((!untouched).then_some(current))
}

impl Partial {
    /// Only the settings that belong to a career.
    pub fn career_keys(&self) -> Partial {
        Partial {
            camera_mode: self.camera_mode,
            transmission: self.transmission,
            rear_view_mirror: self.rear_view_mirror,
            speed_units: self.speed_units,
            free_roam_map_mode: self.free_roam_map_mode,
            race_map_mode: self.race_map_mode,
            game_moments: self.game_moments,
            player_rows: self.player_rows,
            ..Partial::default()
        }
    }

    /// Everything but the settings that belong to a career. The old `minimap` key stands for both map modes, so it goes
    /// with them.
    pub fn without_career_keys(&self) -> Partial {
        Partial {
            camera_mode: None,
            transmission: None,
            rear_view_mirror: None,
            speed_units: None,
            minimap: None,
            free_roam_map_mode: None,
            race_map_mode: None,
            game_moments: None,
            player_rows: None,
            ..*self
        }
    }

    /// The keys of `self` that `pinned` does not set.
    fn unless_set_in(self, pinned: &Partial) -> Partial {
        Partial {
            camera_mode: self.camera_mode.filter(|_| pinned.camera_mode.is_none()),
            transmission: self.transmission.filter(|_| pinned.transmission.is_none()),
            rear_view_mirror: self.rear_view_mirror.filter(|_| pinned.rear_view_mirror.is_none()),
            speed_units: self.speed_units.filter(|_| pinned.speed_units.is_none()),
            free_roam_map_mode: self.free_roam_map_mode.filter(|_| pinned.free_roam_map_mode.is_none()),
            race_map_mode: self.race_map_mode.filter(|_| pinned.race_map_mode.is_none()),
            game_moments: self.game_moments.filter(|_| pinned.game_moments.is_none()),
            player_rows: self.player_rows.filter(|_| pinned.player_rows.is_none()),
            ..Partial::default()
        }
    }
}

impl Settings {
    /// The career settings as they are now.
    fn career_values(&self) -> Partial {
        Partial {
            camera_mode: Some(self.camera_mode),
            transmission: Some(self.transmission),
            rear_view_mirror: Some(self.rear_view_mirror),
            speed_units: Some(self.speed_units),
            free_roam_map_mode: self.free_roam_map_mode,
            race_map_mode: self.race_map_mode,
            game_moments: Some(self.game_moments),
            player_rows: Some(self.player_rows),
            ..Partial::default()
        }
    }

    /// Takes over the career settings that `values` sets.
    fn take_career_values(&mut self, values: &Partial) {
        self.camera_mode = values.camera_mode.unwrap_or(self.camera_mode);
        self.transmission = values.transmission.unwrap_or(self.transmission);
        self.rear_view_mirror = values.rear_view_mirror.unwrap_or(self.rear_view_mirror);
        self.speed_units = values.speed_units.unwrap_or(self.speed_units);
        self.free_roam_map_mode = values.free_roam_map_mode.or(self.free_roam_map_mode);
        self.race_map_mode = values.race_map_mode.or(self.race_map_mode);
        self.game_moments = values.game_moments.unwrap_or(self.game_moments);
        self.player_rows = values.player_rows.unwrap_or(self.player_rows);
    }
}

/// The settings of the career that is played, over the player's own.
pub struct CareerLayer {
    /// The career's file.
    path: PathBuf,
    /// The player's own values, put back when the career is left.
    general: Partial,
    general_minimap: MinimapMode,
    /// Last values observed, so a failed write is not retried on every frame.
    saved: Partial,
    retry_on_close: bool,
    /// The keys this run sets another way; the career neither changes nor stores them.
    pinned: Partial,
}

impl CareerLayer {
    /// Lays `values`, read from the career's file at `path`, over `settings`.
    pub fn open(path: PathBuf, values: Partial, settings: &mut Settings) -> CareerLayer {
        ACTIVE.store(true, Ordering::Relaxed);
        Self::open_with(path, values, PINNED.get().copied().unwrap_or_default(), settings)
    }

    fn open_with(path: PathBuf, values: Partial, pinned: Partial, settings: &mut Settings) -> CareerLayer {
        let (general, general_minimap) = (settings.career_values(), settings.minimap);
        settings.take_career_values(&values.unless_set_in(&pinned));
        let saved = settings.career_values().unless_set_in(&pinned);
        CareerLayer { path, general, general_minimap, saved, pinned, retry_on_close: false }
    }

    /// Writes what the player changed since the last call to the career's file. `save` is false in a run that keeps
    /// nothing.
    pub fn follow(&mut self, settings: &Settings, save: bool) {
        let now = settings.career_values().unless_set_in(&self.pinned);
        if now == self.saved {
            return;
        }
        self.saved = now;
        self.retry_on_close = false;
        if !save {
            return;
        }
        if let Err(e) = write_file(&self.path, &now) {
            self.retry_on_close = true;
            log::warn!("the career's settings could not be saved: {e:#}");
        }
    }

    /// Leaves the career: the player's own values are back.
    pub fn close(self, settings: &mut Settings) {
        if self.retry_on_close
            && self.path.is_file()
            && let Err(e) = write_file(&self.path, &self.saved)
        {
            log::warn!("the career's settings still could not be saved: {e:#}");
        }
        settings.take_career_values(&self.general);
        settings.minimap = self.general_minimap;
        ACTIVE.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
#[path = "career_layer_tests.rs"]
mod tests;
