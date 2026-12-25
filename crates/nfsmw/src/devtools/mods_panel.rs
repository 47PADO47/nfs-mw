//! The Mods panel (F3): every mod with its switch and why it is not running, the settings of each, what each changes and which one wins
//! where two change the same file, and where the other games are that some mods read (`docs/devtools.md`).

use std::collections::BTreeMap;

use blackbox_modding::host::MenuKind;

use super::kit::{self, Asked, Dock, Entry, Fmt, Shell};
use super::panels::Panel;
use crate::modding::RowInfo;
use crate::modding::changes::{Changes, FileChange};
use crate::modding::manager::{Need, Row};
use crate::modding::other_games::{OtherGame, Place, Source};

const PAGES: [&str; 4] = ["Mods", "One mod", "Overlaps", "Other games"];
const LIST: usize = 0;
const ONE: usize = 1;
const OVERLAPS: usize = 2;
/// More files than this are counted, not listed.
const LISTED: usize = 200;

/// What the panel remembers while the game runs.
#[derive(Default)]
pub(super) struct State {
    pub page: usize,
    /// The mod on the page of one mod.
    pub chosen: Option<String>,
    /// Where the page of one mod was opened from, and what was searched there: back returns to it.
    from: (usize, String),
    /// Back was asked for: the search to put back in the next pass.
    returning: Option<String>,
    /// What the mods change, read when the panel first opens.
    pub changes: Option<Changes>,
    /// The folders being typed, by game.
    folders: BTreeMap<&'static str, String>,
}

/// What the panel shows.
#[derive(Default)]
pub(super) struct View {
    /// The mods, in the order the mod manager has them.
    pub rows: Vec<Row>,
    pub settings: Vec<RowInfo>,
    pub games: Vec<Place>,
    /// What the chosen mod needs, and how many models and textures of the game it replaces.
    pub needs: Vec<Need>,
    pub replaced: (usize, usize),
    /// The models and textures more than one mod replaces, a line each.
    pub clashes: Vec<String>,
    pub message: Option<String>,
}

/// What the panel asks for.
#[derive(Debug, PartialEq)]
pub(super) enum Ask {
    /// Flip the switch of the mod at this place of the manager's list.
    Switch(usize),
    /// Give a setting of a mod this value (a button is pressed).
    Set(u64, f32),
    Folder(&'static OtherGame, String),
}

pub(super) fn show(ctx: &egui::Context, state: &mut State, view: &View) -> Vec<Ask> {
    let mut asks = Vec::new();
    if let Some(searched) = state.returning.take() {
        kit::search_for(ctx, &searched);
    }
    let on = view.rows.iter().filter(|row| row.loaded).count();
    let shell = Shell {
        panel: Panel::Mods,
        sections: &PAGES,
        status: format!("{on} of {} running", view.rows.len()),
        message: view.message.as_deref(),
        dock: Dock::Left,
    };
    let mut page = state.page;
    let mut go = None;
    shell.show(
        ctx,
        &mut page,
        |_| {},
        |ui, at| {
            if view.rows.is_empty() {
                kit::note(ui, "No mods were found, or the game was started without them.");
            }
            if kit::searching(ui.ctx()) {
                go = list(ui, state, view, &mut asks);
                for row in &view.rows {
                    settings(ui, view, row, &mut asks);
                }
                return;
            }
            match at {
                LIST => go = list(ui, state, view, &mut asks),
                ONE => one(ui, state, view, &mut asks),
                OVERLAPS => go = overlaps(ui, state, view),
                _ => games(ui, state, view, &mut asks),
            }
        },
    );
    // The Back row has chosen its page already.
    if state.returning.is_none() {
        state.page = page;
    }
    if let Some(id) = go {
        state.from = (page, kit::searched(ctx));
        state.chosen = Some(id);
        state.page = ONE;
        kit::leave_search(ctx);
    }
    asks
}

const STUCK: &str = "Not running";

/// Where a mod stands: in the list's groups, and in a few words beside its switch.
fn standing(row: &Row) -> (&'static str, String) {
    match (row.enabled, row.loaded) {
        (true, false) => match &row.reason {
            Some(reason) => (STUCK, reason.clone()),
            None => ("Mods", "after a restart".to_owned()),
        },
        (false, true) => ("Mods", "after a restart".to_owned()),
        _ => ("Mods", String::new()),
    }
}

/// What stands beside a mod in the list: its switch, and what there is to know about it.
fn detail(view: &View, row: &Row, group: &str, words: &str) -> String {
    let on = if row.enabled { "On" } else { "Off" };
    if group == STUCK {
        return format!("{words}, {}", on.to_lowercase());
    }
    if !words.is_empty() {
        return format!("{on} {words}");
    }
    match view.settings.iter().any(|setting| setting.owner == row.id) {
        true => format!("has settings, {}", on.to_lowercase()),
        false => on.to_owned(),
    }
}

/// Every mod with its switch, those that are on but not running first. A mod keeps its place when it is switched. Gives the one
/// that was picked.
fn list(ui: &mut egui::Ui, state: &State, view: &View, asks: &mut Vec<Ask>) -> Option<String> {
    let mut rows: Vec<(usize, &Row, &'static str, String)> = view
        .rows
        .iter()
        .enumerate()
        .map(|(at, row)| {
            let (group, words) = standing(row);
            (at, row, group, words)
        })
        .collect();
    rows.sort_by_key(|(_, row, group, _)| (*group != STUCK, row.title.to_lowercase()));
    let entries: Vec<Entry> = rows
        .iter()
        .map(|(_, row, group, words)| Entry {
            name: row.title.clone(),
            detail: detail(view, row, group, words),
            chosen: state.chosen.as_deref() == Some(row.id.as_str()),
            varies: true,
            tag: group,
            words: format!("{} {}", row.id, row.about),
            ..Entry::default()
        })
        .collect();
    let help = "Opens the mod: its settings and what it changes. Left and right switch it on and off.";
    match kit::list(ui, "mods", &entries, help)? {
        Asked::Vary { at, .. } => {
            asks.push(Ask::Switch(rows[at].0));
            None
        }
        Asked::Take(at) | Asked::Remove(at) => Some(rows[at].1.id.clone()),
    }
}

fn one(ui: &mut egui::Ui, state: &mut State, view: &View, asks: &mut Vec<Ask>) {
    let chosen = state.chosen.as_deref();
    let Some((at, row)) = view.rows.iter().enumerate().find(|(_, row)| Some(row.id.as_str()) == chosen) else {
        kit::note(ui, "Choose a mod on the first page.");
        return;
    };
    // A controller has its own button for it, and its first row is the switch.
    if !kit::pad(ui.ctx())
        && kit::action(ui, "All mods", "Back", "Back to where this mod was opened. Escape does the same.")
    {
        state.back();
        return;
    }
    kit::heading(ui, &row.title);
    let help = match row.live {
        true => "Takes effect at once.",
        false => "Takes effect when the game starts again.",
    };
    let mut on = row.enabled;
    if kit::toggle(ui, "On", &mut on, None, help) {
        asks.push(Ask::Switch(at));
    }
    let (_, words) = standing(row);
    if !words.is_empty() {
        kit::warn(ui, &words);
    }
    if !row.about.is_empty() {
        kit::note(ui, &row.about);
    }
    settings(ui, view, row, asks);
    needs(ui, view);
    changes(ui, state.changes.as_ref(), view, row);
    kit::heading(ui, "About");
    kit::stat(ui, "Id", &row.id);
    kit::stat(ui, "Version", &row.version);
    let whose = if row.ordered { "yours" } else { "its own" };
    kit::stat(ui, "Priority", &format!("{} ({whose})", row.priority));
}

fn settings(ui: &mut egui::Ui, view: &View, row: &Row, asks: &mut Vec<Ask>) {
    let mut own = view.settings.iter().filter(|setting| setting.owner == row.id).peekable();
    if own.peek().is_none() {
        return;
    }
    kit::heading(ui, &format!("Settings of {}", row.title));
    for setting in own {
        if let Some(value) = setting_row(ui, setting) {
            asks.push(Ask::Set(setting.handle, value));
        }
    }
}

/// One setting, as the control its kind has. Gives the value it was set to.
fn setting_row(ui: &mut egui::Ui, setting: &RowInfo) -> Option<f32> {
    let (label, help) = (setting.label.as_str(), setting.help.as_str());
    match &setting.kind {
        MenuKind::Toggle => {
            let mut on = setting.value >= 0.5;
            kit::toggle(ui, label, &mut on, setting.default >= 0.5, help).then(|| f32::from(u8::from(on)))
        }
        MenuKind::Slider { min, max, .. } => {
            let mut value = setting.value;
            kit::slider(ui, label, &mut value, *min..=*max, setting.default, Fmt::NUMBER, help).then_some(value)
        }
        MenuKind::List { choices } => {
            let all: Vec<usize> = (0..choices.len()).collect();
            let mut at = setting.value as usize;
            let name = |at: &usize| choices.get(*at).cloned().unwrap_or_default();
            kit::pick_named(ui, label, &mut at, &all, setting.default as usize, name, help).then_some(at as f32)
        }
        MenuKind::Button => kit::action(ui, label, "Press", help).then_some(0.0),
    }
}

fn needs(ui: &mut egui::Ui, view: &View) {
    if view.needs.is_empty() {
        return;
    }
    kit::heading(ui, "Works with");
    for need in &view.needs {
        match need.met {
            true => kit::note(ui, &need.text),
            false => kit::warn(ui, &need.text),
        }
    }
}

fn changes(ui: &mut egui::Ui, changes: Option<&Changes>, view: &View, row: &Row) {
    kit::heading(ui, "What it changes");
    let (models, textures) = view.replaced;
    for (label, count) in [("Models of the game", models), ("Textures of the game", textures)] {
        if count > 0 {
            kit::stat(ui, label, &count.to_string());
        }
    }
    let files = changes.map(|changes| changes.of(&row.id)).unwrap_or_default();
    let of = |pick: &dyn Fn(&FileChange) -> bool| files.iter().filter(|file| pick(file)).collect::<Vec<_>>();
    let unused = of(&|file| file.loses_to.is_some());
    let replaced = of(&|file| file.stock && file.loses_to.is_none());
    let added = of(&|file| !file.stock && file.loses_to.is_none());
    if !unused.is_empty() {
        kit::warn(ui, "Another mod's copy is used instead of some of its files, so what they change is not there.");
    }
    let instead = |file: &FileChange| file.loses_to.clone().unwrap_or_default();
    let over = |file: &FileChange| match file.wins_over.len() {
        0 => String::new(),
        _ => format!("over {}", file.wins_over.join(", ")),
    };
    group(ui, "Files not used", &unused, &instead);
    group(ui, "Files of the game it replaces", &replaced, &over);
    group(ui, "Files it adds", &added, &over);
    if files.is_empty() && models + textures == 0 {
        kit::note(ui, "No files or models of the game.");
    }
}

fn group(ui: &mut egui::Ui, title: &str, files: &[&FileChange], detail: &dyn Fn(&FileChange) -> String) {
    if files.is_empty() {
        return;
    }
    kit::group(ui, &format!("{title}: {}", files.len()), |ui| {
        for file in files.iter().take(LISTED) {
            kit::stat(ui, &file.path.to_ascii_uppercase(), &detail(file));
        }
        if files.len() > LISTED {
            kit::note(ui, &format!("And {} more.", files.len() - LISTED));
        }
    });
}

/// The files more than one mod ships. Gives the mod to look at.
fn overlaps(ui: &mut egui::Ui, state: &State, view: &View) -> Option<String> {
    let shared = state.changes.as_ref().map(Changes::shared).unwrap_or_default();
    let title = |id: &str| view.rows.iter().find(|row| row.id == id).map_or(id, |row| row.title.as_str()).to_owned();
    kit::note(
        ui,
        "The game uses one copy of a file. Named is the mod whose copy it uses; the others' copies do nothing.",
    );
    let entries: Vec<Entry> = shared
        .iter()
        .map(|file| Entry {
            name: file.path.to_ascii_uppercase(),
            detail: format!("{}, over {}", title(&file.winner), file.losers.len()),
            words: file.losers.join(" "),
            ..Entry::default()
        })
        .collect();
    let asked = match entries.is_empty() {
        true => None,
        false => kit::list(ui, "overlaps", &entries, "Opens the mod whose copy is used."),
    };
    if !view.clashes.is_empty() {
        kit::group(ui, &format!("Models and textures: {}", view.clashes.len()), |ui| {
            for line in view.clashes.iter().take(LISTED) {
                kit::note(ui, line);
            }
        });
    }
    match asked? {
        Asked::Take(at) | Asked::Remove(at) | Asked::Vary { at, .. } => Some(shared[at].winner.clone()),
    }
}

fn games(ui: &mut egui::Ui, state: &mut State, view: &View, asks: &mut Vec<Ask>) {
    kit::note(
        ui,
        "Some mods read the files of another game you own. Say once where it is; every mod that needs it uses that.",
    );
    for place in &view.games {
        kit::heading(ui, place.game.name);
        let now = place.dir.display().to_string();
        let typed = state.folders.entry(place.game.id).or_insert_with(|| now.clone());
        let help = "The folder the game is installed in. Empty: look next to this game. Takes effect when the game starts again.";
        if kit::text(ui, "Folder", typed, "not installed", help) && *typed != now {
            asks.push(Ask::Folder(place.game, typed.clone()));
        }
        match (place.found(), place.missing) {
            (Some(_), _) if place.source == Source::Beside => kit::note(ui, "Found next to this game."),
            (Some(_), _) => kit::note(ui, "Found."),
            (None, Some(file)) => kit::warn(ui, &format!("Not this game: {file} is not in the folder.")),
            (None, None) => kit::note(ui, "Not found. Only the mods that need it are left out."),
        }
    }
}

impl State {
    /// One step back inside the panel: from a mod to where it was opened. False: there is none, so the panel closes.
    pub(super) fn back(&mut self) -> bool {
        if self.page != ONE {
            return false;
        }
        let (page, searched) = std::mem::take(&mut self.from);
        self.page = page;
        self.returning = Some(searched);
        true
    }

    /// Go to the page called `name`, or to the page of the mod that has it in its id or title.
    pub(super) fn go_to(&mut self, name: &str, rows: &[Row]) -> Option<()> {
        if let Some(page) = PAGES.iter().position(|page| page.eq_ignore_ascii_case(name)) {
            self.page = page;
            return Some(());
        }
        let word = name.to_lowercase();
        let row = rows.iter().find(|row| row.id.contains(&word) || row.title.to_lowercase().contains(&word))?;
        self.chosen = Some(row.id.clone());
        self.page = ONE;
        Some(())
    }

    /// What was typed for `game` is saved: show what is there now.
    pub(super) fn forget(&mut self, game: &OtherGame) {
        self.folders.remove(game.id);
    }
}

#[cfg(test)]
#[path = "mods_panel_tests.rs"]
mod tests;
