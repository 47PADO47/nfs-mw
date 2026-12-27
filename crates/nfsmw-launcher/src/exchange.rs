//! The settings as one file to keep or to give to someone: export and import. What is about this PC or its owner never goes into the
//! file and is never taken from one (`nfsmw_config::settings::shared`). An import is checked as a whole first, and the settings from
//! before it stay beside the config file.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use nfsmw_config::settings::{advanced, basics, look, shared};
use toml::{Table, Value};

use crate::config;

/// What the file dialog suggests.
pub const NAME: &str = "most-wanted-settings.toml";
const FORMAT: &str = "nfsmw-settings";
const VERSION: i64 = 1;
const MOST_BYTES: u64 = 1024 * 1024;

/// A file that passed the checks, and what it would change.
#[derive(Debug, Clone, PartialEq)]
pub struct Incoming {
    pub settings: Table,
    /// Whether the launcher asks for ray tracing.
    pub ray_tracing: Option<bool>,
    /// The settings that would change.
    pub changes: usize,
    /// The name of the file.
    pub name: String,
}

/// The way back from an import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undo {
    /// The settings from before; `None` when there were none.
    pub before: Option<PathBuf>,
    pub ray_tracing: bool,
}

/// Write the settings to `to`.
pub fn export(config: &Path, ray_tracing: bool, to: &Path) -> Result<()> {
    let mine = config::read(config)?;
    let mut settings = shared::split(&mine).0;
    ensure!(!settings.is_empty(), "there are no settings to export yet");
    if look::has_look(&mine) {
        look::mark(&mut settings);
    }
    let mut file = Table::new();
    file.insert("format".into(), FORMAT.into());
    file.insert("version".into(), VERSION.into());
    file.insert(
        "launcher".into(),
        Value::Table([("ray_tracing".to_owned(), ray_tracing.into())].into_iter().collect()),
    );
    file.insert("settings".into(), Value::Table(settings));
    std::fs::write(to, toml::to_string(&file)?).with_context(|| format!("writing {}", to.display()))
}

/// Read and check a file, without changing anything.
pub fn look(config: &Path, ray_tracing: bool, from: &Path) -> Result<Incoming> {
    let mut bytes = Vec::new();
    let file = File::open(from).with_context(|| format!("opening {}", from.display()))?;
    file.take(MOST_BYTES + 1).read_to_end(&mut bytes).with_context(|| format!("reading {}", from.display()))?;
    ensure!(bytes.len() as u64 <= MOST_BYTES, "the file is far too big for one with settings");
    let not_ours = "this is not a file with settings from this launcher";
    let text = String::from_utf8(bytes).ok().context(not_ours)?;
    let mut file: Table = text.trim_start_matches('\u{feff}').parse::<Table>().ok().context(not_ours)?;
    ensure!(config::text(&file, "format") == Some(FORMAT), not_ours);
    match file.get("version").and_then(Value::as_integer) {
        Some(VERSION) => {}
        Some(newer) if newer > VERSION => bail!("the file comes from a newer version of the launcher"),
        _ => bail!(not_ours),
    }
    let Some(Value::Table(settings)) = file.remove("settings") else { bail!(not_ours) };
    let settings = shared::split(&settings).0;
    ensure!(!settings.is_empty(), "the file holds no settings");
    let mine = config::read(config)?;
    let known = basics::SETTINGS.iter().chain(advanced::settings());
    let odd = known.filter(|setting| setting.is_odd(&settings)).map(|setting| setting.key.to_owned());
    if let Some(key) = odd.chain(shared::clash(&mine, &settings)).next() {
        bail!("the file is damaged: {key} has a value that cannot be right");
    }
    let tracing = file.get("launcher").and_then(|own| own.get("ray_tracing")).and_then(Value::as_bool);
    let changes =
        shared::differences(&mine, &settings) + usize::from(tracing.is_some_and(|tracing| tracing != ray_tracing));
    let name = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok(Incoming { settings, ray_tracing: tracing, changes, name })
}

/// Put the settings of `incoming` in place of the player's, after a copy of the file as it is now.
pub fn import(config: &Path, ray_tracing: bool, incoming: &Incoming) -> Result<Undo> {
    let before = keep(config)?;
    config::edit(config, |table| *table = shared::take_over(table, &incoming.settings))?;
    Ok(Undo { before, ray_tracing })
}

/// Restore the shared settings, keeping any changes to local folders and mods since the import.
pub fn undo(config: &Path, undo: &Undo) -> Result<()> {
    let before = match &undo.before {
        Some(path) => {
            ensure!(path.is_file(), "{} is gone", path.display());
            config::read(path)?
        }
        None => Table::new(),
    };
    config::edit(config, |table| *table = shared::take_over(table, &before))
}

/// Copy the file to a new one beside it, byte for byte. `None` when there is no file.
fn keep(path: &Path) -> Result<Option<PathBuf>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
    };
    for number in 1..1000 {
        let copy = path.with_file_name(format!("config.before-import-{number}.toml"));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&copy) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error).with_context(|| format!("writing {}", copy.display())),
        };
        file.write_all(&bytes).and_then(|()| file.sync_all()).with_context(|| format!("writing {}", copy.display()))?;
        return Ok(Some(copy));
    }
    bail!("there are too many copies of old settings beside {}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINE: &str =
        "game_dir = 'E:\\Games\\Mine'\nmaster_volume = 40\nupscaler = \"dlss\"\nmods_disabled = [\"a\"]\n";

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("nfsmw-launcher-exchange-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn settings_go_to_another_pc_and_back() {
        let folder = folder("round");
        let (mine, theirs, file) = (folder.join("config.toml"), folder.join("other.toml"), folder.join("out.toml"));
        std::fs::write(&mine, MINE).unwrap();
        std::fs::write(&theirs, "game_dir = 'D:\\Theirs'\nmaster_volume = 100\nvsync = false\n").unwrap();
        export(&mine, true, &file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("Games") && !text.contains("mods") && !text.contains('\\'), "{text}");

        let incoming = look(&theirs, false, &file).unwrap();
        assert_eq!((incoming.changes, incoming.ray_tracing), (4, Some(true)));
        let before = std::fs::read(&theirs).unwrap();
        let way_back = import(&theirs, false, &incoming).unwrap();
        let table = config::read(&theirs).unwrap();
        assert_eq!(table, "game_dir = 'D:\\Theirs'\nmaster_volume = 40\nupscaler = \"dlss\"".parse::<Table>().unwrap());
        assert_eq!(std::fs::read(way_back.before.as_ref().unwrap()).unwrap(), before);
        let second = import(&theirs, false, &incoming).unwrap();
        assert_ne!(second.before, way_back.before, "an older copy is never written over");
        config::set(&theirs, "game_dir", Some("new location".into())).unwrap();
        config::set(&theirs, "mods_disabled", Some(Value::Array(vec!["b".into()]))).unwrap();
        undo(&theirs, &way_back).unwrap();
        let restored = config::read(&theirs).unwrap();
        assert_eq!(restored["master_volume"].as_integer(), Some(100));
        assert_eq!(restored["game_dir"].as_str(), Some("new location"));
        assert_eq!(restored["mods_disabled"][0].as_str(), Some("b"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_is_not_right_is_refused() {
        let folder = folder("bad");
        let (mine, file) = (folder.join("config.toml"), folder.join("in.toml"));
        std::fs::write(&mine, MINE).unwrap();
        let head = "format = \"nfsmw-settings\"\nversion = 1\n";
        let cases = [
            "not = [toml".to_owned(),
            MINE.to_owned(),
            head.to_owned(),
            head.replace('1', "2") + "[settings]\nvsync = true",
            format!("{head}[settings]\nmods = \"all\""),
            format!("{head}[settings]\nupscaler = [1]"),
            format!("{head}[settings]\nmaster_volume = {{ a = 1 }}"),
            "#".repeat(MOST_BYTES as usize + 1),
        ];
        for case in cases {
            std::fs::write(&file, &case).unwrap();
            assert!(look(&mine, false, &file).is_err(), "{}", &case[..case.len().min(80)]);
        }
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), MINE);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2, "looking leaves nothing behind");
        assert!(export(&folder.join("none.toml"), false, &file).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_import_on_a_new_pc_can_be_undone_too() {
        let folder = folder("new");
        let config = folder.join("config.toml");
        let settings = "vsync = false".parse().unwrap();
        let incoming = Incoming { settings, ray_tracing: None, changes: 1, name: String::new() };
        let way_back = import(&config, false, &incoming).unwrap();
        assert_eq!(way_back.before, None);
        undo(&config, &way_back).unwrap();
        assert!(config::read(&config).unwrap().is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
