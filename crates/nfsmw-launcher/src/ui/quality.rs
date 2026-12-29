//! The graphics preset, the quality choices it is made of, and ray tracing, as in the game's own menu.

use crate::i18n::t;
use crate::i18n::tables;
use eframe::egui::Ui;
use nfsmw_config::settings::card;
use nfsmw_config::settings::quality::{self, Level, PRESETS, QUALITIES, Quality, RAYS, STEPS};

use super::widgets::{self, Mark};
use crate::app::App;

impl App {
    pub fn preset_row(&mut self, ui: &mut Ui) {
        widgets::strong(ui, t!("settings-preset"));
        if !quality::is_used(&self.config) {
            widgets::quiet(ui, t!("settings-original-look"));
            ui.add_space(8.0);
            return;
        }
        let chosen = quality::preset(&self.config);
        let labels: Vec<_> = PRESETS.iter().map(|&(key, label)| tables::preset(key, label)).collect();
        if let Some(at) =
            ui.push_id("preset", |ui| widgets::choices(ui, labels.iter().map(String::as_str), chosen)).inner
        {
            self.change(&ui.ctx().clone(), |table| quality::put_preset(table, at));
        }
        widgets::quiet(ui, t!("settings-preset-help"));
        if chosen.is_none() {
            let line = t!("settings-preset-overwrite");
            widgets::marked(ui, Mark::Caution, line);
        }
        ui.add_space(8.0);
    }

    pub fn rays_row(&mut self, ui: &mut Ui) {
        widgets::strong(ui, t!("settings-rays"));
        let chosen = quality::rays(&self.config, self.own.asks_for_rays(&self.config));
        let labels = RAYS.map(tables::rays);
        if let Some(at) = ui.push_id("rays", |ui| widgets::choices(ui, labels.iter().map(String::as_str), chosen)).inner
        {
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
            widgets::quiet(ui, t!("settings-custom-in-game"));
        }
        widgets::quiet(ui, t!("settings-rays-help"));
        ui.add_space(8.0);
    }

    pub fn quality_rows(&mut self, ui: &mut Ui) {
        if !quality::is_used(&self.config) {
            return;
        }
        widgets::section(ui, t!("settings-quality"));
        for quality in &QUALITIES {
            ui.push_id(quality.name, |ui| self.quality_row(ui, quality));
        }
    }

    fn quality_row(&mut self, ui: &mut Ui, quality: &Quality) {
        let (label, help) = tables::quality_words(quality);
        widgets::strong(ui, label);
        let off = quality.off.map(|_| t!("settings-quality-off"));
        let first = usize::from(off.is_some());
        let level = quality.level(&self.config);
        let chosen = match level {
            Level::Off => Some(0),
            Level::At(step) => Some(step + first),
            Level::Changed => None,
        };
        let steps = STEPS.map(tables::step);
        if let Some(at) = widgets::choices(ui, off.iter().chain(&steps).map(String::as_str), chosen) {
            self.change(&ui.ctx().clone(), |table| quality.put(table, at.checked_sub(first)));
        }
        if level == Level::Changed {
            widgets::quiet(ui, t!("settings-custom-in-game"));
        }
        widgets::quiet(ui, help);
        ui.add_space(8.0);
    }

    /// The graphics in a few words, for the first page.
    pub fn graphics_told(&self) -> String {
        if !quality::is_used(&self.config) {
            return t!("graphics-original");
        }
        let preset = quality::preset(&self.config).map_or_else(
            || t!("graphics-custom"),
            |at| {
                let (key, label) = PRESETS[at];
                tables::preset(key, label).to_lowercase()
            },
        );
        t!("graphics-summary", preset = preset)
    }
}
