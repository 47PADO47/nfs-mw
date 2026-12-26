//! The list of mods: the one that wins over the others at the top.

use std::rc::Rc;

use eframe::egui::{self, Align2, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, pos2, vec2};

use super::theme::{self, QUIET, SIGNAL, TEXT};
use super::widgets::{self, Mark, Tone};
use crate::app::{App, Pick};
use crate::library::{Item, Library};
use nfsmw_config::modding::catalog::{Category, Filter};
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
        if self.browser.open {
            return self.sources(ui);
        }
        let ctx = ui.ctx().clone();
        if self.adding.is_some() || self.reading.is_some() {
            ui.disable();
        }
        let library = Rc::clone(&self.library);
        ui.horizontal(|ui| {
            widgets::title(ui, "Mods");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button_sized(ui, Tone::Plain, "Profiles", 16.).clicked() {
                    self.mods.profiles = !self.mods.profiles;
                    self.mods.sets = crate::config::read(&self.paths.config.with_file_name("mod-profiles.toml")).ok();
                }
                if widgets::button_sized(ui, Tone::Plain, "Sources", 16.).clicked() {
                    self.browser.open = true;
                    self.message = None;
                }
                let label = match self.mods.grouped {
                    true => "Load order",
                    false => "Group by category",
                };
                if widgets::button_sized(ui, Tone::Plain, label, 16.).clicked() {
                    self.mods.grouped = !self.mods.grouped;
                }
                if !self.mods.grouped
                    && library.is_ordered()
                    && widgets::button_sized(ui, Tone::Plain, "Forget my order", 15.).clicked()
                {
                    self.forget_order(&ctx);
                }
            });
        });
        self.show_message(ui);
        self.toolbar(ui, &library);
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
        if self.mods.profiles {
            self.profile_controls(ui, &library);
        }
        if library.items.is_empty() && library.broken.is_empty() {
            let line = if self.reading.is_some() {
                "Reading the mods"
            } else {
                "No mods yet. Drop a zip or a folder on this window to add one."
            };
            widgets::text(ui, line);
            return;
        }
        let word = self.mods.search.trim().to_lowercase();
        let mut shown: Vec<_> = library
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                let row = &item.row;
                self.mods.category.is_none_or(|cat| row.category() == cat)
                    && self.mods.filter.accepts(row)
                    && (word.is_empty()
                        || row.title.to_lowercase().contains(&word)
                        || row.keywords().to_lowercase().contains(&word))
            })
            .collect();
        if self.mods.grouped {
            shown.sort_by_cached_key(|(_, item)| (item.row.category(), item.row.title.to_lowercase()));
        }
        if !shown.iter().any(|(_, item)| Some(&item.row.id) == self.mods.chosen.as_ref()) {
            self.mods.chosen = shown.first().map(|(_, item)| item.row.id.clone());
        }
        ui.add_space(4.0);
        let room = ui.available_rect_before_wrap();
        let split = room.left() + (room.width() * 0.47).max(330.0);
        let left = Rect::from_min_max(room.min, pos2(split - 12.0, room.bottom()));
        let right = Rect::from_min_max(pos2(split + 12.0, room.top()), room.max);
        let act = ui.scope_builder(UiBuilder::new().max_rect(left), |ui| self.list(ui, &library, &shown)).inner;
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| self.show_mod(ui, &library));
        match act {
            None => {}
            Some(Act::Choose(id)) => self.mods.chosen = Some(id),
            Some(Act::Toggle(id)) => self.toggle_mod(&ctx, &id),
            Some(Act::Move(from, to)) => self.move_mod(&ctx, from, to),
        }
    }

    fn list(&self, ui: &mut Ui, library: &Library, shown: &[(usize, &Item)]) -> Option<Act> {
        let on = library.items.iter().filter(|item| item.row.enabled).count();
        let note = match self.mods.grouped {
            true => "Grouped by category",
            false => "Higher in the list wins",
        };
        widgets::quiet(ui, format!("{} shown   /   {on} on   /   {note}", shown.len()));
        let mut act = None;
        ui.spacing_mut().item_spacing.y = 4.;
        ScrollArea::vertical()
            .id_salt((
                "mods",
                &self.mods.search,
                self.mods.category.map(Category::label),
                self.mods.filter.label(),
                self.mods.grouped,
            ))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if matches!(self.mods.filter, Filter::All | Filter::Problems) && self.mods.category.is_none() {
                    for (folder, reason) in &library.broken {
                        if folder.to_lowercase().contains(&self.mods.search.trim().to_lowercase()) {
                            widgets::marked(ui, Mark::Bad, &format!("{folder} could not load. {reason}"));
                        }
                    }
                }
                let mut last = None;
                for &(index, item) in shown {
                    let cat = item.row.category();
                    if self.mods.grouped && last != Some(cat) {
                        widgets::section(ui, cat.label());
                        last = Some(cat);
                    }
                    let done = ui.push_id(&item.row.id, |ui| self.row(ui, index, item)).inner;
                    act = act.take().or(done);
                }
                if shown.is_empty() {
                    widgets::quiet(ui, "No matching mods.");
                }
            });
        act
    }

    fn row(&self, ui: &mut Ui, index: usize, item: &Item) -> Option<Act> {
        let chosen = self.mods.chosen.as_deref() == Some(item.row.id.as_str());
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, ROW), Sense::click_and_drag());
        row_background(ui, &response, chosen);
        let painter = ui.painter();
        if !self.mods.grouped {
            response.dnd_set_drag_payload(Dragged(index));
        }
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
        let (line, wrong) = standing(item, self.mods.grouped);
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
        if !wrong && !self.mods.grouped {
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
fn standing(item: &Item, grouped: bool) -> (String, bool) {
    let row = &item.row;
    if row.enabled && !row.loaded {
        return (row.reason.clone().unwrap_or_else(|| "it cannot load".to_owned()), true);
    }
    let mut parts = vec![format!("v{}", row.version)];
    if !row.details.authors.is_empty() {
        parts.push(row.details.authors.clone());
    }
    if !grouped {
        parts.push(row.category().label().to_owned());
    }
    if !item.settings.is_empty() {
        parts.push("Settings".into());
    }
    (parts.join("   /   "), false)
}

impl App {
    fn toolbar(&mut self, ui: &mut Ui, library: &Library) {
        let categories = Category::choices(library.items.iter().map(|item| &item.row));
        let current = categories.iter().find(|(cat, _)| *cat == self.mods.category).unwrap_or(&categories[0]);
        self.mods.category = current.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6., 4.);
            let width = (ui.available_width() - 664.).clamp(110., 260.);
            let add = widgets::button_sized(ui, Tone::Main, "Add  +", 15.5);
            popup(&add, |ui| {
                for (text, kind) in [("Add a zip", Pick::ModArchive), ("Add a folder", Pick::ModFolder)] {
                    if widgets::button_sized(ui, Tone::Plain, text, 16.).clicked() {
                        self.pick(ui.ctx(), kind);
                        ui.close();
                    }
                }
            });
            ui.add_sized(
                vec2(width, 30.),
                TextEdit::singleline(&mut self.mods.search)
                    .hint_text(egui::RichText::new("Search mods").color(QUIET))
                    .font(theme::body(16.))
                    .vertical_align(egui::Align::Center),
            );
            let (rect, button) = ui.allocate_exact_size(vec2(185., 30.), Sense::click());
            widgets::bar(ui.painter(), rect, theme::raised());
            let edge = match button.hovered() || button.has_focus() {
                true => SIGNAL,
                false => theme::rule(),
            };
            widgets::bar_outline(ui.painter(), rect, Stroke::new(1.2, edge));
            widgets::line(ui, rect.left_center() + vec2(15., 0.), 144., &current.1, theme::strong(15.5), TEXT);
            let center = rect.right_center() - vec2(18., 0.);
            ui.painter().add(egui::Shape::convex_polygon(
                vec![center + vec2(-5., -3.), center + vec2(5., -3.), center + vec2(0., 3.)],
                SIGNAL,
                Stroke::NONE,
            ));
            popup(&button, |ui| {
                ui.set_width(191.);
                ui.spacing_mut().item_spacing.y = 1.;
                for (cat, text) in &categories {
                    let selected = *cat == self.mods.category;
                    let response = ui.add_sized(
                        vec2(190., 26.),
                        egui::Button::selectable(selected, egui::RichText::new(text).font(theme::strong(15.5))),
                    );
                    if response.clicked() {
                        self.mods.category = *cat;
                        ui.close();
                    }
                }
            });
            for filter in Filter::ALL {
                let selected = filter == self.mods.filter;
                let ink = match selected {
                    true => theme::INK,
                    false => TEXT,
                };
                let label = ui.painter().layout_no_wrap(filter.label().into(), theme::strong(15.5), ink);
                let (rect, response) = ui.allocate_exact_size(vec2(label.size().x + 27., 30.), Sense::click());
                match selected {
                    true => widgets::bar_blend(ui.painter(), rect, SIGNAL, theme::EMBER),
                    false => widgets::bar(ui.painter(), rect, theme::raised()),
                }
                if response.hovered() || response.has_focus() {
                    widgets::bar_outline(ui.painter(), rect, Stroke::new(1., TEXT));
                }
                ui.painter().galley(rect.center() - label.size() / 2., label, ink);
                if response.clicked() {
                    self.mods.filter = filter;
                }
            }
        });
    }
}

fn popup(button: &egui::Response, inside: impl FnOnce(&mut Ui)) {
    let frame = egui::Frame::new().fill(theme::INK).inner_margin(7).stroke(Stroke::new(1., theme::rule()));
    egui::Popup::menu(button).frame(frame).show(inside);
}

/// Installed mods and source entries share the same selection and focus treatment.
pub(super) fn row_background(ui: &Ui, response: &egui::Response, chosen: bool) {
    let rect = response.rect;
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
}
