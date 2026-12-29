//! The first start: the game files, a few settings, and off.

use crate::i18n::t;
use eframe::egui::{Rect, ScrollArea, Sense, Ui, UiBuilder, vec2};

use super::theme::{self, INK, QUIET, SIGNAL, TEXT};
use super::widgets::{self, Tone};
use crate::app::App;

const STEPS: [(&str, &str); 4] = [
    ("setup-game", "setup-game-help"),
    ("setup-screen", "setup-screen-help"),
    ("setup-other", "setup-other-help"),
    ("setup-mods", "setup-mods-help"),
];

fn step_text(id: &str) -> String {
    crate::i18n::text(id, &crate::i18n::Args::new())
}

impl App {
    pub fn show_setup(&mut self, ui: &mut Ui, menu: Rect, page: Rect, step: usize) {
        ui.scope_builder(UiBuilder::new().max_rect(menu), |ui| {
            super::frame::name(ui);
            ui.add_space(24.0);
            for (index, (name, about)) in STEPS.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(270.0, 60.0), Sense::hover());
                let now = index == step;
                let badge = Rect::from_min_size(rect.min, vec2(40.0, 32.0));
                widgets::bar(ui.painter(), badge, if index <= step { SIGNAL } else { theme::raised() });
                let number = widgets::slanted(ui, &(index + 1).to_string(), theme::display(22.0), INK);
                let ink = if index <= step { INK } else { QUIET };
                ui.painter().galley_with_override_text_color(badge.center() - number.size() / 2.0, number, ink);
                let colour = if now { TEXT } else { QUIET };
                let title = widgets::slanted(ui, &step_text(name), theme::display(24.0), colour);
                ui.painter().galley(rect.min + vec2(52.0, 0.0), title, colour);
                let about = ui.painter().layout(step_text(about), theme::body(13.5), QUIET, 232.0);
                ui.painter().galley(rect.min + vec2(52.0, 31.0), about, QUIET);
            }
            ui.add_space(12.0);
            self.language_switch(ui);
        });
        let ctx = ui.ctx().clone();
        let last = step == 3;
        if last && (self.browser.reviewing() || self.browser.installing()) {
            ui.scope_builder(UiBuilder::new().max_rect(page), |ui| self.browser.review(ui));
            return;
        }
        let content = Rect::from_min_max(page.min, page.max - vec2(0.0, 100.));
        ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
            widgets::title(ui, step_text(STEPS[step.min(3)].0));
            if last {
                self.show_message(ui);
                self.source_list(ui);
                return;
            }
            ScrollArea::vertical().id_salt(step).auto_shrink([false, false]).show(ui, |ui| {
                self.show_message(ui);
                if step != 1 {
                    ui.set_max_width(760.0);
                }
                match step {
                    0 => self.game_choice(ui),
                    1 => self.settings_rows(ui, false),
                    _ => self.other_games(ui),
                }
            });
        });
        let buttons = Rect::from_min_max(content.left_bottom() + vec2(0., 14.), page.max);
        ui.scope_builder(UiBuilder::new().max_rect(buttons), |ui| {
            ui.horizontal_wrapped(|ui| {
                let ready = self.is_ready() && self.importing.is_none() && self.picking.is_none();
                let install = self.install_play_label().filter(|_| last);
                let label = match last {
                    true => install.clone().unwrap_or_else(|| t!("play")),
                    false => t!("setup-next"),
                };
                let size = match install {
                    Some(_) => 18.,
                    None => 22.,
                };
                ui.add_enabled_ui(ready && (install.is_none() || self.reading.is_none()), |ui| {
                    if widgets::button_sized(ui, Tone::Main, label, size).clicked() {
                        self.message = None;
                        match step {
                            0 | 1 => self.setup = Some(step + 1),
                            2 => {
                                self.join_carbon(self.setup_games.selected("nfsc"));
                                self.reload(&ctx);
                                self.revisit_marks();
                                self.setup = Some(3);
                            }
                            _ if install.is_some() => self.review_marked(),
                            _ => self.play(&ctx),
                        }
                    }
                });
                if step > 0 && widgets::button_sized(ui, Tone::Plain, t!("back"), size).clicked() {
                    self.message = None;
                    self.setup = Some(step - 1);
                }
                if install.is_some() {
                    ui.add_enabled_ui(ready, |ui| {
                        if widgets::button_sized(ui, Tone::Plain, t!("setup-play-without"), size).clicked() {
                            self.play(&ctx);
                        }
                    });
                }
                let leave = match last {
                    true => t!("setup-leave"),
                    false => t!("setup-skip"),
                };
                if widgets::button_sized(ui, Tone::Plain, leave, size).clicked() {
                    self.setup = None;
                    self.message = None;
                }
            });
        });
    }
}
