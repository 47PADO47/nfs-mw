//! The settings that matter before the first start.

use eframe::egui::{Align, Layout, ScrollArea, Ui};
use nfsmw_config::settings::PRESET_KEYS;
use nfsmw_config::settings::basics::SETTINGS;
use nfsmw_config::settings::setting::Setting;

use super::widgets::{self, Mark, Tone};
use crate::actions::open;
use crate::app::{App, Pick};
use crate::paths::shown;

/// Which settings stand together, and in which of the two columns.
const GROUPS: [(&str, usize, &[&str]); 3] = [
    ("Screen", 0, &["window_mode", "resolution", "max_fps", "vsync"]),
    (GRAPHICS, 1, &["graphics_preset"]),
    ("Start", 1, &["boot_to_menu"]),
];
const GRAPHICS: &str = "Graphics";
/// A narrower page has one column.
const TWO_COLUMNS: f32 = 660.0;

/// Fill two columns side by side, or one below the other on a narrow page.
pub fn columns(ui: &mut Ui, mut fill: impl FnMut(&mut Ui, usize)) {
    ui.set_max_width(ui.available_width().min(1120.0) - 14.0);
    if ui.available_width() < TWO_COLUMNS {
        (0..2).for_each(|column| fill(ui, column));
        return;
    }
    ui.spacing_mut().item_spacing.x = 36.0;
    ui.columns(2, |columns| {
        for (column, ui) in columns.iter_mut().enumerate() {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.with_layout(Layout::top_down(Align::Min), |ui| fill(ui, column));
        }
    });
}

impl App {
    pub fn show_settings(&mut self, ui: &mut Ui) {
        widgets::title(ui, "Settings");
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.show_message(ui);
            self.settings_rows(ui, true);
        });
    }

    /// The game's own settings, saved in its config file, and with `all` the launcher's after them.
    pub fn settings_rows(&mut self, ui: &mut Ui, all: bool) {
        columns(ui, |ui, column| self.settings_column(ui, column, all));
    }

    fn settings_column(&mut self, ui: &mut Ui, column: usize, all: bool) {
        for (group, _, keys) in GROUPS.iter().filter(|group| group.1 == column) {
            widgets::section(ui, group);
            for setting in SETTINGS.iter().filter(|setting| keys.contains(&setting.key)) {
                self.setting_row(ui, setting, group);
            }
            if *group == GRAPHICS {
                self.ray_tracing_row(ui);
            }
            if *group == GRAPHICS && all {
                if widgets::button_sized(ui, Tone::Plain, "Advanced graphics", 15.0).clicked() {
                    self.advanced = true;
                }
                ui.add_space(8.0);
            }
        }
        if all && column == 0 {
            self.exchange_rows(ui);
        }
        if all && column == 1 {
            self.mods_folder_rows(ui);
        }
    }

    fn setting_row(&mut self, ui: &mut Ui, setting: &'static Setting, group: &str) {
        if setting.label != group {
            widgets::strong(ui, setting.label);
        }
        let chosen = setting.chosen(&self.config);
        let labels = setting.choices.iter().map(|choice| choice.label);
        let pressed = ui.push_id(setting.key, |ui| widgets::choices(ui, labels, chosen)).inner;
        if let Some(at) = pressed {
            self.set(&ui.ctx().clone(), setting, &setting.choices[at]);
        }
        self.set_elsewhere(ui, setting);
        widgets::quiet(ui, setting.help);
        let fine_tuned = PRESET_KEYS.iter().any(|key| self.config.contains_key(*key));
        if setting.key == "graphics_preset" && chosen == Some(0) && fine_tuned {
            let line = "You have set some of these yourself. Another choice here takes their place.";
            widgets::marked(ui, Mark::Caution, line);
        }
        ui.add_space(8.0);
    }

    /// What the setting is when none of the choices is on.
    pub fn set_elsewhere(&self, ui: &mut Ui, setting: &Setting) {
        if setting.follows_preset(&self.config) {
            widgets::quiet(ui, "As the graphics preset has it. A choice here goes before that.");
            return;
        }
        if setting.chosen(&self.config).is_none() {
            let now = setting.read(&self.config).unwrap_or_default();
            widgets::quiet(ui, format!("Now {now}, set in the game."));
        }
    }

    fn exchange_rows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        widgets::section(ui, "Keep or share your settings");
        ui.horizontal_wrapped(|ui| {
            if widgets::button_sized(ui, Tone::Plain, "Export", 15.0).clicked() {
                self.pick(&ctx, Pick::Export);
            }
            if widgets::button_sized(ui, Tone::Plain, "Import", 15.0).clicked() {
                self.pick(&ctx, Pick::Import);
            }
            if self.undo.is_some() && widgets::button_sized(ui, Tone::Plain, "Undo the import", 15.0).clicked() {
                self.undo_import(&ctx);
            }
        });
        widgets::quiet(ui, "All settings of the game in one file. Folders, mods and your online name are not in it.");
        ui.add_space(8.0);
    }

    pub fn ray_tracing_row(&mut self, ui: &mut Ui) {
        let help = "For cards that have it, such as NVIDIA RTX. It costs speed.";
        if widgets::switch_row(ui, "Allow ray tracing", help, self.own.ray_tracing) {
            self.own.ray_tracing = !self.own.ray_tracing;
            self.save_own(&ui.ctx().clone());
        }
        ui.add_space(8.0);
    }

    fn mods_folder_rows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        widgets::section(ui, "Mods folder");
        let folder = self.paths.mods(self.own.mods_dir.as_deref());
        widgets::text(ui, shown(&folder));
        ui.horizontal_wrapped(|ui| {
            if widgets::button_sized(ui, Tone::Plain, "Pick a folder", 15.0).clicked() {
                self.pick(&ctx, Pick::ModsFolder);
            }
            if folder.is_dir() && widgets::button_sized(ui, Tone::Plain, "Open it", 15.0).clicked() {
                open(&folder.display().to_string());
            }
            if self.own.mods_dir != self.build.mods_dir
                && widgets::button_sized(ui, Tone::Plain, "Use the usual one", 15.0).clicked()
            {
                self.own.mods_dir = self.build.mods_dir.clone();
                self.save_own(&ctx);
            }
        });
        ui.add_space(10.0);
        widgets::quiet(ui, "Sound, controls, cameras and the rest are in the game: Options, and F8 for graphics.");
    }
}
