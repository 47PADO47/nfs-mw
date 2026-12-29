//! The graphics preset, the quality choices it is made of, and ray tracing, as in the game's own menu.

use eframe::egui::Ui;
use nfsmw_config::settings::card;
use nfsmw_config::settings::quality::{self, Level, PRESETS, QUALITIES, Quality, RAYS, STEPS};

use super::widgets::{self, Mark};
use crate::app::App;

impl App {
    pub fn preset_row(&mut self, ui: &mut Ui) {
        widgets::strong(ui, "Preset");
        if !quality::is_used(&self.config) {
            widgets::quiet(ui, "You play with the look of the original game. Change that in the game: Options, Video.");
            ui.add_space(8.0);
            return;
        }
        let chosen = quality::preset(&self.config);
        let labels = PRESETS.iter().map(|preset| preset.1);
        if let Some(at) = ui.push_id("preset", |ui| widgets::choices(ui, labels, chosen)).inner {
            self.change(&ui.ctx().clone(), |table| quality::put_preset(table, at));
        }
        widgets::quiet(ui, "Ultra is how the game is meant to look. Performance is for laptops and older cards.");
        if chosen.is_none() {
            let line = "You have set some of this yourself. A preset here takes its place.";
            widgets::marked(ui, Mark::Caution, line);
        }
        ui.add_space(8.0);
    }

    pub fn rays_row(&mut self, ui: &mut Ui) {
        widgets::strong(ui, "Ray tracing");
        let chosen = quality::rays(&self.config, self.own.asks_for_rays(&self.config));
        if let Some(at) = ui.push_id("rays", |ui| widgets::choices(ui, RAYS.into_iter(), chosen)).inner {
            let ctx = ui.ctx().clone();
            self.change(&ctx, |table| {
                quality::put_rays(table, at);
                card::settle_rays(table, at != 0);
            });
            // From here on the settings file says it.
            if self.own.ray_tracing && self.message.is_none() {
                self.own.ray_tracing = false;
                self.save_own(&ctx);
            }
        }
        if chosen.is_none() {
            widgets::quiet(ui, "Now a mix of your own, set in the game.");
        }
        widgets::quiet(
            ui,
            "Needs a card with hardware ray tracing, such as an RTX or a recent Radeon. It costs speed.",
        );
        ui.add_space(8.0);
    }

    pub fn quality_rows(&mut self, ui: &mut Ui) {
        if !quality::is_used(&self.config) {
            return;
        }
        widgets::section(ui, "Quality");
        for quality in &QUALITIES {
            ui.push_id(quality.name, |ui| self.quality_row(ui, quality));
        }
    }

    fn quality_row(&mut self, ui: &mut Ui, quality: &Quality) {
        widgets::strong(ui, quality.label);
        let off = quality.off.map(|_| "Off");
        let first = usize::from(off.is_some());
        let level = quality.level(&self.config);
        let chosen = match level {
            Level::Off => Some(0),
            Level::At(step) => Some(step + first),
            Level::Changed => None,
        };
        if let Some(at) = widgets::choices(ui, off.into_iter().chain(STEPS), chosen) {
            self.change(&ui.ctx().clone(), |table| quality.put(table, at.checked_sub(first)));
        }
        if level == Level::Changed {
            widgets::quiet(ui, "Now a mix of your own, set in the game.");
        }
        widgets::quiet(ui, quality.help);
        ui.add_space(8.0);
    }

    /// The graphics in a few words, for the first page.
    pub fn graphics_told(&self) -> String {
        if !quality::is_used(&self.config) {
            return "graphics: original".to_owned();
        }
        let preset = quality::preset(&self.config).map_or("your own mix".to_owned(), |at| PRESETS[at].1.to_lowercase());
        format!("graphics: {preset}")
    }
}
