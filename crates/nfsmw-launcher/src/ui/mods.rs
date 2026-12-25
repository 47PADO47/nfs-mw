//! The list of mods: the one that wins over the others at the top.

use std::rc::Rc;

use eframe::egui::{Align2, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, pos2, vec2};

use super::theme::{self, QUIET, SIGNAL, TEXT};
use super::widgets::{self, Mark, Tone};
use crate::app::{App, Pick};
use crate::library::{Item, Library};
use nfsmw_config::settings::mods::ModsMode;

const ROW: f32 = 46.0;

/// A mod that is dragged to another place.
struct Dragged(usize);

/// What was done in the list.
enum Act {
    Choose(String),
    Toggle(String),
    Move(usize, usize),
}

impl App {
    pub fn show_mods(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let library = Rc::clone(&self.library);
        widgets::title(ui, "Mods");
        self.show_message(ui);
        ui.horizontal(|ui| {
            if widgets::button(ui, Tone::Main, "Add a zip").clicked() {
                self.pick(&ctx, Pick::ModArchive);
            }
            if widgets::button(ui, Tone::Plain, "Add a folder").clicked() {
                self.pick(&ctx, Pick::ModFolder);
            }
            let hint = eframe::egui::RichText::new("Search").color(QUIET);
            ui.add_sized(
                vec2(200.0, 32.0),
                TextEdit::singleline(&mut self.mods.search)
                    .hint_text(hint)
                    .font(theme::body(16.0))
                    .vertical_align(eframe::egui::Align::Center),
            );
            if library.is_ordered() && widgets::button_sized(ui, Tone::Plain, "Forget my order", 15.0).clicked() {
                self.forget_order(&ctx);
            }
        });
        if let Some(job) = &self.adding {
            widgets::progress(ui, job.progress.part());
        }
        if library.mode != ModsMode::All {
            let line = match library.mode {
                ModsMode::Off => "Mods are off in the game's config file, so none of these load.",
                _ => "Only mods that are switched on here load. A new one starts switched off.",
            };
            widgets::marked(ui, Mark::Caution, line);
        }
        if library.items.is_empty() {
            let line = if self.reading.is_some() {
                "Reading the mods"
            } else {
                "No mods yet. Drop a zip or a folder on this window to add one."
            };
            widgets::text(ui, line);
            return;
        }
        let known = |id: &String| library.items.iter().any(|item| item.row.id == *id);
        if !self.mods.chosen.as_ref().is_some_and(known) {
            self.mods.chosen = library.items.first().map(|item| item.row.id.clone());
        }
        ui.add_space(4.0);
        let room = ui.available_rect_before_wrap();
        let split = room.left() + (room.width() * 0.47).max(330.0);
        let left = Rect::from_min_max(room.min, pos2(split - 12.0, room.bottom()));
        let right = Rect::from_min_max(pos2(split + 12.0, room.top()), room.max);
        let act = ui.scope_builder(UiBuilder::new().max_rect(left), |ui| self.list(ui, &library)).inner;
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| self.show_mod(ui, &library));
        match act {
            None => {}
            Some(Act::Choose(id)) => self.mods.chosen = Some(id),
            Some(Act::Toggle(id)) => self.toggle_mod(&ctx, &id),
            Some(Act::Move(from, to)) => self.move_mod(&ctx, from, to),
        }
    }

    fn list(&self, ui: &mut Ui, library: &Library) -> Option<Act> {
        let word = self.mods.search.trim().to_lowercase();
        let has = |item: &&(usize, &Item)| {
            let row = &item.1.row;
            [&row.title, &row.id, &row.about].iter().any(|text| text.to_lowercase().contains(&word))
        };
        let all: Vec<(usize, &Item)> = library.items.iter().enumerate().collect();
        let shown: Vec<&(usize, &Item)> = all.iter().filter(has).collect();
        let on = library.items.iter().filter(|item| item.row.loaded).count();
        widgets::quiet(
            ui,
            format!("{on} of {} on. Where two change the same thing, the upper one wins.", library.items.len()),
        );
        for (folder, reason) in library.broken.iter().filter(|_| word.is_empty()).take(4) {
            widgets::marked(ui, Mark::Bad, &format!("{folder} is not a mod that works: {reason}"));
        }
        let mut act = None;
        ui.spacing_mut().item_spacing.y = 4.0;
        ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW, shown.len(), |ui, rows| {
            for (index, item) in &shown[rows] {
                let done = ui.push_id(&item.row.id, |ui| self.row(ui, *index, item)).inner;
                act = act.take().or(done);
            }
        });
        act
    }

    fn row(&self, ui: &mut Ui, index: usize, item: &Item) -> Option<Act> {
        let chosen = self.mods.chosen.as_deref() == Some(item.row.id.as_str());
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, ROW), Sense::click_and_drag());
        let lit = response.hovered() || response.has_focus();
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, theme::raised());
        if lit || chosen {
            painter.rect_filled(rect, 0.0, SIGNAL.gamma_multiply(if chosen { 0.22 } else { 0.12 }));
        }
        if chosen {
            painter.rect_filled(Rect::from_min_size(rect.min, vec2(5.0, rect.height())), 0.0, SIGNAL);
        }
        if chosen || response.has_focus() {
            let edge = if response.has_focus() { TEXT } else { SIGNAL };
            painter.rect_stroke(rect, 0.0, Stroke::new(1.3, edge), StrokeKind::Inside);
        }
        response.dnd_set_drag_payload(Dragged(index));
        if response.dragged() {
            painter.rect_filled(rect, 0.0, SIGNAL.gamma_multiply(0.25));
        }
        if response.dnd_hover_payload::<Dragged>().is_some_and(|from| from.0 != index) {
            painter.hline(rect.x_range(), rect.top() - 2.0, Stroke::new(3.0, SIGNAL));
        }
        let dropped = response.dnd_release_payload::<Dragged>().map(|from| Act::Move(from.0, index));
        let colour = if item.row.enabled { TEXT } else { QUIET };
        let left = rect.left_center() + vec2(66.0, 0.0);
        let width = rect.width() - 106.0;
        let (line, wrong) = standing(item);
        widgets::line(ui, left - vec2(0.0, 9.0), width, &item.row.title, theme::strong(15.5), colour);
        widgets::line(
            ui,
            left + vec2(0.0, 10.0),
            width,
            &line,
            theme::body(13.0),
            if wrong { theme::CAUTION } else { QUIET },
        );
        if wrong {
            Mark::Caution.paint(ui.painter(), rect.right_center() - vec2(20.0, 0.0));
        }
        let number = format!("{}", index + 1);
        if !wrong {
            ui.painter().text(
                rect.right_center() - vec2(12.0, 0.0),
                Align2::RIGHT_CENTER,
                number,
                theme::body(13.0),
                QUIET,
            );
        }
        let place = Rect::from_center_size(rect.left_center() + vec2(33.0, 0.0), vec2(46.0, 22.0));
        let pressed = ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
            widgets::switch(ui, &item.row.title, item.row.enabled)
        });
        if pressed.inner {
            return Some(Act::Toggle(item.row.id.clone()));
        }
        // Moving to it with the arrow keys shows it too.
        (response.clicked() || response.gained_focus()).then(|| Act::Choose(item.row.id.clone())).or(dropped)
    }
}

/// The small line under a mod's name, and whether something is wrong.
pub fn standing(item: &Item) -> (String, bool) {
    let row = &item.row;
    if row.enabled && !row.loaded {
        return (row.reason.clone().unwrap_or_else(|| "it cannot load".to_owned()), true);
    }
    let mut parts = vec![summary(item)];
    if !item.settings.is_empty() {
        parts.push("has settings".to_owned());
    }
    if row.ordered {
        parts.push("moved by you".to_owned());
    }
    (parts.join(", "), false)
}

/// What a mod says of itself, else who made it, else what it brings.
fn summary(item: &Item) -> String {
    let about = item.row.about.lines().next().unwrap_or_default().trim();
    if !about.is_empty() {
        return about.to_owned();
    }
    if !item.authors.is_empty() {
        return format!("By {}", item.authors);
    }
    match item.files {
        0 => format!("Version {}", item.row.version),
        1 => "1 file".to_owned(),
        files => format!("{files} files"),
    }
}
