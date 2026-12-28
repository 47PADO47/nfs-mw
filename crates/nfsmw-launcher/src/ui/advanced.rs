//! The second page of settings: advanced graphics. What is on it comes from `nfsmw_config::settings::advanced` and `quality`.

use eframe::egui::{Align, Layout, ScrollArea, Ui};
use nfsmw_config::settings::advanced::{self, GROUPS};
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
            let shown: Vec<&'static Setting> = group.settings.iter().filter(|setting| !hidden(setting)).collect();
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
        let chosen = setting.chosen(&self.config);
        if setting.switch {
            let on = chosen == Some(1);
            if widgets::switch_row(ui, setting.label, setting.help, on) {
                self.set(&ui.ctx().clone(), setting, &setting.choices[usize::from(!on)]);
            }
            ui.add_space(8.0);
            return;
        }
        widgets::strong(ui, setting.label);
        let labels: Vec<_> =
            setting.choices.iter().map(|choice| advanced::label(setting, choice, &self.took)).collect();
        if let Some(at) = widgets::choices(ui, labels.iter().map(String::as_str), chosen) {
            self.set(&ui.ctx().clone(), setting, &setting.choices[at]);
        }
        self.set_elsewhere(ui, setting);
        if !setting.help.is_empty() {
            widgets::quiet(ui, setting.help);
        }
        if setting.key == "backend" {
            self.vendor_row(ui, crate::vendor::Kit::DirectX);
        }
        ui.add_space(8.0);
    }
}
