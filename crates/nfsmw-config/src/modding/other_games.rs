//! The other games whose files a mod, or a part of this game, reads (docs/specs/mod-requirements.md). The player says once where each
//! is installed, in the `[installs]` table of the config file or on the Mods panel; every mod that asks for the game gets that folder.

use std::path::{Path, PathBuf};

use blackbox_modding::host::InstallOffer;
use toml::{Table, Value};

/// The config table that holds the folders, by the games' ids.
const TABLE: &str = "installs";

/// A game the host knows.
#[derive(Debug, PartialEq, Eq)]
pub struct OtherGame {
    /// What a mod writes in `[installs.<id>]`.
    pub id: &'static str,
    pub name: &'static str,
    /// Files that are in the folder of this game and of no other.
    files: &'static [&'static str],
    /// The environment variable the tests and tools use for it.
    env: &'static str,
    /// The table and key an earlier version kept the folder under.
    earlier: Option<(&'static str, &'static str)>,
}

/// Every known game.
pub const KNOWN: [OtherGame; 2] = [
    OtherGame {
        id: "nfsc",
        name: "Need for Speed Carbon",
        files: &["TRACKS/L5RA.BUN", "TRACKS/STREAML5RA.BUN"],
        env: "NFSC_GAME_DIR",
        earlier: Some(("carbon", "folder")),
    },
    OtherGame {
        id: "nfsmw2012",
        name: "Need for Speed Most Wanted (2012)",
        files: &["HAWAII/PVS.BNDL", "SHADERS.BNDL"],
        env: "MW2012_GAME_DIR",
        earlier: None,
    },
];

/// Who said where the game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The player, or an environment variable.
    Given,
    /// The host found it in a folder next to this game's.
    Beside,
}

/// What is known about one game's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub game: &'static OtherGame,
    /// The folder, given or found. Empty when there is none.
    pub dir: PathBuf,
    pub source: Source,
    /// The file that is not in the folder, when it is not this game's.
    pub missing: Option<&'static str>,
}

impl Place {
    /// The folder, when it holds the game.
    pub fn found(&self) -> Option<&Path> {
        (!self.dir.as_os_str().is_empty() && self.missing.is_none()).then_some(self.dir.as_path())
    }
}

impl OtherGame {
    /// The first file of the game that `dir` does not have.
    fn missing(&self, dir: &Path) -> Option<&'static str> {
        self.files.iter().copied().find(|file| !dir.join(file).is_file())
    }

    /// The folder `text` names, as the player's word: it stands even when it is wrong, so that the panel can say why.
    fn given(&'static self, text: &str) -> Option<Place> {
        let text = text.trim().trim_matches('"');
        if text.is_empty() {
            return None;
        }
        let dir = PathBuf::from(text);
        Some(Place { game: self, missing: self.missing(&dir), dir, source: Source::Given })
    }

    /// Where the game is: what the player wrote, else the environment, else a folder next to `install`.
    fn place(&'static self, config: &Table, env: &dyn Fn(&str) -> Option<String>, siblings: &[PathBuf]) -> Place {
        let written = |table: &str, key: &str| Some(config.get(table)?.as_table()?.get(key)?.as_str()?.to_owned());
        let earlier = || self.earlier.and_then(|(table, key)| written(table, key));
        let given = [written(TABLE, self.id), env(self.env), earlier()];
        if let Some(place) = given.into_iter().flatten().find_map(|text| self.given(&text)) {
            return place;
        }
        let dir = siblings.iter().find(|dir| self.missing(dir).is_none()).cloned().unwrap_or_default();
        Place { game: self, dir, source: Source::Beside, missing: None }
    }
}

/// Where every known game is. `install` is this game's folder.
pub fn find(config: &Table, env: &dyn Fn(&str) -> Option<String>, install: &Path) -> Vec<Place> {
    let beside = install.parent().and_then(|games| std::fs::read_dir(games).ok());
    let mut siblings: Vec<PathBuf> =
        beside.into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
    siblings.sort();
    KNOWN.iter().map(|game| game.place(config, env, &siblings)).collect()
}

/// What the mods are offered of `places`.
pub fn offers(places: &[Place]) -> Vec<InstallOffer> {
    let folder = |place: &Place| place.found().map(|dir| dir.to_string_lossy().into_owned());
    places
        .iter()
        .map(|place| InstallOffer { id: place.game.id.into(), name: place.game.name.into(), dir: folder(place) })
        .collect()
}

/// The config text with the folder of the game `id` set to `folder` (trimmed; empty text takes the entry away). The rest stays.
fn with_folder(text: &str, id: &str, folder: &str) -> Result<String, String> {
    let mut table: Table = text.parse().map_err(|error| format!("the config file is not valid TOML: {error}"))?;
    let Value::Table(installs) = table.entry(TABLE).or_insert_with(|| Value::Table(Table::new())) else {
        return Err(format!("{TABLE} in the config file is not a table"));
    };
    match folder.trim().trim_matches('"') {
        "" => installs.remove(id),
        folder => installs.insert(id.to_owned(), Value::String(folder.to_owned())),
    };
    toml::to_string(&table).map_err(|error| error.to_string())
}

/// Save `folder` as the folder of `game` in the config file at `path`, and say what is there now. The mods that wait for the game load
/// at the next start.
pub fn save(path: &Path, game: &'static OtherGame, folder: &str) -> Result<Place, String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("reading {}: {error}", path.display())),
    };
    let text = with_folder(&existing, game.id, folder)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| format!("creating {}: {error}", dir.display()))?;
    }
    save_store::replace_file(path, text.as_bytes()).map_err(|error| format!("writing {}: {error}", path.display()))?;
    let none = Place { game, dir: PathBuf::new(), source: Source::Given, missing: None };
    Ok(game.given(folder).unwrap_or(none))
}

#[cfg(test)]
#[path = "other_games_tests.rs"]
mod tests;
