//! The second page of settings: advanced graphics. What is on it comes from `nfsmw_config::settings::advanced` and `quality`.

use eframe::egui::{Align, Layout, ScrollArea, Ui};
use nfsmw_config::settings::advanced::{self, GROUPS};
use nfsmw_config::settings::card;
use nfsmw_config::settings::setting::Setting;

use super::settings::columns;
use super::widgets::{self, Tone};
use crate::app::App;

impl App {
    pub fn show_advanced(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            widgets::title(ui, "Advanced graphics");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::button_sized(ui, Tone::Plain, "Back", 16.0).clicked() {
                    self.advanced = false;
                }
            });
        });
        ScrollArea::vertical().id_salt("advanced").auto_shrink([false, false]).show(ui, |ui| {
            self.show_message(ui);
            columns(ui, |ui, column| self.advanced_column(ui, column));
            widgets::quiet(ui, "A change counts from the next start of the game. There is more in the game, under F8.");
        });
    }

    fn advanced_column(&mut self, ui: &mut Ui, column: usize) {
        if column == 1 {
            self.quality_rows(ui);
        }
        for group in GROUPS.iter().filter(|group| group.column == column) {
            widgets::section(ui, group.name);
            let hidden = |setting: &&Setting| setting.missing(&self.config).is_some_and(|needs| needs.told.is_empty());
            let card = self.graphics_files.card();
            let shown: Vec<&'static Setting> =
                group.settings.iter().filter(|setting| card.has_setting(setting.key) && !hidden(setting)).collect();
            for setting in shown {
                ui.push_id(setting.key, |ui| self.advanced_row(ui, setting));
            }
        }
    }

    fn advanced_row(&mut self, ui: &mut Ui, setting: &'static Setting) {
        if let Some(needs) = setting.missing(&self.config) {
            widgets::strong(ui, setting.label);
            widgets::quiet(ui, needs.told);
            ui.add_space(8.0);
            return;
        }
        let card = self.graphics_files.card();
        let (label, help) = card.words(setting);
        let chosen = match card::in_effect(&self.config, setting.key, card) {
            Some(value) => setting.choices.iter().position(|choice| choice.value == value),
            None => setting.chosen(&self.config),
        };
        if setting.switch {
            let on = chosen == Some(1);
            if widgets::switch_row(ui, label, help, on) {
                self.set(&ui.ctx().clone(), setting, &setting.choices[usize::from(!on)]);
            }
            ui.add_space(8.0);
            return;
        }
        widgets::strong(ui, label);
        let offered: Vec<usize> = setting
            .choices
            .iter()
            .enumerate()
            .filter(|(_, choice)| card.has_choice(setting.key, choice.value))
            .map(|(at, _)| at)
            .collect();
        let labels: Vec<_> =
            offered.iter().map(|&at| advanced::label(setting, &setting.choices[at], &self.took)).collect();
        let chosen = offered.iter().position(|&at| Some(at) == chosen);
        if let Some(at) = widgets::choices(ui, labels.iter().map(String::as_str), chosen) {
            self.set(&ui.ctx().clone(), setting, &setting.choices[offered[at]]);
        }
        self.set_elsewhere(ui, setting, chosen);
        if !help.is_empty() {
            widgets::quiet(ui, help);
        }
        if setting.key == "backend" {
            self.vendor_row(ui, crate::vendor::Kit::DirectX);
        }
        if setting.key == "upscaler"
            && card == card::Card::Radeon
            && !["amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll"]
                .iter()
                .all(|name| self.paths.build.join(name).is_file())
        {
            widgets::quiet(
                ui,
                "FSR 4 needs the AMD FSR SDK runtime files beside the game. Until then, it falls back to FSR 3.",
            );
        }
        ui.add_space(8.0);
    }
}
