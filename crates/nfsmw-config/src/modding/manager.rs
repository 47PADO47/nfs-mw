//! The mod manager: the mods the Mods page lists, and the on/off switch of each one (docs/specs/mod-manager.md).
//!
//! A switch is saved in the config file. A mod that only replaces models and textures is switched at once (`live.rs`). Any other takes
//! effect at the next start: a normal run loads and unloads mods only at start and exit (ADR 0005 section 3), so such a mod keeps
//! running until the game restarts. In `all`
//! mode the switch edits the `mods_disabled` list; in `allowlist` mode it edits `mods_allowlist`, because there a mod
//! loads only when it is listed. When the config file has a `[mods]` table (docs/modding/api-config.md) the lists are
//! written inside it (`mods.disabled`, `mods.allowlist`), where they win over the legacy keys; the `[mods.<id>]` tables
//! of the mods' own configuration are never touched.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use blackbox_modding::host::{HostOffer, Manifest, RejectReason, parse};

use super::catalog::Details;
use super::policy;
use super::priority::Priorities;
use crate::settings::mods::{ALLOWLIST_KEY, DISABLED_KEY, ModsMode, ModsSettings, write_list};
use std::sync::Arc;

/// Read only the already discovered manifest, including for a switched-off mod.
pub fn metadata(dir: &std::path::Path, id: &str) -> Option<toml::Value> {
    let file = dir.join(blackbox_modding::host::MANIFEST_FILE);
    if file.metadata().ok()?.len() > 1024 * 1024 {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    let table = toml::from_str::<toml::Value>(text.trim_start_matches('\u{feff}')).ok()?;
    (table.get("mod")?.get("id")?.as_str()? == id).then_some(table)
}

pub fn title(table: &toml::Value, id: &str) -> String {
    for field in ["title", "name"] {
        if let Some(name) = table.get("mod").and_then(|t| t.get(field)).and_then(toml::Value::as_str).map(str::trim)
            && !name.is_empty()
            && name != id
            && !name.chars().any(char::is_control)
        {
            return name.to_owned();
        }
    }
    id.to_owned()
}

/// One mod the manager lists: its id, whether it is loaded in this run, and whether the next start will load it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub details: Arc<Details>,
    pub id: String,
    pub title: String,
    /// It runs now. A mod that is switched at once runs whenever it is on.
    pub loaded: bool,
    pub enabled: bool,
    /// The switch takes effect at once.
    pub live: bool,
    /// Why the game left it out, when it was not the player's switch.
    pub reason: Option<String>,
    pub version: String,
    /// What it does, in the author's words. May be empty.
    pub about: String,
    /// Where two mods change the same thing the higher number wins; of equal ones the one loaded last.
    pub priority: i32,
    /// The player gave the priority, not the mod.
    pub ordered: bool,
}

/// Something a mod needs, or is better or worse with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    /// An installed mod that can be switched to meet this requirement.
    pub fix: Option<Fix>,
    pub text: String,
    pub met: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub id: String,
    pub enable: bool,
}

impl Fix {
    pub fn label(&self) -> &'static str {
        match self.enable {
            true => "Turn on",
            false => "Turn off",
        }
    }
}

/// What the manager knows of a mod from its manifest.
#[derive(Debug, Default)]
struct About {
    details: Arc<Details>,
    title: String,
    manifest: Option<Manifest>,
    reason: Option<RejectReason>,
}

/// The listed mods and the settings their switches edit.
#[derive(Debug, Default)]
pub struct ModManager {
    /// The config file the switches are saved to. `None` when the game has no config folder: the switches then cannot
    /// be saved, and the Mods page says so.
    path: Option<PathBuf>,
    settings: RefCell<ModsSettings>,
    /// The mods of this run: `(id, loaded)`, loaded ones first, then the refused ones that have an id.
    ids: Vec<(String, bool)>,
    about: BTreeMap<String, About>,
    /// The mods whose switch takes effect at once.
    live: BTreeSet<String>,
    /// The order the player gave.
    priorities: Priorities,
}

impl ModManager {
    /// The manager for the mods `loaded` and `rejected` (the refused ids). A refused id that is also loaded is listed once.
    pub fn new(settings: ModsSettings, path: Option<PathBuf>, loaded: &[String], rejected: &[String]) -> Self {
        let mut ids: Vec<(String, bool)> = loaded.iter().map(|id| (id.clone(), true)).collect();
        for id in rejected {
            if !ids.iter().any(|(known, _)| known == id) {
                ids.push((id.clone(), false));
            }
        }
        Self {
            path,
            settings: RefCell::new(settings),
            ids,
            about: BTreeMap::new(),
            live: BTreeSet::new(),
            priorities: Priorities::new(),
        }
    }

    /// Read what the mod in `dir` says of itself, and keep why it was left out. The first word on a mod stands.
    pub fn describe(&mut self, id: &str, dir: &Path, reason: Option<&RejectReason>) {
        if self.about.contains_key(id) {
            return;
        }
        let Some(table) = metadata(dir, id) else { return };
        let manifest = std::fs::read_to_string(dir.join(blackbox_modding::host::MANIFEST_FILE)).ok();
        let manifest = manifest.and_then(|text| parse(&text).ok());
        let about = About {
            details: Arc::new(Details::read(dir, &table, manifest.as_ref())),
            title: title(&table, id),
            manifest,
            reason: reason.filter(|reason| **reason != RejectReason::NotAllowed).cloned(),
        };
        self.about.insert(id.to_owned(), about);
    }

    /// Say which mods are switched at once.
    pub fn set_live(&mut self, live: BTreeSet<String>) {
        self.live = live;
    }

    /// Say what order the player gave the mods.
    pub fn set_priorities(&mut self, priorities: Priorities) {
        self.priorities = priorities;
    }

    pub fn is_live(&self, id: &str) -> bool {
        self.live.contains(id)
    }

    /// What the mod `id` needs and gets along with, and whether each is as it should be. `offer` is what the game has.
    pub fn needs(&self, id: &str, offer: &HostOffer) -> Vec<Need> {
        let Some(manifest) = self.about.get(id).and_then(|about| about.manifest.as_ref()) else { return Vec::new() };
        let rows = self.rows();
        let runs = |id: &str| rows.iter().any(|row| row.id == id && row.loaded);
        let named = |id: &str| rows.iter().find(|row| row.id == id).map_or(id, |row| row.title.as_str()).to_owned();
        let mut needs = Vec::new();
        let mut add = |text: String, met: bool| needs.push(Need { text, met, fix: None });
        if let Some(min) = &manifest.min_game {
            add(
                format!("Game {min} or newer (this build {})", offer.game_version),
                manifest.supports_version(&offer.game_version),
            );
        }
        for need in &manifest.installs {
            let install = offer.install(&need.id);
            let name = install.map_or(need.id.as_str(), |install| install.name.as_str());
            let there = install.is_some_and(|install| install.dir.is_some());
            add(
                state(&format!("The files of {name}"), there, "found", "not found", need.required),
                there || !need.required,
            );
        }
        for id in &manifest.features {
            let feature = offer.feature(id);
            let on = feature.is_some_and(|feature| feature.on);
            let name = feature.map_or(id.as_str(), |feature| feature.name.as_str());
            add(state(name, on, "on", "off, or not in this version", true), on);
        }
        let version = |id: &str| self.about.get(id).and_then(|a| a.manifest.as_ref()).map(|m| &m.version);
        for other in &manifest.recommends {
            let met = runs(&other.id) && version(&other.id).is_some_and(|v| other.requirement.matches(v));
            add(
                state(&format!("{} {}", named(&other.id), other.requirement), met, "available", "unavailable", false),
                true,
            );
        }
        for other in &manifest.conflicts {
            let on = runs(&other.id) && version(&other.id).is_some_and(|v| other.requirement.matches(v));
            let name = named(&other.id);
            let text = match on {
                true => format!("Cannot run alongside {name} ({}). Switch it off to use this mod.", other.id),
                false => format!("Incompatible with {name} {}. No current conflict.", other.requirement),
            };
            let fix = (on && rows.iter().any(|r| r.id == other.id && r.enabled))
                .then(|| Fix { id: other.id.clone(), enable: false });
            needs.push(Need { text, met: !on, fix });
        }
        for other in &manifest.dependencies {
            let name = named(&other.id);
            let found = version(&other.id);
            let row = rows.iter().find(|row| row.id == other.id);
            let (message, met, enable) = match (found, row) {
                (Some(v), _) if !other.requirement.matches(v) => {
                    (format!("installed version {v} is incompatible"), false, None)
                }
                (Some(_), Some(row)) if !row.enabled => ("switched off".into(), row.loaded, Some(other.id.clone())),
                (Some(_), Some(row)) if row.loaded => ("available".into(), true, None),
                (Some(_), Some(_)) => ("not loaded".into(), false, None),
                _ => ("not installed".into(), false, None),
            };
            needs.push(Need {
                text: format!("Needs {name} {} - {message}", other.requirement),
                met,
                fix: enable.map(|id| Fix { id, enable: true }),
            });
        }
        needs
    }

    /// The listed mods, in the order they were loaded, then the refused ones.
    pub fn rows(&self) -> Vec<Row> {
        let settings = self.settings.borrow();
        let policy = policy::policy(&settings);
        self.ids
            .iter()
            .map(|(id, loaded)| {
                let about = self.about.get(id);
                let manifest = about.and_then(|about| about.manifest.as_ref());
                let (live, enabled) = (self.is_live(id), policy.allows(id));
                let given = self.priorities.get(id).copied();
                Row {
                    details: about.map(|a| Arc::clone(&a.details)).unwrap_or_default(),
                    id: id.clone(),
                    title: about.map_or(id, |about| &about.title).clone(),
                    loaded: *loaded && (enabled || !live),
                    enabled,
                    live: live && *loaded,
                    reason: about.and_then(|a| a.reason.as_ref()).map(|reason| {
                        if let RejectReason::DependencyRejected { id } | RejectReason::DependencyMissing { id } = reason
                            && let Some(dep) = self.about.get(id)
                        {
                            let name = &dep.title;
                            if !policy.allows(id) {
                                return format!("Needs {name}, which is switched off");
                            }
                            return format!("Needs {name}, which did not load");
                        }
                        reason.to_string()
                    }),
                    version: manifest.map(|manifest| manifest.version.to_string()).unwrap_or_default(),
                    about: manifest.and_then(|manifest| manifest.description.clone()).unwrap_or_default(),
                    priority: given.or(manifest.map(|manifest| manifest.priority)).unwrap_or_default(),
                    ordered: given.is_some(),
                }
            })
            .collect()
    }

    /// Give a mod the first choice of files after a restart. The current overlays stay unchanged.
    pub fn prefer(&self, id: &str) -> Result<(), String> {
        let path = self.path.as_deref().ok_or("no config folder")?;
        let rows = self.rows();
        if !rows.iter().any(|r| r.id == id) {
            return Err("unknown mod".into());
        }
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.to_string()),
        };
        let config: toml::Table = text.parse().map_err(|e| format!("{e}"))?;
        let mut priorities = super::priority::read(&config);
        let highest = rows
            .iter()
            .filter(|row| row.id != id)
            .map(|row| priorities.get(&row.id).copied().unwrap_or(row.priority))
            .max()
            .unwrap_or(0);
        priorities.insert(id.into(), highest.checked_add(1).ok_or("the highest priority is already taken")?);
        super::priority::save(path, &priorities)
    }

    /// Whether any mod is listed.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Flip the switch of the row at `index`, save it, and return the switch's new state. Nothing changes when the
    /// index is out of range, the mods are off, or the config file cannot be written.
    pub fn toggle(&self, index: usize) -> Result<bool, String> {
        let Some((id, _)) = self.ids.get(index) else {
            return Err(format!("no mod at row {index}"));
        };
        let current = self.settings.borrow().clone();
        let enable = !policy::policy(&current).allows(id);
        let Some((key, next)) = switched(&current, id, enable) else {
            return Err("the mods are off in the settings, so there is nothing to switch".to_owned());
        };
        let path = self.path.as_deref().ok_or("the game has no config folder to save the switch to")?;
        let list = match key {
            DISABLED_KEY => &next.disabled,
            _ => &next.allowlist,
        };
        write_list(path, key, list).map_err(|e| format!("{e:#}"))?;
        *self.settings.borrow_mut() = next;
        Ok(enable)
    }
}

fn state(name: &str, there: bool, yes: &str, no: &str, required: bool) -> String {
    let word = if there { yes } else { no };
    match required {
        true => format!("{name}: {word}."),
        false => format!("{name}, if you have it: {word}."),
    }
}

/// The settings after the mod `id` is switched on (`enable`) or off, with the config key the switch is saved under.
/// `None` in `off` mode, where a switch means nothing.
pub fn switched(settings: &ModsSettings, id: &str, enable: bool) -> Option<(&'static str, ModsSettings)> {
    let mut next = settings.clone();
    match settings.mode {
        ModsMode::Off => None,
        ModsMode::All => {
            next.disabled.retain(|listed| listed != id);
            if !enable {
                next.disabled.push(id.to_owned());
            }
            Some((DISABLED_KEY, next))
        }
        ModsMode::Allowlist => {
            next.allowlist.retain(|listed| listed != id);
            if enable {
                next.allowlist.push(id.to_owned());
            }
            Some((ALLOWLIST_KEY, next))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(mode: ModsMode) -> ModsSettings {
        ModsSettings { mode, allowlist: vec!["on.mod".into()], disabled: vec!["off.mod".into()] }
    }

    #[test]
    fn prefer_saves_a_winning_priority_without_changing_the_current_run() {
        let path = std::env::temp_dir().join(format!("prefer-{}.toml", std::process::id()));
        std::fs::write(&path, "[mods_priority]\nfirst=15\nabsent=10").unwrap();
        let manager =
            ModManager::new(ModsSettings::default(), Some(path.clone()), &["first".into(), "second".into()], &[]);
        manager.prefer("second").unwrap();
        let saved = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        let priorities = super::super::priority::read(&saved);
        assert_eq!((priorities["second"], priorities["absent"]), (16, 10));
        assert_eq!(manager.rows()[1].priority, 0);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn in_all_mode_a_switch_edits_the_disabled_list() {
        let (key, next) = switched(&settings(ModsMode::All), "x.mod", false).expect("a switch");
        assert_eq!(key, DISABLED_KEY);
        assert_eq!(next.disabled, ["off.mod", "x.mod"]);
        let (_, back) = switched(&next, "off.mod", true).expect("a switch");
        assert_eq!(back.disabled, ["x.mod"], "switching on removes the id");
        assert_eq!(back.allowlist, ["on.mod"], "the allowlist is not touched");
    }

    #[test]
    fn in_allowlist_mode_a_switch_edits_the_allowlist() {
        let (key, next) = switched(&settings(ModsMode::Allowlist), "x.mod", true).expect("a switch");
        assert_eq!(key, ALLOWLIST_KEY);
        assert_eq!(next.allowlist, ["on.mod", "x.mod"]);
        let (_, off) = switched(&next, "on.mod", false).expect("a switch");
        assert_eq!(off.allowlist, ["x.mod"]);
    }

    #[test]
    fn off_mode_has_nothing_to_switch() {
        assert!(switched(&settings(ModsMode::Off), "x.mod", true).is_none());
    }

    #[test]
    fn a_switch_is_not_repeated_in_its_list() {
        let (_, once) = switched(&settings(ModsMode::All), "x.mod", false).expect("a switch");
        let (_, twice) = switched(&once, "x.mod", false).expect("a switch");
        assert_eq!(twice.disabled.iter().filter(|id| *id == "x.mod").count(), 1);
    }

    #[test]
    fn the_rows_show_loaded_and_refused_mods_once_each() {
        let loaded = ["a.mod".to_owned(), "b.mod".to_owned()];
        let rejected = ["b.mod".to_owned(), "off.mod".to_owned()];
        let manager = ModManager::new(settings(ModsMode::All), None, &loaded, &rejected);
        let rows = manager.rows();
        let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids, ["a.mod", "b.mod", "off.mod"]);
        assert!(rows[0].loaded && rows[0].enabled);
        assert!(!rows[2].loaded && !rows[2].enabled, "off.mod is in the disabled list");
    }

    #[test]
    fn a_switch_without_a_config_folder_changes_nothing() {
        let manager = ModManager::new(settings(ModsMode::All), None, &["a.mod".to_owned()], &[]);
        assert!(manager.toggle(0).is_err());
        assert!(manager.rows()[0].enabled, "the failed switch leaves the state as it was");
        assert!(manager.toggle(9).is_err(), "an unknown row changes nothing");
    }

    #[test]
    fn a_switch_in_a_mods_table_file_keeps_the_mods_own_tables() {
        let scratch = std::env::temp_dir().join(format!("nfsmw-manager-table-{}", std::process::id()));
        let path = scratch.join("settings.toml");
        std::fs::create_dir_all(&scratch).unwrap();
        std::fs::write(&path, "[mods]\nmode = \"all\"\n[mods.a-mod]\nkey = \"value\"\n").unwrap();
        let manager = ModManager::new(ModsSettings::default(), Some(path.clone()), &["a-mod".to_owned()], &[]);
        assert_eq!(manager.toggle(0), Ok(false));
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(crate::settings::mods::parse_list(&text, DISABLED_KEY), ["a-mod"]);
        assert_eq!(
            crate::settings::mods::mod_section(&text, "a-mod").and_then(|t| t.get("key").cloned()),
            Some("value".into())
        );
        assert!(text.contains("mode"), "the mode stays in the table");
        let _ = std::fs::remove_dir_all(scratch);
    }

    #[test]
    fn a_switch_is_saved_and_the_run_keeps_the_mod_until_the_next_start() {
        let scratch = std::env::temp_dir().join(format!("nfsmw-manager-{}", std::process::id()));
        let path = scratch.join("settings.toml");
        let manager = ModManager::new(ModsSettings::default(), Some(path.clone()), &["a.mod".to_owned()], &[]);
        assert_eq!(manager.toggle(0), Ok(false));
        let saved = crate::settings::mods::read_list(&path, DISABLED_KEY);
        assert_eq!(saved, ["a.mod"], "the file now lists the switched-off mod");
        let row = &manager.rows()[0];
        assert!(!row.enabled && row.loaded, "the run still has the mod loaded");
        let _ = std::fs::remove_dir_all(scratch);
    }
}

#[test]
fn title_prefers_short_caption_and_falls_back_to_name_or_id() {
    for (fields, expected) in
        [("title='Short'\nname='Long name'", "Short"), ("name='Readable'", "Readable"), ("title='  '", "test.id")]
    {
        assert_eq!(title(&toml::from_str(&format!("[mod]\n{fields}")).unwrap(), "test.id"), expected);
    }
}
