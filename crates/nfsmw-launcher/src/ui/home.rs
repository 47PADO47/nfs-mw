//! The menu, and the page with the start button.

use crate::i18n::t;
use crate::i18n::tables;
use eframe::egui::{Align2, Rect, ScrollArea, Ui, UiBuilder, pos2, vec2};
use nfsmw_config::settings::basics::SETTINGS;

use super::theme::{self, QUIET};
use super::widgets::{self, Mark, Tone};
use crate::actions::open;
use crate::app::{App, Page};
use crate::paths::shown;
use crate::updates::Answer;

fn setting_label(setting: &nfsmw_config::settings::setting::Setting) -> String {
    tables::words(nfsmw_config::settings::card::Card::Unsure, setting).0
}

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
            if widgets::menu_item(ui, &page.title(), self.page == page, mark).clicked() {
                self.page = page;
                self.message = None;
            }
        }
        ui.add_space(10.0);
        if widgets::button_sized(ui, Tone::Plain, t!("report-bug"), 16.).clicked() {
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
            widgets::marked(ui, Mark::Bad, t!("config-read-failure", error = error));
        }
    }

    pub fn show_home(&mut self, ui: &mut Ui) {
        if self.failure.is_some() {
            return self.show_failure(ui);
        }
        widgets::title(ui, if self.is_ready() { t!("ready-to-race") } else { t!("almost-there") });
        ui.add_space(6.0);
        ui.set_max_width(620.0);
        // The start button is the page's foot, prominent and always in the same place with breathing room below.
        let whole = ui.available_rect_before_wrap();
        let bottom_pad = 16.0;
        let foot_h = 68.0;
        let foot = Rect::from_min_max(
            pos2(whole.left(), whole.bottom() - bottom_pad - foot_h),
            pos2(whole.right(), whole.bottom() - bottom_pad),
        );
        let body = Rect::from_min_max(whole.min, pos2(whole.right(), foot.top() - 16.0));
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ScrollArea::vertical().id_salt("news").auto_shrink([false, false]).show(ui, |ui| {
                self.show_message(ui);
                self.show_state(ui);
                self.show_mw2012(ui);
                self.show_carbon(ui);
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
            widgets::strong(ui, t!("game-running"));
            widgets::quiet(ui, t!("game-running-help"));
            return;
        }
        let ready = self.is_ready();
        let main = widgets::button_sized(ui, Tone::Main, if ready { t!("play") } else { t!("choose-the-game") }, 34.0);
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
                    widgets::marked(ui, Mark::Good, t!("game-found"))
                }
                Some(game) if game.is_ready() => widgets::marked(ui, Mark::Good, shown(&game.dir)),
                Some(game) => widgets::marked(ui, Mark::Bad, game.told()),
                None if self.found.is_empty() => widgets::marked(ui, Mark::Bad, t!("game-not-chosen")),
                None => widgets::marked(ui, Mark::Bad, t!("game-choose-copy")),
            }
            let on = self.library.items.iter().filter(|item| item.row.loaded).count();
            let out = self.library.items.iter().filter(|item| item.row.enabled && !item.row.loaded).count();
            let mods = match (self.library.items.len(), out) {
                (0, _) if self.reading.is_some() => t!("reading-mods"),
                (0, _) => t!("no-mods"),
                (all, 0) => t!("home-active-mods", on = on, all = all),
                (all, _) => t!("home-mod-problems", on = on, all = all, out = out),
            };
            widgets::marked(ui, if out > 0 { Mark::Caution } else { Mark::of(true) }, &mods);
            let values = SETTINGS.iter().take(2).enumerate().map(|(index, setting)| {
                // Russian keeps a capital for the first word of the line only.
                let label = match index > 0 && crate::i18n::current() == crate::i18n::Language::Ru {
                    true => setting_label(setting).to_lowercase(),
                    false => setting_label(setting).to_string(),
                };
                match setting.chosen(&self.config) {
                    Some(at) => format!("{label}: {}", tables::choice(setting, &setting.choices[at]).to_lowercase()),
                    None => format!("{label}: {}", setting.read(&self.config).unwrap_or_default()),
                }
            });
            widgets::marked(ui, Mark::Good, values.chain([self.graphics_told()]).collect::<Vec<_>>().join(", "));
        });
    }

    fn show_failure(&mut self, ui: &mut Ui) {
        let Some(failure) = self.failure.clone() else { return };
        widgets::title(ui, t!("game-failed"));
        ui.add_space(4.0);
        widgets::hazard(ui);
        ScrollArea::vertical().id_salt("failure").max_height(90.).show(ui, |ui| widgets::text(ui, failure.told()));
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
                        widgets::quiet(ui, t!("game-no-log"));
                    }
                },
            );
        });
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 6.0);
            if widgets::button(ui, Tone::Main, t!("try-again")).clicked() {
                self.play(&ctx);
            }
            if widgets::button(ui, Tone::Plain, t!("report-bug")).clicked() {
                self.report = Some(Default::default());
            }
            if widgets::button(ui, Tone::Plain, t!("copy-raw-log")).clicked() {
                ctx.copy_text(failure.lines.join("\n"));
            }
            if widgets::button(ui, Tone::Plain, t!("open-logs")).clicked() {
                open(&failure.folder.display().to_string());
            }
            if widgets::button(ui, Tone::Plain, t!("back")).clicked() {
                self.failure = None;
            }
        });
    }
}
