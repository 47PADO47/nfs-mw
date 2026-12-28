//! The menu, and the page with the start button.

use eframe::egui::{Align2, Rect, ScrollArea, Ui, UiBuilder, pos2, vec2};
use nfsmw_config::settings::basics::SETTINGS;

use super::theme::{self, QUIET};
use super::widgets::{self, Mark, Tone};
use crate::actions::open;
use crate::app::{App, Page};
use crate::paths::shown;
use crate::updates::Answer;

impl App {
    pub fn show_menu(&mut self, ui: &mut Ui) {
        super::frame::name(ui);
        ui.add_space(14.0);
        ui.spacing_mut().item_spacing.y = 5.0;
        let trouble = self.library.items.iter().any(|item| item.row.enabled && !item.row.loaded);
        for page in Page::ALL {
            let mark = match page {
                Page::Files if !self.is_ready() => Some(Mark::Bad),
                Page::Mods if trouble => Some(Mark::Caution),
                Page::Updates if matches!(self.answer, Some(Ok(Answer::Newer { .. }))) => Some(Mark::Caution),
                _ => None,
            };
            if widgets::menu_item(ui, page.label(), self.page == page, mark).clicked() {
                self.page = page;
                self.message = None;
            }
        }
        ui.add_space(10.0);
        if widgets::button_sized(ui, Tone::Plain, "Report a bug", 16.).clicked() {
            self.report = Some(Default::default());
        }
        let version = self.build.label();
        let at = ui.max_rect().left_bottom();
        ui.painter().text(at, Align2::LEFT_BOTTOM, version, theme::body(13.5), QUIET);
    }

    /// The line that says how the last action went.
    pub fn show_message(&mut self, ui: &mut Ui) {
        if let Some((mark, line)) = &self.message {
            widgets::marked(ui, *mark, line);
        }
        if let Some(error) = &self.config_error {
            widgets::marked(ui, Mark::Bad, &format!("The settings cannot be read, so nothing is saved. {error}"));
        }
    }

    pub fn show_home(&mut self, ui: &mut Ui) {
        if self.failure.is_some() {
            return self.show_failure(ui);
        }
        widgets::title(ui, if self.is_ready() { "Ready to race" } else { "Almost there" });
        ui.add_space(6.0);
        ui.set_max_width(620.0);
        // The start button is the page's foot, big and always in the same place.
        let whole = ui.available_rect_before_wrap();
        let foot = Rect::from_min_max(pos2(whole.left(), whole.bottom() - 100.0), whole.max);
        let body = Rect::from_min_max(whole.min, pos2(whole.right(), foot.top() - 12.));
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ScrollArea::vertical().id_salt("news").auto_shrink([false, false]).show(ui, |ui| {
                self.show_message(ui);
                self.show_state(ui);
                self.update_card(ui, true);
            });
        });
        ui.scope_builder(UiBuilder::new().max_rect(foot), |ui| {
            if !self.upgrade.busy() {
                self.show_start(ui);
            }
        });
    }

    fn show_start(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.running.is_some() {
            widgets::strong(ui, "The game is running.");
            widgets::quiet(ui, "Change settings and mods when it is closed, or in the game itself.");
            return;
        }
        let ready = self.is_ready();
        let main = widgets::button_sized(ui, Tone::Main, if ready { "Play" } else { "Choose the game" }, 54.0);
        // The first thing the arrow keys and Enter act on.
        if ctx.memory(|memory| memory.focused().is_none()) {
            main.request_focus();
        }
        match (main.clicked(), ready) {
            (true, true) => self.play(&ctx),
            (true, false) => self.page = Page::Files,
            _ => {}
        }
    }

    /// What the game will start with, in a few lines.
    fn show_state(&mut self, ui: &mut Ui) {
        widgets::card(ui, |ui| {
            match &self.game {
                Some(game) if game.is_ready() && self.build.version.is_some() => {
                    widgets::marked(ui, Mark::Good, "Game files found")
                }
                Some(game) if game.is_ready() => widgets::marked(ui, Mark::Good, &shown(&game.dir)),
                Some(game) => widgets::marked(ui, Mark::Bad, &game.told()),
                None if self.found.is_empty() => widgets::marked(ui, Mark::Bad, "The game files are not chosen yet."),
                None => widgets::marked(ui, Mark::Bad, "The game is on this PC. Choose which copy to use."),
            }
            let on = self.library.items.iter().filter(|item| item.row.loaded).count();
            let out = self.library.items.iter().filter(|item| item.row.enabled && !item.row.loaded).count();
            let mods = match (self.library.items.len(), out) {
                (0, _) if self.reading.is_some() => "Reading the mods".to_owned(),
                (0, _) => "No mods".to_owned(),
                (all, 0) => format!("{on} of {all} mods on"),
                (all, _) => format!("{on} of {all} mods on; {out} cannot load, see Mods"),
            };
            widgets::marked(ui, if out > 0 { Mark::Caution } else { Mark::of(true) }, &mods);
            let values = SETTINGS.iter().take(2).map(|setting| match setting.chosen(&self.config) {
                Some(at) => format!("{}: {}", setting.label, setting.choices[at].label.to_lowercase()),
                None => format!("{}: {}", setting.label, setting.read(&self.config).unwrap_or_default()),
            });
            widgets::marked(ui, Mark::Good, &values.chain([self.graphics_told()]).collect::<Vec<_>>().join(", "));
        });
    }

    fn show_failure(&mut self, ui: &mut Ui) {
        let Some(failure) = self.failure.clone() else { return };
        widgets::title(ui, "That went wrong");
        ui.add_space(4.0);
        widgets::hazard(ui);
        ScrollArea::vertical().id_salt("failure").max_height(90.).show(ui, |ui| widgets::text(ui, failure.told));
        let room = ui.available_height() - 78.0;
        widgets::card(ui, |ui| {
            ScrollArea::both().max_height(room.max(120.0)).auto_shrink([false, false]).stick_to_bottom(true).show(
                ui,
                |ui| {
                    for line in &failure.lines {
                        let text = eframe::egui::RichText::new(line).monospace().size(12.5).color(QUIET);
                        ui.add(eframe::egui::Label::new(text).extend());
                    }
                    if failure.lines.is_empty() {
                        widgets::quiet(ui, "The game wrote nothing before it stopped.");
                    }
                },
            );
        });
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 6.0);
            if widgets::button(ui, Tone::Main, "Try again").clicked() {
                self.play(&ctx);
            }
            if widgets::button(ui, Tone::Plain, "Report a bug").clicked() {
                self.report = Some(Default::default());
            }
            if widgets::button(ui, Tone::Plain, "Copy raw log").clicked() {
                ctx.copy_text(failure.lines.join("\n"));
            }
            if widgets::button(ui, Tone::Plain, "Open logs").clicked() {
                open(&failure.folder.display().to_string());
            }
            if widgets::button(ui, Tone::Plain, "Back").clicked() {
                self.failure = None;
            }
        });
    }
}
