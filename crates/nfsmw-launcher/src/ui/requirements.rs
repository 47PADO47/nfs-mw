//! Human-readable relationships between installed mods. Installation always goes through Sources.
use super::widgets::{self, Mark, Tone};
use crate::i18n::t;
use crate::{
    app::App,
    library::{Item, Library},
};
use eframe::egui::Ui;
use semver::{Version, VersionReq};

enum Action<'a> {
    Switch(&'a str, bool),
    Install(&'a str, &'a VersionReq, bool),
}

struct Note<'a> {
    label: String,
    action: Option<Action<'a>>,
    met: bool,
}

fn matches(req: &VersionReq, item: &Item) -> bool {
    Version::parse(&item.row.version).is_ok_and(|v| req.matches(&v))
}

fn name(item: &Item) -> String {
    match item.row.title == item.row.id {
        true => short(&item.row.id),
        false => item.row.title.clone(),
    }
}

fn short(id: &str) -> String {
    id.split_once('.').map_or(id, |(_, title)| title).replace(['-', '_', '.'], " ")
}

fn relations<'a>(library: &'a Library, item: &'a Item) -> Vec<Note<'a>> {
    let mut notes = Vec::new();
    for (id, req) in &item.dependencies {
        let other = library.items.iter().find(|i| i.row.id == *id);
        let hint = library.hints.title(id, req);
        let title = other.map(name).or_else(|| hint.map(str::to_owned)).unwrap_or_else(|| short(id));
        let (label, action, met) = match other {
            Some(m) if !matches(req, m) => {
                (t!("mod-needs-version", name = title), Some(Action::Install(id, req, hint.is_some())), false)
            }
            Some(m) if !m.row.enabled => (t!("mod-needs", name = title), Some(Action::Switch(id, true)), false),
            Some(m) if m.row.loaded => (t!("mod-works-with", name = title), None, true),
            Some(_) => (t!("mod-needs-loaded", name = title), None, false),
            None => (t!("mod-needs", name = title), Some(Action::Install(id, req, hint.is_some())), false),
        };
        notes.push(Note { label, action, met });
    }
    for other in &library.items {
        let id = &other.row.id;
        if !other.row.enabled || id == &item.row.id {
            continue;
        }
        if item.row.enabled
            && (item.conflicts.get(id).is_some_and(|req| matches(req, other))
                || other.conflicts.get(&item.row.id).is_some_and(|req| matches(req, item)))
        {
            notes.push(Note {
                label: t!("mod-conflicts", name = name(other)),
                action: Some(Action::Switch(id, false)),
                met: false,
            });
            continue;
        }
        if other.row.loaded && item.recommends.get(id).is_some_and(|req| matches(req, other)) {
            notes.push(Note { label: t!("mod-works-with", name = name(other)), action: None, met: true });
        }
    }
    notes
}

pub(super) fn problem(library: &Library, item: &Item) -> String {
    relations(library, item)
        .into_iter()
        .find(|note| !note.met)
        .map(|note| note.label)
        .or_else(|| rejection(item))
        .unwrap_or_else(|| t!("mod-cannot-load"))
}

fn rejection(item: &Item) -> Option<String> {
    let english = item.row.reason.as_deref()?;
    Some(
        item.rejection
            .as_ref()
            .map_or_else(|| english.to_owned(), |reason| crate::i18n::mod_reason::show(reason, english)),
    )
}

impl App {
    pub(super) fn requirements(&mut self, ui: &mut Ui, library: &Library, item: &Item) {
        let notes = relations(library, item);
        if item.row.enabled
            && !item.row.loaded
            && !notes.iter().any(|note| !note.met)
            && let Some(reason) = rejection(item)
        {
            widgets::marked(ui, Mark::Bad, reason);
        }
        for note in notes {
            widgets::marked(ui, Mark::of(note.met), &note.label);
            match note.action {
                Some(Action::Switch(id, on)) => {
                    let label = match on {
                        true => t!("mod-turn-on"),
                        false => t!("mod-turn-off"),
                    };
                    if widgets::button_sized(ui, Tone::Plain, label, 15.).clicked() {
                        self.toggle_mod(ui.ctx(), id);
                    }
                }
                Some(Action::Install(id, req, known)) => {
                    let label = match known {
                        true => t!("mod-install-dependency"),
                        false => t!("mod-find-source"),
                    };
                    if widgets::button_sized(ui, Tone::Main, label, 16.).clicked() {
                        self.find_requirement(ui.ctx(), id, req);
                    }
                }
                None => {}
            }
        }
        // ModManager::needs appends recommendations, conflicts and dependencies after the game requirements.
        // Present those relationships above using their structured manifest fields instead of parsing messages.
        let tail = item.recommends.len() + item.dependencies.len() + item.conflicts.len();
        for need in item.needs.iter().take(item.needs.len().saturating_sub(tail)) {
            widgets::marked(ui, Mark::of(need.met), &need.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tests::{Place, write_mod};
    #[test]
    fn only_a_current_conflict_is_shown_by_title() {
        let place = Place::new("source-current-conflict");
        write_mod(&place.mods().join("a"), "a", "[conflicts]\nb='*'\nc='*'");
        write_mod(&place.mods().join("b"), "b", "");
        let library = place.read();
        let item = library.items.iter().find(|i| i.row.id == "a").unwrap();
        let notes = relations(&library, item);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].label, "Conflicts with The b");
        library.toggle("b").unwrap();
        let library = place.read();
        let item = library.items.iter().find(|i| i.row.id == "a").unwrap();
        assert!(relations(&library, item).is_empty());
    }
}
