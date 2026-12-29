//! The card of the Most Wanted 2012 mode, on the page with the start button.

use eframe::egui::Ui;
use nfsmw_config::modding::other_games::KNOWN;
use nfsmw_config::settings::mods::ModsMode;

use super::widgets::{self, Mark, Tone};
use crate::actions::operation_error;
use crate::app::{App, Pick};
use crate::i18n::t;
use crate::mw2012::{self, CITY, CONTENT, GAME};

impl App {
    fn has_mod(&self, id: &str) -> bool {
        self.library.items.iter().any(|item| item.row.id == id)
    }

    /// Shown to a player who has something of the 2012 game.
    pub fn show_mw2012(&mut self, ui: &mut Ui) {
        let found = self.places.iter().any(|place| place.game.id == GAME && place.found().is_some());
        let (content, city) = (self.has_mod(CONTENT), self.has_mod(CITY));
        if !(found || content || city || self.mw2012) {
            return;
        }
        let ctx = ui.ctx().clone();
        let ready = found && content && self.library.mode != ModsMode::Off;
        ui.add_space(8.0);
        widgets::card(ui, |ui| {
            if !ready && !self.mw2012 {
                widgets::strong(ui, t!("mw2012-mode"));
                widgets::quiet(ui, t!("mw2012-help"));
            }
            if !found {
                widgets::marked(ui, Mark::Caution, t!("mw2012-no-folder"));
                if widgets::button_sized(ui, Tone::Plain, t!("pick-folder"), 15.0).clicked()
                    && let Some(at) = KNOWN.iter().position(|game| game.id == GAME)
                {
                    self.pick(&ctx, Pick::Other(at));
                }
            } else if self.library.mode == ModsMode::Off {
                widgets::marked(ui, Mark::Caution, t!("mods-off-config"));
            } else if !content && self.reading.is_none() {
                widgets::marked(ui, Mark::Caution, t!("mw2012-no-mod", name = CONTENT));
            }
            if !ready && !self.mw2012 {
                return;
            }
            if self.running.is_some() {
                ui.disable();
            }
            let on = self.mw2012;
            let others = self.library.items.iter().filter(|item| item.row.id != CONTENT);
            let highest = others.map(|item| item.row.priority).max().unwrap_or(0);
            if widgets::switch_row(ui, t!("mw2012-mode"), t!("mw2012-help"), on) {
                let (done, line) = match on {
                    true => (mw2012::turn_off(&self.paths), t!("mw2012-is-off")),
                    false => (mw2012::turn_on(&self.paths, city, highest), t!("mw2012-is-on")),
                };
                self.say(done.map_err(operation_error), line);
                self.reload(&ctx);
            }
            if !(on && city) {
                return;
            }
            ui.add_space(4.0);
            let inside = mw2012::in_city(&self.config);
            if widgets::switch_row(ui, t!("mw2012-city"), t!("mw2012-city-help"), inside) {
                let done = mw2012::set_city(&self.paths, !inside);
                self.say(done.map_err(operation_error), "");
                self.reload(&ctx);
            }
        });
    }
}
