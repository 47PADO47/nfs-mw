//! The list of mods: the one that wins over the others at the top.

use crate::i18n::t;
use crate::i18n::tables;
use std::rc::Rc;

use eframe::egui::{
    self, Align2, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, pos2, vec2,
};

use super::theme::{self, QUIET, SIGNAL, TEXT};
use super::widgets::{self, Mark, Tone};
use crate::app::{App, Pick};
use crate::library::{Item, Library};
use crate::sources::selection::game_name;
use nfsmw_config::modding::catalog::{Category, Filter};
use nfsmw_config::modding::other_games::Place;
use nfsmw_config::settings::mods::ModsMode;

const ROW: f32 = 46.0;

/// A mod that is dragged to another place.
struct Dragged(usize);

/// What was done in the list.
enum Act {
    Choose(String),
    Toggle(String),
    Category(Category),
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
        ui.horizontal_wrapped(|ui| {
            widgets::title(ui, t!("mods"));
            ui.horizontal_wrapped(|ui| {
                if widgets::button_sized(ui, Tone::Plain, t!("profiles"), 16.).clicked() {
                    self.mods.profiles = !self.mods.profiles;
                    self.mods.sets = crate::config::read(&self.paths.config.with_file_name("mod-profiles.toml")).ok();
                }
                if widgets::button_sized(ui, Tone::Plain, t!("sources"), 16.).clicked() {
                    self.open_sources(&ctx);
                }
                if widgets::button_sized(ui, Tone::Main, t!("preset"), 16.).clicked() {
                    self.load_preset(&ctx);
                }
                let label = match self.mods.grouped {
                    true => t!("mods-order"),
                    false => t!("mods-group"),
                };
                if widgets::button_sized(ui, Tone::Plain, label, 16.).clicked() {
                    self.mods.grouped = !self.mods.grouped;
                }
                if !self.mods.grouped
                    && library.is_ordered()
                    && widgets::button_sized(ui, Tone::Plain, t!("mods-forget-order"), 15.).clicked()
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
                ModsMode::Off => t!("mods-off-config"),
                _ => t!("mods-enabled-only"),
            };
            widgets::marked(ui, Mark::Caution, line);
        }
        if self.mods.profiles {
            self.profile_controls(ui, &library);
        }
        if library.items.is_empty() && library.broken.is_empty() {
            let line = if self.reading.is_some() { t!("reading-mods") } else { t!("mods-drop") };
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
        let split = room.left() + room.width() * 0.47;
        let left = Rect::from_min_max(room.min, pos2(split - 12.0, room.bottom()));
        let right = Rect::from_min_max(pos2(split + 12.0, room.top()), room.max);
        let act = ui.scope_builder(UiBuilder::new().max_rect(left), |ui| self.list(ui, &library, &shown)).inner;
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| self.show_mod(ui, &library));
        match act {
            None => {}
            Some(Act::Choose(id)) => self.mods.chosen = Some(id),
            Some(Act::Toggle(id)) => self.toggle_mod(&ctx, &id),
            Some(Act::Category(cat)) => self.toggle_category(&ctx, cat),
            Some(Act::Move(from, to)) => self.move_mod(&ctx, from, to),
        }
    }

    fn list(&self, ui: &mut Ui, library: &Library, shown: &[(usize, &Item)]) -> Option<Act> {
        let on = library.items.iter().filter(|item| item.row.enabled).count();
        let note = match self.mods.grouped {
            true => t!("mods-grouped"),
            false => t!("mods-higher-wins"),
        };
        widgets::quiet(ui, t!("mods-list-count", count = shown.len(), on = on, note = note));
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
                            widgets::marked(
                                ui,
                                Mark::Bad,
                                t!(
                                    "mod-broken-folder",
                                    folder = folder,
                                    reason = crate::i18n::mod_reason::show(reason, &reason.to_string())
                                ),
                            );
                        }
                    }
                }
                let mut last = None;
                for &(index, item) in shown {
                    let cat = item.row.category();
                    if self.mods.grouped && last != Some(cat) {
                        if category_row(ui, library, cat) {
                            act = Some(Act::Category(cat));
                        }
                        last = Some(cat);
                    }
                    let done = ui.push_id(&item.row.id, |ui| self.row(ui, library, index, item)).inner;
                    act = act.take().or(done);
                }
                if shown.is_empty() {
                    widgets::quiet(ui, t!("mods-no-match"));
                }
            });
        act
    }

    fn row(&self, ui: &mut Ui, library: &Library, index: usize, item: &Item) -> Option<Act> {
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
        let (line, wrong) = standing(library, item, self.mods.grouped);
        let taken = game_tag(ui, rect.right_center() - vec2(36.0, 0.0), item.games.iter(), &self.places);
        let width = rect.width() - 106.0 - taken;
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

/// The name of a category, with one switch for all its mods. Gives whether that was pressed.
fn category_row(ui: &mut Ui, library: &Library, category: Category) -> bool {
    let mods = || library.items.iter().filter(|item| item.row.category() == category);
    let (all, on) = (mods().count(), mods().filter(|item| item.row.enabled).count());
    let name = tables::category(category);
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 28.0), Sense::hover());
    let place = Rect::from_center_size(rect.left_center() + vec2(33.0, 0.0), vec2(46.0, 22.0));
    let pressed = ui
        .push_id(("category", category.label()), |ui| {
            ui.scope_builder(UiBuilder::new().max_rect(place), |ui| widgets::switch(ui, &name, on > 0)).inner
        })
        .inner;
    let galley = widgets::slanted(ui, &name, theme::display(20.0), SIGNAL);
    let at = rect.left_center() + vec2(66.0, -galley.size().y / 2.0);
    let after = at.x + galley.size().x + 12.0;
    ui.painter().galley(at, galley, SIGNAL);
    let count = t!("mods-category-count", on = on, all = all);
    let count = ui.painter().text(pos2(after, rect.center().y), Align2::LEFT_CENTER, count, theme::body(13.0), QUIET);
    if count.right() + 12.0 < rect.right() {
        let line = count.right() + 12.0..=rect.right();
        ui.painter().hline(line, rect.center().y, Stroke::new(1.0, theme::rule()));
    }
    pressed
}

/// Which other game a mod needs, at the right end of its row: loud while its folder is not known. Gives the room it took.
pub(super) fn game_tag<'a>(ui: &Ui, right: Pos2, games: impl Iterator<Item = &'a String>, places: &[Place]) -> f32 {
    let found = |id: &str| places.iter().any(|place| place.game.id == id && place.found().is_some());
    // The one that is missing says more than one that is there.
    let Some(id) = games.min_by_key(|id| found(id)) else { return 0.0 };
    let (text, ink) = match found(id) {
        true => (game_name(id).to_owned(), theme::GOOD),
        false => (t!("mod-needs", name = game_name(id)), theme::CAUTION),
    };
    let galley = ui.painter().layout_no_wrap(text, theme::strong(12.5), ink);
    let size = galley.size() + vec2(22.0, 5.0);
    let rect = Rect::from_min_size(right - vec2(size.x, size.y / 2.0), size);
    widgets::bar(ui.painter(), rect, ink.gamma_multiply(0.14));
    widgets::bar_outline(ui.painter(), rect, Stroke::new(1.0, ink.gamma_multiply(0.7)));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, ink);
    size.x + 8.0
}

/// The small line under a mod's name, and whether something is wrong.
fn standing(library: &Library, item: &Item, grouped: bool) -> (String, bool) {
    let row = &item.row;
    if row.enabled && !row.loaded {
        return (super::requirements::problem(library, item), true);
    }
    let mut parts = vec![format!("v{}", row.version)];
    if !row.details.authors.is_empty() {
        parts.push(row.details.authors.clone());
    }
    if !grouped {
        parts.push(tables::category(row.category()));
    }
    if !item.settings.is_empty() {
        parts.push(t!("settings"));
    }
    (parts.join("   /   "), false)
}

impl App {
    fn toolbar(&mut self, ui: &mut Ui, library: &Library) {
        let categories = tables::categories(library.items.iter().map(|item| item.row.category()));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6., 4.);
            let width = (ui.available_width() - 692.).clamp(110., 260.);
            let add = widgets::button_sized(ui, Tone::Main, t!("mods-add"), 15.5);
            popup(&add, |ui| {
                for (text, kind) in [(t!("mods-add-zip"), Pick::ModArchive), (t!("mods-add-folder"), Pick::ModFolder)] {
                    if widgets::button_sized(ui, Tone::Plain, text, 16.).clicked() {
                        self.pick(ui.ctx(), kind);
                        ui.close();
                    }
                }
            });
            ui.add_sized(
                vec2(width, 30.),
                TextEdit::singleline(&mut self.mods.search)
                    .hint_text(egui::RichText::new(t!("mods-search")).color(QUIET))
                    .font(theme::body(16.))
                    .vertical_align(egui::Align::Center),
            );
            category(ui, &categories, &mut self.mods.category);
            for filter in Filter::ALL {
                if filter_button(ui, &tables::filter(filter), filter == self.mods.filter) {
                    self.mods.filter = filter;
                }
            }
        });
    }
}

pub(super) fn popup(button: &egui::Response, inside: impl FnOnce(&mut Ui)) {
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

pub(super) fn category(ui: &mut Ui, categories: &[(Option<Category>, String)], chosen: &mut Option<Category>) {
    let current = categories.iter().find(|(cat, _)| *cat == *chosen).unwrap_or(&categories[0]);
    *chosen = current.0;
    let label_width = categories
        .iter()
        .map(|(_, label)| ui.painter().layout_no_wrap(label.clone(), theme::strong(15.5), TEXT).size().x)
        .fold(144.0_f32, f32::max);
    let width = (label_width + 41.0).min(ui.max_rect().width());
    let (rect, button) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    widgets::bar(ui.painter(), rect, theme::raised());
    let edge = match button.hovered() || button.has_focus() {
        true => SIGNAL,
        false => theme::rule(),
    };
    widgets::bar_outline(ui.painter(), rect, Stroke::new(1.2, edge));
    widgets::line(
        ui,
        rect.left_center() + vec2(15., 0.),
        (width - 41.0).max(0.0),
        &current.1,
        theme::strong(15.5),
        TEXT,
    );
    let center = rect.right_center() - vec2(18., 0.);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![center + vec2(-5., -3.), center + vec2(5., -3.), center + vec2(0., 3.)],
        SIGNAL,
        Stroke::NONE,
    ));
    popup(&button, |ui| {
        ui.set_width(width + 6.0);
        ui.spacing_mut().item_spacing.y = 1.;
        for (cat, text) in categories {
            let selected = *cat == *chosen;
            let response = ui.add_sized(
                vec2(width + 5.0, 26.0),
                egui::Button::selectable(selected, egui::RichText::new(text).font(theme::strong(15.5))),
            );
            if response.clicked() {
                *chosen = *cat;
                ui.close();
            }
        }
    });
}

pub(super) fn filter_button(ui: &mut Ui, text: &str, selected: bool) -> bool {
    let ink = match selected {
        true => theme::INK,
        false => TEXT,
    };
    let label = ui.painter().layout_no_wrap(text.into(), theme::strong(15.5), ink);
    let (rect, response) = ui.allocate_exact_size(vec2(label.size().x + 27., 30.), Sense::click());
    match selected {
        true => widgets::bar_blend(ui.painter(), rect, SIGNAL, theme::EMBER),
        false => widgets::bar(ui.painter(), rect, theme::raised()),
    }
    if response.hovered() || response.has_focus() {
        widgets::bar_outline(ui.painter(), rect, Stroke::new(1., TEXT));
    }
    ui.painter().galley(rect.center() - label.size() / 2., label, ink);

    response.clicked()
}
