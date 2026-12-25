//! The mods as the next start of the game will find them: the same folders, the same rules and the same config file as the game's own
//! Mods panel (`nfsmw-config`), read without starting anything.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use blackbox_modding::host::{
    Candidate, HostOffer, InterfaceOffer, MANIFEST_FILE, MenuKind, Policy, Rejected, Setting, discover, parse, resolve,
};
use game_install::GameDir;
use nfsmw_config::modding::changes::Changes;
use nfsmw_config::modding::manager::{ModManager, Need, Row};
use nfsmw_config::modding::priority::{self, Priorities};
use nfsmw_config::modding::{layers, menu_store, other_games, policy, row_value};
use nfsmw_config::settings::mods::{ALLOWLIST_KEY, DISABLED_KEY, ModsMode, ModsSettings, parse_list, read_mode};
use toml::Table;

use crate::order::{self, Place};

/// Pictures a mod may show of itself, in its folder. The first one there is used.
const PICTURES: [&str; 6] = ["preview.png", "preview.jpg", "screenshot.png", "screenshot.jpg", "icon.png", "icon.jpg"];

/// One mod.
#[derive(Debug, Clone)]
pub struct Item {
    /// What the shared manager knows: id, title, switch, why it is left out.
    pub row: Row,
    pub place: Place,
    pub needs: Vec<Need>,
    pub authors: String,
    pub settings: Vec<Shown>,
    pub picture: Option<PathBuf>,
    pub dir: PathBuf,
    /// Its folder is a link; this is where it leads.
    pub linked_to: Option<PathBuf>,
    /// It puts other models or textures in the place of the game's.
    pub replaces: bool,
    /// How many files it adds to the game or puts in the place of the game's.
    pub files: usize,
    /// It has program code of its own.
    pub has_code: bool,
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
    pub items: Vec<Item>,
    /// Folders that hold no readable mod, with the reason.
    pub broken: Vec<(String, String)>,
    pub changes: Changes,
    pub mode: ModsMode,
    manager: ModManager,
    priorities: Priorities,
}

/// The mods the player chose, as the config file says it. The game puts the command line and the environment on top.
fn choice(text: &str, config: &Table) -> ModsSettings {
    ModsSettings {
        mode: read_mode(config, "the config file").unwrap_or_default(),
        allowlist: parse_list(text, ALLOWLIST_KEY),
        disabled: parse_list(text, DISABLED_KEY),
    }
}

/// What the game offers, as far as it can be known without starting it. The interfaces are the game's to check, so every one a mod asks
/// for counts as there.
fn offer(config: &Table, game: Option<&Path>, roots: &[PathBuf]) -> HostOffer {
    let mut offer = policy::offer();
    let env = |name: &str| std::env::var(name).ok();
    offer.installs = other_games::offers(&other_games::find(config, &env, game.unwrap_or(Path::new(""))));
    for dir in roots.iter().flat_map(|root| crate::game_files::subfolders(root)) {
        let Some(manifest) = std::fs::read_to_string(dir.join(MANIFEST_FILE)).ok().and_then(|text| parse(&text).ok())
        else {
            continue;
        };
        for asked in manifest.required_interfaces {
            let known = offer.interfaces.iter_mut().find(|known| known.id == asked.id);
            match known {
                Some(known) if known.version.minor < asked.version.minor => known.version = asked.version,
                Some(_) => {}
                None => offer.interfaces.push(InterfaceOffer { id: asked.id, version: asked.version }),
            }
        }
    }
    offer
}

impl Library {
    /// Read the mods in `roots`. `game` is the player's install, to tell which files of the game a mod replaces.
    pub fn read(config_file: &Path, roots: &[PathBuf], game: Option<&Path>) -> Self {
        let text = std::fs::read_to_string(config_file).unwrap_or_default();
        let config: Table = text.parse().unwrap_or_default();
        let settings = choice(&text, &config);
        let priorities = priority::read(&config);
        let offer = offer(&config, game, roots);
        let asked = policy::policy(&settings);
        let mode = settings.mode;
        let run = resolve(discover(roots, &asked, &offer));
        let loaded: Vec<String> = run.ordered.iter().map(|candidate| candidate.manifest.id.clone()).collect();
        let refused: Vec<String> = run.rejected.iter().filter_map(|rejected| rejected.id.clone()).collect();
        let mut manager = ModManager::new(settings, Some(config_file.to_path_buf()), &loaded, &refused);
        manager.set_priorities(priorities.clone());
        // Every mod, on or off, for its folder and its place.
        let mut all = resolve(discover(roots, &Policy::All, &offer));
        let mut folders: BTreeMap<String, PathBuf> = BTreeMap::new();
        for candidate in run.ordered.iter().chain(&all.ordered) {
            folders.entry(candidate.manifest.id.clone()).or_insert_with(|| candidate.dir.clone());
            manager.describe(&candidate.manifest.id, &candidate.dir, None);
        }
        for Rejected { id, dir, reason, .. } in &run.rejected {
            if let Some(id) = id {
                folders.entry(id.clone()).or_insert_with(|| dir.clone());
                manager.describe(id, dir, Some(reason));
            }
        }
        priority::apply(&mut all.ordered, &priorities);
        let changes = read_changes(game, &loaded, &run.ordered, &priorities);
        let ranks: BTreeMap<&str, usize> =
            all.ordered.iter().enumerate().map(|(at, candidate)| (candidate.manifest.id.as_str(), at)).collect();
        let items = manager.rows().into_iter().filter_map(|row| {
            let dir = folders.get(&row.id)?;
            let rank = ranks.get(row.id.as_str()).copied().unwrap_or(usize::MAX);
            Some(item(row, dir, rank, &text, &manager, &offer))
        });
        let mut items: Vec<Item> = items.collect();
        items.sort_by_key(|item| order::rank(&item.place));
        let broken = run.rejected.iter().filter(|rejected| rejected.id.is_none());
        let broken = broken.map(|rejected| (rejected.folder.clone(), rejected.reason.to_string())).collect();
        Self { items, broken, changes, mode, manager, priorities }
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

/// The files under `dir`, some folders deep. Links in it are not followed.
fn count_files(dir: &Path, deep: u32) -> usize {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let count = |entry: std::fs::DirEntry| match entry.file_type() {
        Ok(kind) if kind.is_dir() && deep > 0 => count_files(&entry.path(), deep - 1),
        Ok(kind) => usize::from(kind.is_file()),
        Err(_) => 0,
    };
    entries.map(count).sum()
}

fn item(row: Row, dir: &Path, rank: usize, config: &str, manager: &ModManager, offer: &HostOffer) -> Item {
    let manifest = std::fs::read_to_string(dir.join(MANIFEST_FILE)).ok().and_then(|text| parse(&text).ok());
    let labels = Labels::read(dir);
    let settings = manifest.iter().flat_map(|manifest| &manifest.settings).map(|setting| {
        let saved = menu_store::saved_in(config, &row.id, &setting.id);
        let value = row_value::fit(&setting.kind, saved.unwrap_or(setting.default));
        Shown { setting: labels.translate(setting), value }
    });
    Item {
        settings: settings.collect(),
        needs: manager.needs(&row.id, offer),
        place: Place {
            id: row.id.clone(),
            own: manifest.as_ref().map_or(0, |manifest| manifest.priority),
            priority: row.priority,
            loaded: rank,
        },
        authors: manifest.as_ref().map(|manifest| manifest.authors.join(", ")).unwrap_or_default(),
        has_code: manifest.is_some_and(|manifest| manifest.library.file_for(std::env::consts::OS).is_some()),
        picture: PICTURES.iter().map(|name| dir.join(name)).find(|path| path.is_file()),
        linked_to: link(dir),
        files: count_files(&dir.join("files"), 8),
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

/// The English texts of a mod's own catalogue (`lang/en`), for settings that name a message instead of a text.
struct Labels(BTreeMap<String, String>);

impl Labels {
    fn read(dir: &Path) -> Self {
        let files = std::fs::read_dir(dir.join("lang/en")).into_iter().flatten().flatten().map(|entry| entry.path());
        let texts = files.filter(|path| path.extension().is_some_and(|ext| ext == "ftl"));
        let texts: Vec<String> = texts.filter_map(|path| std::fs::read_to_string(path).ok()).collect();
        let lines = texts.iter().flat_map(|text| text.lines()).filter(|line| !line.starts_with(['#', ' ', '\t']));
        let pairs = lines.filter_map(|line| line.split_once('='));
        Self(pairs.map(|(id, text)| (id.trim().to_owned(), text.trim().to_owned())).collect())
    }

    fn text(&self, text: &str) -> String {
        self.0
            .get(text)
            .filter(|found| !found.is_empty() && !found.contains('{'))
            .map_or(text, String::as_str)
            .to_owned()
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
