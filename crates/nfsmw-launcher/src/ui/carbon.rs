//! The card of Need for Speed: Carbon, on the page with the start button: its city on the map.

use eframe::egui::Ui;

use super::widgets::{self, Mark, Tone};
use crate::app::{App, Pick};
use crate::choices;
use crate::i18n::t;

impl App {
    /// Shown without Carbon too: the player sees what its folder would add.
    pub fn show_carbon(&mut self, ui: &mut Ui) {
        let Some(at) = self.places.iter().position(|place| place.game.id == "nfsc") else { return };
        let found = self.places[at].found().is_some();
        let ctx = ui.ctx().clone();
        ui.add_space(8.0);
        widgets::card(ui, |ui| {
            if !found {
                widgets::strong(ui, t!("carbon-mode"));
                widgets::quiet(ui, t!("carbon-help"));
                widgets::marked(ui, Mark::Off, t!("carbon-no-folder"));
                if widgets::button_sized(ui, Tone::Plain, t!("pick-folder"), 15.0).clicked() {
                    self.pick(&ctx, Pick::Other(at));
                }
                return;
            }
            if self.running.is_some() {
                ui.disable();
            }
            let on = choices::carbon_on(&self.config);
            if widgets::switch_row(ui, t!("carbon-mode"), t!("carbon-help"), on) {
                self.join_carbon(!on);
                self.reload(&ctx);
            }
        });
    }
}
