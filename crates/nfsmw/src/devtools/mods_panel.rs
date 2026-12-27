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

const PAGES: [&str; 4] = ["Mods", "Details", "Overlaps", "Other games"];
const LIST: usize = 0;
const ONE: usize = 1;
const OVERLAPS: usize = 2;
/// More files than this are counted, not listed.
const LISTED: usize = 200;

/// What the panel remembers while the game runs.
#[derive(Default)]
pub(super) struct State {
    pub page: usize,
    filters: browser::Filters,
    preview: browser::Preview,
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
    pub broken: Vec<String>,
    pub settings: Vec<RowInfo>,
    pub games: Vec<Place>,
    /// What the chosen mod needs, and how many models and textures of the game it replaces.
    pub needs: Vec<Need>,
    pub replaced: (usize, usize),
    /// Of the files in its `textures/` folder: how many the game has used so far, and how many there are.
    pub texture_files: Option<(usize, usize)>,
    /// The models and textures more than one mod replaces, a line each.
    pub clashes: Vec<String>,
    pub message: Option<String>,
}

/// What the panel asks for.
#[derive(Debug, PartialEq)]
pub(super) enum Ask {
    /// Flip the switch of the mod at this place of the manager's list.
    Switch(usize),
    Prefer(String),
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
            if view.rows.is_empty() && view.broken.is_empty() {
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

#[path = "mods_browser.rs"]
mod browser;
use browser::{list, standing};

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
    browser::summary(ui, row, &mut state.preview);
    let help = match row.live {
        true => "Takes effect at once.",
        false => "Takes effect when the game starts again.",
    };
    let mut on = row.enabled;
    if kit::toggle(ui, "Enabled", &mut on, None, help) {
        asks.push(Ask::Switch(at));
    }
    let (_, words) = standing(row);
    if !words.is_empty() {
        kit::warn(ui, &words);
    }
    settings(ui, view, row, asks);
    needs(ui, view, asks);
    if state.changes.as_ref().is_some_and(|c| c.shadowed(&row.id))
        && kit::action(
            ui,
            "File priority",
            "Move to top",
            "Give this mod priority over every other mod after a restart.",
        )
    {
        asks.push(Ask::Prefer(row.id.clone()));
    }
    changes(ui, state.changes.as_ref(), view, row);
    browser::contents(ui, row);
    browser::credits(ui, row);
    kit::group(ui, "Technical", |ui| {
        kit::stat(ui, "ID", &row.id);
        let whose = match row.ordered {
            true => "yours",
            false => "its own",
        };
        kit::stat(ui, "Priority", &format!("{} ({whose})", row.priority));
        if let Some(sets) = row.details.inventory().groups.get("Replacement sets") {
            for set in sets.iter().take(LISTED) {
                kit::note(ui, set);
            }
        }
    });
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

fn needs(ui: &mut egui::Ui, view: &View, asks: &mut Vec<Ask>) {
    if view.needs.is_empty() {
        return;
    }
    kit::heading(ui, "Works with");
    for need in &view.needs {
        match need.met {
            true => kit::note(ui, &need.text),
            false => kit::warn(ui, &need.text),
        }
        if let Some(fix) = &need.fix
            && let Some(at) = view.rows.iter().position(|row| row.id == fix.id && row.enabled != fix.enable)
            && kit::action(ui, &view.rows[at].title, fix.label(), &need.text)
        {
            asks.push(Ask::Switch(at));
        }
    }
}

fn changes(ui: &mut egui::Ui, changes: Option<&Changes>, view: &View, row: &Row) {
    let (models, textures) = view.replaced;
    let files = changes.map(|changes| changes.of(&row.id)).unwrap_or_default();
    if files.is_empty() && models + textures == 0 && view.texture_files.is_none() {
        return;
    }
    kit::heading(ui, "What it changes");
    for (label, count) in [("scenery model", models), ("texture", textures)] {
        if count > 0 {
            let end = match count {
                1 => "",
                _ => "s",
            };
            kit::note(ui, &format!("Replaces {count} {label}{end}."));
        }
    }
    if let Some((used, all)) = view.texture_files {
        kit::stat(ui, "Texture files", &format!("{used} of {all} used"));
    }
    let of = |pick: &dyn Fn(&FileChange) -> bool| files.iter().filter(|file| pick(file)).collect::<Vec<_>>();
    let shared = of(&|file| !file.shared_with.is_empty());
    let replaced = of(&|file| file.stock && file.shared_with.is_empty());
    let added = of(&|file| !file.stock && file.shared_with.is_empty());
    let list = |ui: &mut egui::Ui| {
        for file in shared.iter().take(LISTED) {
            kit::note(ui, &file.sharing());
        }
    };
    match shared.len() {
        0..=3 => list(ui),
        n => kit::group(ui, &format!("Shared files ({n})"), list),
    }
    group(ui, "Replaces", &replaced);
    group(ui, "Adds", &added);
}

fn group(ui: &mut egui::Ui, title: &str, files: &[&FileChange]) {
    if files.is_empty() {
        return;
    }
    let noun = match files.len() {
        1 => "file",
        _ => "files",
    };
    kit::group(ui, &format!("{title} {} {noun}", files.len()), |ui| {
        for file in files.iter().take(LISTED) {
            kit::note(ui, &file.path.to_ascii_uppercase());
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
    kit::note(ui, "The game reads one copy of each file. A shared file can include changes from several mods.");
    let entries: Vec<Entry> = shared
        .iter()
        .map(|file| Entry {
            name: file.path.to_ascii_uppercase(),
            detail: format!("From {}", title(&file.winner)),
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
        let name = match name.eq_ignore_ascii_case("One mod") {
            true => "Details",
            false => name,
        };
        if let Some(page) = PAGES.iter().position(|page| page.eq_ignore_ascii_case(name)) {
            self.page = page;
            return Some(());
        }
        let word = name.to_lowercase();
        if name.eq_ignore_ascii_case("problems") {
            self.page = LIST;
            self.filters =
                browser::Filters { status: nfsmw_config::modding::catalog::Filter::Problems, ..Default::default() };
            return Some(());
        }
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
