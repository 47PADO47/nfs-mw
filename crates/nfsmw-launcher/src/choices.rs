//! What the player chooses in the launcher: the few settings of the game that matter before the first start
//! ([`nfsmw_config::settings::basics`]), the game folders, and the launcher's own choices.

use std::path::{Path, PathBuf};

use anyhow::Result;
use nfsmw_config::settings::card::{self, Card};
use nfsmw_config::settings::look;
use nfsmw_config::settings::setting::{Choice, Setting};
use toml::{Table, Value};

use crate::config;
use crate::i18n::Language;
use crate::updates::Build;

/// Save one of the settings the launcher shows.
pub fn save(path: &Path, setting: &Setting, choice: &Choice, card: Card) -> Result<()> {
    config::edit(path, |table| {
        setting.put(table, choice);
        card::settle(table, setting.key, card);
    })
}

/// Save the folder of the player's game.
pub fn save_game_dir(path: &Path, dir: &Path) -> Result<()> {
    config::set(path, "game_dir", Some(Value::String(dir.display().to_string())))
}

/// Whether Carbon's city joins the map (`docs/specs/carbon-world.md`), and the folder it comes from. The game reads both keys.
pub fn save_carbon(path: &Path, on: bool, folder: &Path) -> Result<()> {
    config::edit(path, |table| {
        let mut city = table.get("carbon").and_then(Value::as_table).cloned().unwrap_or_default();
        city.insert("enabled".into(), Value::Boolean(on));
        city.insert("folder".into(), Value::String(folder.display().to_string()));
        table.insert("carbon".into(), Value::Table(city));
    })
}

pub fn carbon_on(table: &Table) -> bool {
    table.get("carbon").and_then(|city| city.get("enabled")).and_then(Value::as_bool).unwrap_or(false)
}

/// Choices for the first-start mod list only. Keep the actual install folders intact.
#[derive(Default)]
pub struct SetupGames(std::collections::BTreeSet<String>);

impl SetupGames {
    const KEY: &'static str = "setup_hidden_games";

    pub fn read(table: &Table) -> Self {
        Self(
            table
                .get(Self::KEY)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        )
    }

    pub fn selected(&self, id: &str) -> bool {
        !self.0.contains(id)
    }

    pub fn set(&mut self, path: &Path, id: &str, on: bool) -> Result<()> {
        let mut next = self.0.clone();
        match on {
            true => next.remove(id),
            false => next.insert(id.into()),
        };
        let values = next.iter().cloned().map(Value::String).collect();
        config::set(path, Self::KEY, Some(Value::Array(values)))?;
        self.0 = next;
        Ok(())
    }
}

/// The launcher's own choices, kept in `launcher.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    /// Explicit override of the system language.
    pub language: Option<Language>,
    /// A mods folder besides the one next to the config file.
    pub mods_dir: Option<PathBuf>,
    /// Ask for ray tracing at each start: for a settings file from before the standard look. See [`Own::asks_for_rays`].
    pub ray_tracing: bool,
    /// Look for updates when the launcher opens.
    pub check_updates: bool,
    /// `owner/name` on GitHub, when it is not the one of this build.
    pub repository: Option<String>,
    /// The branch to follow; `releases` follows the releases.
    pub follow: Option<String>,
}

impl Own {
    pub fn language_from(table: &Table) -> Option<Language> {
        table.get("language").and_then(|value| value.clone().try_into().ok())
    }

    /// The player's choices, and where there is none those of the build.
    pub fn read(table: &Table, build: &Build) -> Self {
        let text = |key| config::text(table, key).map(str::trim).filter(|text| !text.is_empty()).map(str::to_owned);
        let on = |key| table.get(key).and_then(Value::as_bool);
        Self {
            language: Self::language_from(table),
            mods_dir: text("mods_dir").map(PathBuf::from).or_else(|| build.mods_dir.clone()),
            ray_tracing: on("ray_tracing").unwrap_or(build.ray_tracing),
            check_updates: on("check_updates").unwrap_or(false),
            repository: text("update_repository"),
            follow: text("update_follow"),
        }
    }

    /// Whether the game has to be started with ray tracing whatever its settings file says. A file with the standard look says so
    /// itself, and so does any other once the player chose what to trace in the launcher.
    pub fn asks_for_rays(&self, config: &Table) -> bool {
        self.ray_tracing && !look::has_look(config)
    }

    /// Save them. What is the same as the build's own is left out, so that a newer build can bring something else.
    pub fn save(&self, path: &Path, build: &Build) -> Result<()> {
        config::edit(path, |table| {
            let mut put = |key: &str, value: Option<Value>| {
                match value {
                    Some(value) => table.insert(key.to_owned(), value),
                    None => table.remove(key),
                };
            };
            put(
                "mods_dir",
                self.mods_dir
                    .as_ref()
                    .filter(|_| self.mods_dir != build.mods_dir)
                    .map(|dir| Value::String(dir.display().to_string())),
            );
            put("ray_tracing", (self.ray_tracing != build.ray_tracing).then_some(Value::Boolean(self.ray_tracing)));
            put("language", self.language.map(|language| Value::try_from(language).expect("language tag")));
            put("check_updates", Some(Value::Boolean(self.check_updates)));
            put("update_repository", self.repository.clone().map(Value::String));
            put("update_follow", self.follow.clone().map(Value::String));
        })
    }
}

#[cfg(test)]
mod tests {
    use nfsmw_config::settings::basics::SETTINGS;

    use super::*;

    #[test]
    fn language_round_trips_in_launcher_settings() {
        let build = Build::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launcher.toml");
        let old: Table = "check_updates = true".parse().unwrap();
        let mut own = Own::read(&old, &build);
        assert_eq!(own.language, None);
        for language in Language::ALL {
            own.language = Some(language);
            own.save(&path, &build).unwrap();
            let saved = config::read(&path).unwrap();
            assert_eq!(saved["language"].as_str(), Some(language.tag()));
            assert_eq!(Own::read(&saved, &build), own);
        }
        let invalid: Table = "language = 'de'".parse().unwrap();
        assert_eq!(Own::read(&invalid, &build).language, None);
    }

    #[test]
    fn a_setting_reads_what_it_wrote() {
        let path = std::env::temp_dir().join(format!("nfsmw-launcher-choices-{}/config.toml", std::process::id()));
        for setting in &SETTINGS {
            assert!(setting.chosen(&Table::new()).is_some(), "{}", setting.key);
            for (index, choice) in setting.choices.iter().enumerate() {
                save(&path, setting, choice, Card::Unsure).unwrap();
                assert_eq!(setting.chosen(&config::read(&path).unwrap()), Some(index), "{}", setting.key);
            }
        }
        let mut own = Own::read(&Table::new(), &Build::default());
        assert!(!own.check_updates, "nothing goes to the network before the player says so");
        own.mods_dir = Some("somewhere".into());
        own.save(&path, &Build::default()).unwrap();
        assert_eq!(Own::read(&config::read(&path).unwrap(), &Build::default()), own);
        save_carbon(&path, true, Path::new("there")).unwrap();
        assert!(carbon_on(&config::read(&path).unwrap()));
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn only_a_file_from_before_the_look_needs_rays_from_the_launcher() {
        let build = Build { ray_tracing: true, ..Build::default() };
        let own = Own::read(&Table::new(), &build);
        assert!(own.asks_for_rays(&"vsync = false".parse().unwrap()));
        assert!(!own.asks_for_rays(&Table::new()));
        assert!(!own.asks_for_rays(&"graphics_look = 1\nray_tracing = \"off\"".parse().unwrap()));
    }

    #[test]
    fn a_value_the_launcher_does_not_list_is_not_shown_as_another() {
        let table: Table = "resolution = \"1920x1200\"".parse().unwrap();
        assert_eq!(SETTINGS[1].chosen(&table), None);
    }
}
