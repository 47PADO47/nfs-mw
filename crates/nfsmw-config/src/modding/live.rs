//! Which mods can be switched on and off while the game runs (docs/specs/mod-manager.md): the ones that only put other models and
//! textures in the place of the game's. The replacements in effect are worked out again whenever they change, so such a mod is loaded
//! even while it is off, and only its sets are left out.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use blackbox_modding::content::{REPLACE_FOLDER, ReplaceSet, TextureSource, parse_replace_set};
use blackbox_modding::host::{Candidate, HostOffer, Policy, discover};

use super::layers::FILES_FOLDER;
use super::manager::metadata;

/// The tables of a manifest that ask nothing of the game at start-up. Another one (`[music]`, `[career]`) does.
const PLAIN_TABLES: [&str; 14] = [
    "mod",
    "manager",
    "api",
    "games",
    "content",
    "load",
    "dependencies",
    "conflicts",
    "recommends",
    "requires",
    "optional",
    "installs",
    "setting",
    "library",
];
/// The folders of a mod that hold nothing that stays in effect while the mod is off.
const PLAIN_FOLDERS: [&str; 3] = [REPLACE_FOLDER, FILES_FOLDER, "roads"];

/// The mods in `roots` that can be switched while the game runs, among those this game can run. `policy` says which mods the player
/// has on: a mod that one of them depends on, or clashes with, is switched at the start only.
pub fn switchable(roots: &[PathBuf], offer: &HostOffer, policy: &Policy) -> BTreeSet<String> {
    if matches!(policy, Policy::Off) {
        return BTreeSet::new();
    }
    let found = discover(roots, &Policy::All, offer).candidates;
    let on = |candidate: &&Candidate| policy.allows(&candidate.manifest.id);
    let tied: BTreeSet<&str> = found
        .iter()
        .filter(on)
        .flat_map(|candidate| candidate.manifest.dependencies.iter().chain(&candidate.manifest.conflicts))
        .map(|other| other.id.as_str())
        .collect();
    let free = |candidate: &&Candidate| {
        let manifest = &candidate.manifest;
        let alone = manifest.dependencies.is_empty() && manifest.conflicts.is_empty();
        alone && !tied.contains(manifest.id.as_str()) && only_replaces(candidate)
    };
    found.iter().filter(free).map(|candidate| candidate.manifest.id.clone()).collect()
}

/// `policy` with the mods in `live` let in: they load whether they are on or off.
pub fn widened(policy: Policy, live: &BTreeSet<String>) -> Policy {
    match policy {
        Policy::Except(mut off) => {
            off.retain(|id| !live.contains(id));
            match off.is_empty() {
                true => Policy::All,
                false => Policy::Except(off),
            }
        }
        other => other,
    }
}

/// Whether the mod does nothing but replace models and textures, with files nothing else of the game reads.
fn only_replaces(candidate: &Candidate) -> bool {
    if candidate.library.is_some() || !candidate.dir.join(REPLACE_FOLDER).is_dir() {
        return false;
    }
    let Some(manifest) = metadata(&candidate.dir, &candidate.manifest.id) else { return false };
    let tables_known =
        manifest.as_table().is_some_and(|table| table.keys().all(|key| PLAIN_TABLES.contains(&key.as_str())));
    if !tables_known || !folders(&candidate.dir).iter().all(|name| PLAIN_FOLDERS.contains(&name.as_str())) {
        return false;
    }
    let Some(sets) = sets(&candidate.dir) else { return false };
    let used: BTreeSet<String> = sets.iter().flat_map(files_of).collect();
    let mut shipped = Vec::new();
    list_files(&candidate.dir.join(FILES_FOLDER), "", &mut shipped);
    sets.iter().all(|set| set.always && set.adds.is_empty()) && shipped.iter().all(|file| used.contains(file))
}

/// The replacement sets of the mod, or `None` when there are none or one does not read.
fn sets(dir: &Path) -> Option<Vec<ReplaceSet>> {
    let files = toml_files(&dir.join(REPLACE_FOLDER));
    let read =
        |path: &PathBuf| parse_replace_set(path.file_stem()?.to_str()?, &std::fs::read_to_string(path).ok()?).ok();
    let sets: Vec<ReplaceSet> = files.iter().map(read).collect::<Option<_>>()?;
    (!sets.is_empty()).then_some(sets)
}

/// The files of the mod's layer a set reads, in lower case.
fn files_of(set: &ReplaceSet) -> Vec<String> {
    let pictures = set.texture_entries.iter().filter_map(|entry| match &entry.source {
        TextureSource::File(path) => Some(path),
        TextureSource::Pack(_) => None,
    });
    let all = set.geometry.iter().chain(&set.textures).chain(pictures);
    all.map(|path| path.replace('\\', "/").to_ascii_lowercase()).collect()
}

fn folders(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect()
}

/// Every file below `dir`, as a lower-case path under `under`.
fn list_files(dir: &Path, under: &str, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = format!("{under}{}", entry.file_name().to_string_lossy().to_ascii_lowercase());
        match entry.path().is_dir() {
            true => list_files(&entry.path(), &format!("{name}/"), out),
            false => out.push(name),
        }
    }
}

fn toml_files(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("toml")))
        .collect()
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
