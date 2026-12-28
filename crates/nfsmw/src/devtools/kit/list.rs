//! A long list to choose from, with its own search: cars, places, saved things. Each entry is a row.
use egui::{Id, Key, Rect, Sense, Ui, pos2, vec2};

use super::row::{elided, matches};
use super::{Help, look, look::Look, with};

/// One entry of a list.
#[derive(Clone, Debug, Default)]
pub(crate) struct Entry {
    pub name: String,
    /// Said beside the name, in small letters; searched too.
    pub detail: String,
    /// Entries with the same tag stand under one heading.
    pub tag: &'static str,
    pub chosen: bool,
    /// The entry can be deleted.
    pub removable: bool,
    /// The entry comes in several kinds, and `detail` names the one that is up: left and right ask for another.
    pub varies: bool,
    /// Optional switch with its own mouse target. The rest of the row opens the entry.
    pub toggle: Option<bool>,
    /// Searched, not shown.
    pub words: String,
}

/// What was asked of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Take(usize),
    Remove(usize),
    /// The next kind of the entry, or the one before.
    Vary {
        at: usize,
        forward: bool,
    },
}

/// A list with a search field over it when it is long. Only the entries in view are drawn in full.
pub(crate) fn list(ui: &mut Ui, id: &str, entries: &[Entry], help: &str) -> Option<Asked> {
    draw(ui, id, entries, help, 12)
}

/// Use the shell's search alone when this list already has its own filters.
pub(crate) fn filtered_list(ui: &mut Ui, id: &str, entries: &[Entry], help: &str) -> Option<Asked> {
    draw(ui, id, entries, help, usize::MAX)
}

fn draw(ui: &mut Ui, id: &str, entries: &[Entry], help: &str, search_above: usize) -> Option<Asked> {
    if super::only_changed(ui.ctx()) {
        return None;
    }
    let scope = with(ui.ctx(), |state| state.scope).unwrap_or(Id::NULL).with(("list", id));
    let mut query: String = ui.data(|data| data.get_temp(scope)).unwrap_or_default();
    if entries.len() > search_above {
        let field = look::field(&mut query).id(scope.with("field")).hint_text("Filter");
        ui.add_sized(vec2(ui.available_width(), look::row_height(ui)), field.vertical_align(egui::Align::Center));
        ui.data_mut(|data| data.insert_temp(scope, query.clone()));
    }
    let query = query.trim().to_lowercase();
    let global = with(ui.ctx(), |state| state.query.clone());
    // A controller comes back to the entry that is chosen, else starts at the first.
    let begin = entries.iter().position(|entry| entry.chosen);
    if begin.is_some() && with(ui.ctx(), |state| std::mem::take(&mut state.focus_first)) {
        ui.memory_mut(|memory| memory.request_focus(scope.with(begin.unwrap_or_default())));
    }
    let mut asked = None;
    let mut tag = "";
    let mut shown = 0;
    for (at, entry) in entries.iter().enumerate() {
        let texts = [entry.name.as_str(), entry.detail.as_str(), entry.tag, entry.words.as_str()];
        if !matches(&query, &texts) || !matches(&global, &texts) {
            continue;
        }
        if entry.tag != tag {
            tag = entry.tag;
            super::section::draw_heading(ui, tag);
        }
        shown += 1;
        asked = line(ui, scope.with(at), at, entry, help).or(asked);
    }
    if shown == 0 && global.is_empty() {
        super::note(ui, "Nothing matches.");
    }
    with(ui.ctx(), |state| state.rows += shown);
    asked
}

fn line(ui: &mut Ui, id: Id, at: usize, entry: &Entry, help: &str) -> Option<Asked> {
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), look::row_height(ui) * 0.95));
    let response = ui.interact(rect, id, Sense::click());
    if ui.is_enabled() && with(ui.ctx(), |state| std::mem::take(&mut state.focus_first)) {
        response.request_focus();
    }
    let focused = response.has_focus();
    let hovered = ui.rect_contains_pointer(rect);
    if focused || hovered {
        let text = match entry.removable {
            true => format!("{help} Delete or X removes it."),
            false => help.to_owned(),
        };
        let help = Some(Help { title: entry.name.clone(), text, changed: false });
        with(ui.ctx(), |state| match focused {
            true => state.focused = help,
            false => state.hovered = help,
        });
    }
    let mut asked = response.clicked().then_some(Asked::Take(at));
    if !ui.is_rect_visible(rect) {
        return asked;
    }
    let look = Look::of(ui.visuals());
    let fill = match (focused, hovered) {
        (true, _) => look.accent.gamma_multiply(0.16),
        (false, true) => egui::Color32::from_white_alpha(9),
        (false, false) => egui::Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, fill);
    let ink = match (entry.toggle, entry.chosen) {
        (Some(false), _) => look.muted,
        (_, true) => look.accent,
        _ => look.text,
    };
    let mut right = rect.right() - 10.0;
    if let Some(on) = entry.toggle {
        let control = rect.shrink2(vec2(10., 2.));
        let pill = super::controls::switch(ui, control, look, on);
        let hit = ui.interact(pill.expand(4.), id.with("toggle"), Sense::CLICK);
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() })
            });
        }
        let key = match on {
            true => Key::ArrowLeft,
            false => Key::ArrowRight,
        };
        if hit.clicked() || (focused && ui.input(|i| i.key_pressed(key))) {
            asked = Some(Asked::Vary { at, forward: !on });
        }
        right = pill.left() - 10.;
    }
    if entry.removable {
        let place = Rect::from_center_size(pos2(right - 8.0, rect.center().y), vec2(24.0, rect.height()));
        let cross = ui.interact(place, id.with("remove"), Sense::CLICK);
        let ink = match cross.hovered() {
            true => Look::BAD,
            false => look.faint,
        };
        look::cross(ui, place.center(), 8.0, ink);
        let key = focused && ui.input(|i| i.key_pressed(super::keys::RESET) || i.key_pressed(Key::Delete));
        if cross.clicked() || key {
            asked = Some(Asked::Remove(at));
        }
        right -= 28.0;
    }
    if entry.varies {
        let filter = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
        if focused {
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
        }
        let keys = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
        let room = elided(ui, &entry.detail, look::small(ui), look.muted, rect.width() * 0.45).size().x;
        let places = [(right - room - 28.0, "‹", false, keys.0), (right - 6.0, "›", true, keys.1)];
        for (x, sign, forward, key) in places {
            let place = Rect::from_center_size(pos2(x, rect.center().y), vec2(22.0, rect.height()));
            let arrow = ui.interact(place, id.with(sign), Sense::CLICK);
            let ink = match arrow.hovered() {
                true => look.text,
                false => look.muted,
            };
            ui.painter().text(place.center(), egui::Align2::CENTER_CENTER, sign, look::body(ui), ink);
            if arrow.clicked() || (focused && key) {
                asked = Some(Asked::Vary { at, forward });
            }
        }
        right -= 17.0;
    }
    let detail = elided(ui, &entry.detail, look::small(ui), look.muted, rect.width() * 0.45);
    ui.painter().galley(
        pos2(right - detail.size().x, rect.center().y - detail.size().y / 2.0),
        detail.clone(),
        look.muted,
    );
    let arrow = 22.0 * f32::from(u8::from(entry.varies));
    let room = right - detail.size().x - arrow - rect.left() - 20.0;
    let name = elided(ui, &entry.name, look::body(ui), ink, room);
    ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - name.size().y / 2.0), name, ink);
    asked
}
