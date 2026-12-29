//! Resolve a selection against this snapshot and the installed library, before asking for consent.
use super::{Alternative, Entry, Install, Listing};
use crate::i18n::t;
use crate::library::{Item, Library};
use nfsmw_config::modding::other_games::{KNOWN, Place};
use semver::{Version, VersionReq};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Status {
    #[default]
    All,
    New,
    Update,
    Installed,
}

impl Status {
    pub fn accepts(self, status: Self) -> bool {
        self == Self::All || self == status || (self == Self::Installed && status == Self::Update)
    }
}

impl Entry {
    pub fn installed<'a>(&self, library: &'a Library) -> Option<&'a Item> {
        library.items.iter().find(|i| i.row.id == self.id)
    }

    pub fn status(&self, library: &Library) -> Status {
        match self.installed(library).or_else(|| self.alternative(library)) {
            None => Status::New,
            Some(i) if self.comparison(&i.row.version).is_some_and(|o| o.is_gt()) => Status::Update,
            Some(_) => Status::Installed,
        }
    }

    pub fn conflict(&self, other: &Item) -> bool {
        let row = &other.row;
        row.enabled
            && row.id != self.id
            && (self.conflicts_with(&row.id, &row.version)
                || other
                    .conflicts
                    .get(&self.id)
                    .is_some_and(|req| Version::parse(&self.version).is_ok_and(|v| req.matches(&v))))
    }

    pub fn features(&self) -> impl Iterator<Item = &str> {
        self.requires.get("features").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str())
    }

    pub fn missing_game(&self, places: &[Place]) -> Option<String> {
        let id = self.installs.keys().find(|id| !places.iter().any(|p| p.game.id == *id && p.found().is_some()))?;
        Some(KNOWN.iter().find(|g| g.id == id).map_or_else(|| id.clone(), |g| g.name.into()))
    }
}

#[derive(Default, Debug)]
pub struct Selection {
    /// Explicit marks, in click order. Dependencies disappear with the last parent that needs them.
    pub roots: Vec<usize>,
    pub order: Vec<usize>,
    pub needed_by: BTreeMap<usize, usize>,
}

pub struct Catalog<'a> {
    pub list: &'a Listing,
    pub library: &'a Library,
    pub places: &'a [Place],
    pub setup: Option<&'a crate::choices::SetupGames>,
}

/// A game's name where there is little room.
pub fn game_name(id: &str) -> &str {
    match id {
        "nfsc" => "Carbon",
        "nfsmw2012" => "Most Wanted (2012)",
        other => other,
    }
}

fn satisfies(requirement: &str, version: &str) -> bool {
    VersionReq::parse(requirement).is_ok_and(|req| Version::parse(version).is_ok_and(|v| req.matches(&v)))
}

impl Catalog<'_> {
    /// The setup ticks restrict manual marks too. The regular page still permits manual installation.
    pub fn blocked_game(&self, entry: &Entry) -> Option<String> {
        let games = self.setup?;
        let palmont = entry.features().any(|id| id == "palmont");
        let mut needs = entry.installs.keys().map(String::as_str).chain(palmont.then_some("nfsc"));
        let id = needs
            .find(|id| !games.selected(id) || !self.places.iter().any(|p| p.game.id == *id && p.found().is_some()))?;
        Some(t!("mod-needs", name = game_name(id)))
    }

    pub fn available_marks(&self, marks: &Selection) -> Selection {
        let roots = marks.roots.iter().copied().filter(|&n| self.resolve(vec![n]).is_ok()).collect();
        self.resolve(roots).unwrap_or_default()
    }

    /// Expand the graph without recursing through untrusted input. A failed addition never changes earlier marks.
    pub fn resolve(&self, roots: Vec<usize>) -> Result<Selection, String> {
        let entries = &self.list.mods;
        let mut pending = roots.clone();
        let mut included: BTreeMap<_, _> = roots.iter().map(|&n| (entries[n].id.as_str(), n)).collect();
        let mut needed_by = BTreeMap::new();
        let mut at = 0;
        while at < pending.len() {
            let n = pending[at];
            let entry = &entries[n];
            at += 1;
            if let Some(reason) = self.blocked_game(entry) {
                return Err(reason);
            }
            if entry.blocked() {
                return Err(t!("sources-entry-code", name = &entry.name));
            }
            let alternative =
                entry.installed(self.library).is_none().then(|| entry.alternative(self.library)).flatten();
            for old in &self.library.items {
                if entry.conflict(old) && alternative.is_none_or(|a| a.row.id != old.row.id) {
                    return Err(t!("sources-conflict", name = &old.row.title));
                }
            }
            for (id, requirement) in &entry.dependencies {
                if included.contains_key(id.as_str())
                    || self.library.items.iter().any(|i| i.row.id == *id && satisfies(requirement, &i.row.version))
                {
                    continue;
                }
                let Some(dep) = entries.iter().position(|e| e.id == *id) else {
                    return Err(t!(
                        "sources-entry-dependency",
                        name = &entry.name,
                        id = id,
                        version = requirement.to_string()
                    ));
                };
                included.insert(entries[dep].id.as_str(), dep);
                pending.push(dep);
            }
        }
        // A later addition can also replace a previously sufficient installed dependency.
        let mut edges = BTreeMap::<usize, Vec<usize>>::new();
        let mut counts = vec![0; entries.len()];
        for &n in &pending {
            let entry = &entries[n];
            for id in entry.conflicts.keys() {
                if let Some(&other) = included.get(id.as_str())
                    && entry.conflicts_with(id, &entries[other].version)
                {
                    return Err(t!("sources-entry-conflict", name = &entry.name, other = &entries[other].name));
                }
            }
            for (id, req) in &entry.dependencies {
                let Some(&dep) = included.get(id.as_str()) else { continue };
                if !satisfies(req, &entries[dep].version) {
                    return Err(t!("sources-entry-dependency", name = &entry.name, id = id, version = req.to_string()));
                }
                edges.entry(dep).or_default().push(n);
                counts[n] += 1;
                needed_by.entry(dep).or_insert(n);
            }
        }
        let mut order: Vec<_> = pending.iter().copied().filter(|&n| counts[n] == 0).collect();
        let mut next = 0;
        while next < order.len() {
            for &child in edges.get(&order[next]).into_iter().flatten() {
                counts[child] -= 1;
                if counts[child] == 0 {
                    order.push(child);
                }
            }
            next += 1;
        }
        if order.len() != pending.len() {
            return Err(t!("sources-cycle"));
        }
        Ok(Selection { roots, order, needed_by })
    }

    pub fn toggle(&self, marks: &mut Selection, n: usize) -> Result<(), String> {
        let mut roots = marks.roots.clone();
        if marks.order.contains(&n) {
            if let Some(&parent) = marks.needed_by.get(&n) {
                return Err(t!("sources-unmark-parent", name = &self.list.mods[parent].name));
            }
            roots.retain(|&i| i != n);
            *marks = self.resolve(roots)?;
            return Ok(());
        }
        roots.push(n);
        *marks = self.resolve(roots)?;
        Ok(())
    }

    pub fn select_all(&self, marks: &mut Selection, shown: &[usize]) -> BTreeMap<usize, String> {
        let mut skipped = BTreeMap::new();
        for &n in shown {
            if marks.order.contains(&n) {
                continue;
            }
            let item = &self.list.mods[n];
            if item.status(self.library) == Status::Installed {
                skipped.insert(n, t!("sources-already-installed"));
                continue;
            }
            let mut roots = marks.roots.clone();
            roots.push(n);
            let plan = match self.resolve(roots) {
                Ok(plan) => plan,
                Err(reason) => {
                    skipped.insert(n, reason);
                    continue;
                }
            };
            let mut reason = None;
            for &added in &plan.order {
                if marks.order.contains(&added) {
                    continue;
                }
                let candidate = &self.list.mods[added];
                if let Some(game) = candidate.missing_game(self.places) {
                    reason = Some(t!("sources-setup-game", name = game));
                    break;
                }
                if let Some(old) = self.library.items.iter().find(|i| candidate.conflict(i)) {
                    reason = Some(t!("sources-conflict", name = &old.row.title));
                    break;
                }
            }
            if let Some(why) = reason {
                skipped.insert(n, why);
                continue;
            }
            *marks = plan;
        }
        skipped
    }

    pub fn clear_visible(&self, marks: &mut Selection, shown: &[usize]) -> Result<(), String> {
        let visible: BTreeSet<_> = shown.iter().copied().collect();
        *marks = self.resolve(marks.roots.iter().copied().filter(|n| !visible.contains(n)).collect())?;
        Ok(())
    }

    pub fn requests(&self, marks: &Selection, root: &Path, config: &Path) -> Vec<Install> {
        marks
            .order
            .iter()
            .map(|&n| {
                let entry = &self.list.mods[n];
                let installed = entry.installed(self.library);
                let previous = installed.map(|i| (i.row.version.clone(), i.source.clone()));
                let alternative = installed
                    .is_none()
                    .then(|| entry.alternative(self.library))
                    .flatten()
                    .map(|old| Alternative::new(config.to_owned(), old));
                let folder = installed.and_then(|i| i.dir.parent()).unwrap_or(root);
                Install {
                    snapshot: self.list.snapshot.clone(),
                    entry: entry.clone(),
                    root: folder.to_owned(),
                    previous,
                    alternative,
                }
            })
            .collect()
    }
}
