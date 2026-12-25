//! The first start: the game files, a few settings, and off.

use eframe::egui::{Rect, ScrollArea, Sense, Ui, UiBuilder, vec2};

use super::theme::{self, INK, QUIET, SIGNAL, TEXT};
use super::widgets::{self, Tone};
use crate::app::App;

const STEPS: [(&str, &str); 3] = [
    ("Your game", "Where your own copy of Most Wanted is"),
    ("Your screen", "The settings that matter now"),
    ("Your extras", "Other games and mods, if you like"),
];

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
                let title = widgets::slanted(ui, name, theme::display(24.0), colour);
                ui.painter().galley(rect.min + vec2(52.0, 0.0), title, colour);
                widgets::line(ui, rect.min + vec2(52.0, 41.0), 220.0, about, theme::body(13.5), QUIET);
            }
        });
        let ctx = ui.ctx().clone();
        let foot = 64.0;
        let content = Rect::from_min_max(page.min, page.max - vec2(0.0, foot));
        ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
            widgets::title(ui, STEPS[step.min(2)].0);
            ScrollArea::vertical().id_salt(step).auto_shrink([false, false]).show(ui, |ui| {
                self.show_message(ui);
                if step != 1 {
                    ui.set_max_width(760.0);
                }
                match step {
                    0 => self.game_choice(ui),
                    1 => self.settings_rows(ui, false),
                    _ => self.extras(ui),
                }
            });
        });
        let buttons = Rect::from_min_max(content.left_bottom() + vec2(0.0, 14.0), page.max);
        ui.scope_builder(UiBuilder::new().max_rect(buttons), |ui| {
            ui.horizontal(|ui| {
                let ready = self.is_ready() && self.importing.is_none();
                ui.add_enabled_ui(ready, |ui| {
                    let label = if step < 2 { "Next" } else { "Play" };
                    if widgets::button_sized(ui, Tone::Main, label, 24.0).clicked() {
                        match step {
                            0 | 1 => self.setup = Some(step + 1),
                            _ => self.play(&ctx),
                        }
                        self.message = None;
                    }
                });
                if step > 0 && widgets::button_sized(ui, Tone::Plain, "Back", 24.0).clicked() {
                    self.setup = Some(step - 1);
                }
                let leave = if step == 2 { "To the launcher" } else { "Skip" };
                if widgets::button_sized(ui, Tone::Plain, leave, 24.0).clicked() {
                    self.setup = None;
                }
            });
        });
    }

    fn extras(&mut self, ui: &mut Ui) {
        self.other_games(ui);
        ui.add_space(8.0);
        widgets::section(ui, "Mods");
        let count = self.library.items.len();
        let have = if count == 0 { "You have none yet.".to_owned() } else { format!("You have {count}.") };
        widgets::text(ui, format!("{have} Add and arrange them later under Mods."));
    }
}
