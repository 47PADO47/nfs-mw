//! The mods as the next start of the game will find them: the same folders, the same rules and the same config file as the game's own
//! Mods panel (`nfsmw-config`), read without starting anything.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use blackbox_modding::host::{
    Candidate, HostOffer, MANIFEST_FILE, MenuKind, Policy, RejectReason, Rejected, Setting, discover, parse, resolve,
};
use game_install::GameDir;
use nfsmw_config::modding::changes::Changes;
use nfsmw_config::modding::manager::{ModManager, Need, Row};
use nfsmw_config::modding::priority::{self, Priorities};
use nfsmw_config::modding::{layers, live, menu_store, other_games, policy, row_value};
use nfsmw_config::settings::mods::{ALLOWLIST_KEY, DISABLED_KEY, ModsMode, ModsSettings, parse_list, read_mode};
use toml::Table;

use crate::i18n::Language;
use crate::order::{self, Place};

/// One mod.
#[derive(Debug, Clone)]
pub struct Item {
    /// What the shared manager knows: id, title, switch, why it is left out.
    pub row: Row,
    pub rejection: Option<RejectReason>,
    pub place: Place,
    pub needs: Vec<Need>,
    pub previous: Option<PathBuf>,
    pub source: Option<String>,
    pub settings: Vec<Shown>,
    pub pictures: Vec<PathBuf>,
    pub dir: PathBuf,
    /// Its folder is a link; this is where it leads.
    pub linked_to: Option<PathBuf>,
    /// It puts other models or textures in the place of the game's.
    pub replaces: bool,
    /// It has program code of its own.
    pub has_code: bool,
    pub dependencies: BTreeMap<String, semver::VersionReq>,
    pub recommends: BTreeMap<String, semver::VersionReq>,
    pub conflicts: BTreeMap<String, semver::VersionReq>,
    /// The other games whose files it reads, by id.
    pub games: Vec<String>,
}

/// A setting of a mod with its value.
#[derive(Debug, Clone)]
pub struct Shown {
    pub setting: Setting,
    pub value: f32,
}

/// Every mod, the one that wins over the others first.
#[derive(Debug, Default)]
pub struct Library {
    pub language: Language,
    pub items: Vec<Item>,
    /// Folders that hold no readable mod, with the reason.
    pub broken: Vec<(String, RejectReason)>,
    pub changes: Changes,
    pub hints: crate::sources::repair::Hints,
    pub mode: ModsMode,
    manager: ModManager,
    priorities: Priorities,
}

/// The mods the player chose, as the config file says it. The game puts the command line and the environment on top.
pub(crate) fn choice(text: &str, config: &Table) -> ModsSettings {
    ModsSettings {
        mode: read_mode(config, "the config file").unwrap_or_default(),
        allowlist: parse_list(text, ALLOWLIST_KEY),
        disabled: parse_list(text, DISABLED_KEY),
    }
}

impl Library {
    /// Read the mods in `roots`. `game` is the player's install, to tell which files of the game a mod replaces.
    pub fn read(config_file: &Path, roots: &[PathBuf], game: Option<&Path>, language: Language) -> Self {
        let text = std::fs::read_to_string(config_file).unwrap_or_default();
        let config: Table = text.parse().unwrap_or_default();
        let settings = choice(&text, &config);
        let priorities = priority::read(&config);
        let mut offer = policy::offer();
        offer.installs = other_games::offers(&other_games::find(
            &config,
            &|name| std::env::var(name).ok(),
            game.unwrap_or(Path::new("")),
        ));
        let asked = policy::policy(&settings);
        let mode = settings.mode;
        let switchable = live::switchable(roots, &offer, &asked);
        let widened = live::widened(asked, &switchable);
        offer.interfaces = policy::interfaces();
        let run = resolve(discover(roots, &widened, &offer));
        let loaded: Vec<String> = run.ordered.iter().map(|candidate| candidate.manifest.id.clone()).collect();
        let refused: Vec<String> = run.rejected.iter().filter_map(|rejected| rejected.id.clone()).collect();
        let mut manager = ModManager::new(settings, Some(config_file.to_path_buf()), &loaded, &refused);
        manager.set_live(switchable);
        manager.set_priorities(priorities.clone());
        // Every mod, on or off, for its folder and its place.
        let all = resolve(discover(roots, &Policy::All, &offer));
        let mut folders: BTreeMap<String, PathBuf> = BTreeMap::new();
        for candidate in &run.ordered {
            folders.entry(candidate.manifest.id.clone()).or_insert_with(|| candidate.dir.clone());
            manager.describe(&candidate.manifest.id, &candidate.dir, None);
        }
        let mut rejected = BTreeMap::new();
        for Rejected { id, dir, reason, .. } in &run.rejected {
            if let Some(id) = id {
                folders.entry(id.clone()).or_insert_with(|| dir.clone());
                manager.describe(id, dir, Some(reason));
                rejected.insert(id, reason);
            }
        }
        let changes = read_changes(game, &loaded, &run.ordered, &priorities);
        // Keep disabled mods in their usual slots. Fill the remaining slots in actual load order.
        let mut active = loaded.iter().map(String::as_str);
        let mut order: Vec<&str> = all
            .ordered
            .iter()
            .map(|c| c.manifest.id.as_str())
            .map(|id| match loaded.iter().any(|a| a == id) {
                true => active.next().unwrap_or(id),
                false => id,
            })
            .collect();
        order.extend(active);
        let ranks: BTreeMap<&str, usize> = order.into_iter().enumerate().map(|(i, id)| (id, i)).collect();
        let items = manager.rows().into_iter().filter_map(|row| {
            let dir = folders.get(&row.id)?;
            let rank = ranks.get(row.id.as_str()).copied().unwrap_or(usize::MAX);
            let rejection = rejected.get(&row.id).map(|reason| (*reason).clone());
            let mut item = item(row, dir, rank, &text, &manager, &offer, language);
            item.rejection = rejection;
            Some(item)
        });
        let mut items: Vec<Item> = items.collect();
        items.sort_by_key(|item| order::rank(&item.place));
        let broken = run.rejected.iter().filter(|rejected| rejected.id.is_none());
        let broken = broken.map(|rejected| (rejected.folder.clone(), rejected.reason.clone())).collect();
        let hints = match items.iter().any(|i| !i.dependencies.is_empty()) {
            true => crate::sources::repair::Hints::read(&config_file.with_file_name("launcher.toml")),
            false => Default::default(),
        };
        Self { language, items, broken, changes, mode, manager, priorities, hints }
    }

    /// Switch a mod on or off, in the config file. The library is read again after it.
    pub fn toggle(&self, id: &str) -> Result<(), String> {
        let at = self.manager.rows().iter().position(|row| row.id == id).ok_or("the mod is not there any more")?;
        self.manager.toggle(at).map(drop)
    }

    /// Move a mod to another place in the list, in the config file.
    pub fn shift(&self, config_file: &Path, from: usize, to: usize) -> Result<(), String> {
        let mut places: Vec<Place> = self.items.iter().map(|item| item.place.clone()).collect();
        order::shift(&mut places, from, to);
        priority::save(config_file, &order::to_save(&places, &self.priorities))
    }

    /// Whether the player gave an order at all.
    pub fn is_ordered(&self) -> bool {
        !self.priorities.is_empty()
    }
}

/// Which mod's copy of each file the game will use.
fn read_changes(game: Option<&Path>, loaded: &[String], found: &[Candidate], priorities: &Priorities) -> Changes {
    let mut found = found.to_vec();
    priority::apply(&mut found, priorities);
    let Some(mut dir) = game.and_then(|game| GameDir::open(game).ok()) else { return Changes::default() };
    layers::apply(&mut dir, &layers::plan(loaded, &found));
    Changes::read(&dir)
}

fn item(
    row: Row,
    dir: &Path,
    rank: usize,
    config: &str,
    manager: &ModManager,
    offer: &HostOffer,
    language: Language,
) -> Item {
    let manifest = std::fs::read_to_string(dir.join(MANIFEST_FILE)).ok().and_then(|text| parse(&text).ok());
    row.details.inventory();
    let labels = Labels::read(dir, language);
    let mut needs = manager.needs(&row.id, offer);
    if language == Language::Ru
        && let Some(manifest) = &manifest
    {
        crate::i18n::mod_reason::requirements(&mut needs, manifest, offer);
    }
    let settings = manifest.iter().flat_map(|manifest| &manifest.settings).map(|setting| {
        let saved = menu_store::saved_in(config, &row.id, &setting.id);
        let value = row_value::fit(&setting.kind, saved.unwrap_or(setting.default));
        Shown { setting: labels.translate(setting), value }
    });
    Item {
        rejection: None,
        settings: settings.collect(),
        needs,
        place: Place {
            id: row.id.clone(),
            own: manifest.as_ref().map_or(0, |manifest| manifest.priority),
            priority: row.priority,
            loaded: rank,
        },
        previous: crate::versions::previous(dir, &row.id),
        source: crate::sources::origin(dir),
        dependencies: manifest
            .iter()
            .flat_map(|m| &m.dependencies)
            .map(|d| (d.id.clone(), d.requirement.clone()))
            .collect(),
        recommends: manifest
            .iter()
            .flat_map(|m| &m.recommends)
            .map(|d| (d.id.clone(), d.requirement.clone()))
            .collect(),
        conflicts: manifest.iter().flat_map(|m| &m.conflicts).map(|d| (d.id.clone(), d.requirement.clone())).collect(),
        games: manifest.iter().flat_map(|m| &m.installs).map(|need| need.id.clone()).collect(),
        has_code: manifest.is_some_and(|manifest| manifest.library.file_for(std::env::consts::OS).is_some()),
        pictures: crate::ui::pictures::installed(dir, row.details.picture()),
        linked_to: link(dir),
        replaces: dir.join("replace").is_dir(),
        dir: dir.to_path_buf(),
        row,
    }
}

/// Where `dir` leads when it is a link (a folder junction on Windows, a symbolic link elsewhere).
pub fn link(dir: &Path) -> Option<PathBuf> {
    std::fs::symlink_metadata(dir).ok().filter(|data| data.file_type().is_symlink())?;
    Some(std::fs::read_link(dir).unwrap_or_default())
}

/// Save the value of a mod's setting, where the game keeps it.
pub fn save_setting(config_file: &Path, id: &str, setting: &Setting, value: f32) -> Result<(), String> {
    let value = row_value::saved_value(&setting.kind, row_value::fit(&setting.kind, value));
    let text = std::fs::read_to_string(config_file).unwrap_or_default();
    let changed: Table = menu_store::with_saved(&text, id, &setting.id, value)?.parse().map_err(|e| format!("{e}"))?;
    crate::config::edit(config_file, |table| *table = changed).map_err(|error| format!("{error:#}"))
}

/// Resolve a mod's own setting labels in the selected language, with its English catalogue as fallback.
struct Labels(blackbox_i18n::Strings);

impl Labels {
    fn read(dir: &Path, language: Language) -> Self {
        use blackbox_i18n::{Catalog, Source};

        let locale = language.locale();
        let sources: Vec<_> = locale
            .chain()
            .into_iter()
            .map(|locale| {
                let entries = std::fs::read_dir(dir.join("lang").join(locale.to_string()));
                let mut paths: Vec<_> = entries
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.extension().is_some_and(|ext| ext == "ftl"))
                    .collect();
                paths.sort();
                let files = paths
                    .iter()
                    .filter_map(|path| {
                        let name = path.file_name()?.to_string_lossy().into_owned();
                        Some((name, std::fs::read_to_string(path).ok()?))
                    })
                    .collect();
                Source { namespace: "settings".into(), locale, origin: dir.display().to_string(), files }
            })
            .collect();
        let (catalog, problems) = Catalog::build(&sources, false);
        for problem in problems {
            log::warn!("{problem}");
        }
        Self(blackbox_i18n::Strings::new(locale, Vec::new(), catalog))
    }

    fn text(&self, text: &str) -> String {
        self.0
            .try_text("settings", text, &blackbox_i18n::Args::new())
            .filter(|found| !found.is_empty())
            .unwrap_or_else(|| text.to_owned())
    }

    fn translate(&self, setting: &Setting) -> Setting {
        let mut setting = setting.clone();
        setting.label = self.text(&setting.label);
        setting.help = self.text(&setting.help);
        if let MenuKind::List { choices } = &mut setting.kind {
            choices.iter_mut().for_each(|choice| *choice = self.text(choice));
        }
        setting
    }
}

#[cfg(test)]
#[path = "library_tests.rs"]
pub mod tests;
