//! The settings that matter before the first start.

use crate::i18n::t;
use crate::i18n::tables;
use eframe::egui::{Align, Layout, Rect, ScrollArea, Stroke, Ui, UiBuilder, pos2};
use nfsmw_config::settings::basics::SETTINGS;
use nfsmw_config::settings::setting::Setting;

use super::theme;
use super::widgets::{self, Tone};
use crate::actions::open;
use crate::app::{App, Pick, SettingsTab};
use crate::paths::shown;

const STYLES: [(&str, &str); 2] = [("original", "Original"), ("custom", "Custom")];

fn interface(table: &toml::Table) -> Option<usize> {
    let legacy = match crate::config::text(table, "radio_hud") {
        Some("custom") => "custom",
        _ => "original",
    };
    let value = crate::config::text(table, "ui_style").unwrap_or(legacy);
    STYLES.iter().position(|style| style.0 == value)
}

pub fn interface_name(table: &toml::Table) -> &'static str {
    match interface(table) {
        Some(at) => STYLES[at].1,
        None if crate::config::text(table, "ui_style") == Some("remastered") => "Remastered",
        None => "Unknown",
    }
}

fn interface_help(table: &toml::Table) -> String {
    match interface(table) {
        Some(0) => t!("interface-original-help"),
        Some(_) => t!("interface-custom-help"),
        None if crate::config::text(table, "ui_style") == Some("remastered") => t!("interface-remastered-help"),
        None => t!("interface-in-game"),
    }
}

fn set_interface(table: &mut toml::Table, index: usize) {
    nfsmw_config::settings::look::mark(table);
    table.insert("ui_style".into(), toml::Value::String(STYLES[index].0.into()));
}

/// Which settings stand together, and in which of the two columns.
const GROUPS: [(&str, usize, &[&str]); 3] = [
    ("settings-screen", 0, &["window_mode", "resolution", "max_fps", "vsync"]),
    (GRAPHICS, 1, &[]),
    ("settings-start", 1, &["boot_to_menu"]),
];
const GRAPHICS: &str = "settings-graphics";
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
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            widgets::title(ui, t!("settings"));
            let tabs: Vec<_> = SettingsTab::ALL.iter().map(|tab| tab.title()).collect();
            let chosen = SettingsTab::ALL.iter().position(|tab| *tab == self.settings_tab).unwrap_or(0);
            if let Some(at) =
                ui.push_id("settings_tab", |ui| widgets::tabs(ui, tabs.iter().map(String::as_str), chosen)).inner
            {
                self.settings_tab = SettingsTab::ALL[at];
                self.message = None;
            }
        });
        let note = match self.settings_tab {
            SettingsTab::General => Some(t!("settings-in-game")),
            SettingsTab::Advanced => Some(t!("settings-advanced-help")),
            SettingsTab::Files => None,
        };
        let whole = ui.available_rect_before_wrap();
        let foot_h = note.as_deref().map_or(0.0, |text| {
            let galley = ui.painter().layout(text.to_owned(), theme::body(14.5), theme::QUIET, whole.width());
            galley.size().y + 14.0
        });
        let body = Rect::from_min_max(whole.min, pos2(whole.right(), (whole.bottom() - foot_h).max(whole.top())));
        let id = match self.settings_tab {
            SettingsTab::General => "settings_general",
            SettingsTab::Advanced => "settings_advanced",
            SettingsTab::Files => "settings_files",
        };
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
                self.show_message(ui);
                match self.settings_tab {
                    SettingsTab::General => self.settings_rows(ui),
                    SettingsTab::Advanced => self.show_advanced_body(ui),
                    SettingsTab::Files => columns(ui, |ui, column| match column {
                        0 => self.exchange_rows(ui),
                        _ => self.mods_folder_rows(ui),
                    }),
                }
            });
        });
        if let Some(note) = note {
            let rule_right = whole.left() + (whole.width().min(1120.0) - 14.0).max(0.0);
            ui.painter().hline(whole.left()..=rule_right, body.bottom() + 4.0, Stroke::new(1.0, theme::rule()));
            let foot = Rect::from_min_max(pos2(whole.left(), body.bottom() + 8.0), whole.max);
            ui.scope_builder(UiBuilder::new().max_rect(foot), |ui| {
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    widgets::quiet(ui, note);
                });
            });
        }
    }

    /// The game's own settings, saved in its config file.
    pub fn settings_rows(&mut self, ui: &mut Ui) {
        columns(ui, |ui, column| self.settings_column(ui, column));
    }

    fn settings_column(&mut self, ui: &mut Ui, column: usize) {
        if column == 1 {
            self.interface_row(ui);
        }
        for (group, _, keys) in GROUPS.iter().filter(|group| group.1 == column) {
            widgets::section(ui, crate::i18n::text(group, &crate::i18n::Args::new()));
            for setting in SETTINGS.iter().filter(|setting| keys.contains(&setting.key)) {
                self.setting_row(ui, setting);
            }
            if *group == GRAPHICS {
                self.preset_row(ui);
                self.rays_row(ui);
            }
        }
        if column == 0 {
            self.vendor_row(ui, crate::vendor::Kit::Nvidia);
            self.vendor_row(ui, crate::vendor::Kit::Amd);
        }
    }

    fn interface_row(&mut self, ui: &mut Ui) {
        widgets::section(ui, t!("settings-interface"));
        let labels = [t!("interface-original"), t!("interface-custom")];
        let chosen = interface(&self.config);
        if let Some(at) =
            ui.push_id("ui_style", |ui| widgets::choices(ui, labels.iter().map(String::as_str), chosen)).inner
        {
            self.change(ui.ctx(), |table| set_interface(table, at));
        }
        widgets::quiet(ui, interface_help(&self.config));
        if self
            .config
            .get("mod_values")
            .and_then(|v| v.get("nfsmw"))
            .and_then(|v| v.get("ui_style_mod"))
            .and_then(toml::Value::as_str)
            .is_some_and(|s| !s.is_empty())
        {
            widgets::quiet(ui, t!("settings-mod-theme"));
        }
        ui.add_space(8.);
    }

    fn setting_row(&mut self, ui: &mut Ui, setting: &'static Setting) {
        let (label, help) = tables::words(nfsmw_config::settings::card::Card::Unsure, setting);
        widgets::strong(ui, label);
        let chosen = setting.chosen(&self.config);
        let labels: Vec<_> = setting.choices.iter().map(|choice| tables::choice(setting, choice)).collect();
        let pressed =
            ui.push_id(setting.key, |ui| widgets::choices(ui, labels.iter().map(String::as_str), chosen)).inner;
        if let Some(at) = pressed {
            self.set(&ui.ctx().clone(), setting, &setting.choices[at]);
        }
        self.set_elsewhere(ui, setting, chosen);
        widgets::quiet(ui, help);
        ui.add_space(6.0);
    }

    /// What the setting is when none of the choices that are shown is on.
    pub fn set_elsewhere(&self, ui: &mut Ui, setting: &Setting, chosen: Option<usize>) {
        if chosen.is_none() {
            let now = setting.read(&self.config).unwrap_or_default();
            widgets::quiet(ui, t!("settings-current-value", value = now));
        }
    }

    fn exchange_rows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        widgets::section(ui, t!("settings-share"));
        ui.horizontal_wrapped(|ui| {
            if widgets::button_sized(ui, Tone::Plain, t!("export"), 15.0).clicked() {
                self.pick(&ctx, Pick::Export);
            }
            if widgets::button_sized(ui, Tone::Plain, t!("import"), 15.0).clicked() {
                self.pick(&ctx, Pick::Import);
            }
            if self.undo.is_some() && widgets::button_sized(ui, Tone::Plain, t!("settings-undo"), 15.0).clicked() {
                self.undo_import(&ctx);
            }
        });
        widgets::quiet(ui, t!("settings-share-help"));
        ui.add_space(8.0);
    }

    fn mods_folder_rows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        widgets::section(ui, t!("settings-mods-folder"));
        let folder = self.paths.mods(self.own.mods_dir.as_deref());
        widgets::text(ui, shown(&folder));
        ui.horizontal_wrapped(|ui| {
            if widgets::button_sized(ui, Tone::Plain, t!("pick-folder"), 15.0).clicked() {
                self.pick(&ctx, Pick::ModsFolder);
            }
            if folder.is_dir() && widgets::button_sized(ui, Tone::Plain, t!("settings-open-folder"), 15.0).clicked() {
                open(&folder.display().to_string());
            }
            if self.own.mods_dir != self.build.mods_dir
                && widgets::button_sized(ui, Tone::Plain, t!("settings-default-folder"), 15.0).clicked()
            {
                self.own.mods_dir = self.build.mods_dir.clone();
                self.save_own(&ctx);
            }
        });
        ui.add_space(8.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_the_interface_first_keeps_the_standard_graphics_settings() {
        let mut table = toml::Table::new();
        set_interface(&mut table, 1);
        assert!(nfsmw_config::settings::look::has_look(&table));
        assert_eq!(
            nfsmw_config::settings::look::of(&table),
            Some(nfsmw_config::settings::look::table()),
            "a new profile has today's look"
        );
        assert_eq!(interface(&table), Some(1));
    }

    #[test]
    fn remastered_is_shown_until_the_player_chooses_a_launcher_style() {
        let mut table: toml::Table = "ui_style='remastered'".parse().unwrap();
        assert_eq!(STYLES.map(|s| s.1), ["Original", "Custom"]);
        assert_eq!(interface(&table), None);
        assert!(interface_help(&table).contains("Remastered"));
        assert_eq!(table["ui_style"].as_str(), Some("remastered"));
        set_interface(&mut table, 0);
        assert_eq!(interface(&table), Some(0));
    }

    #[test]
    fn interface_defaults_to_original_and_preserves_a_mod_theme_and_legacy_settings() {
        assert_eq!(interface(&toml::Table::new()), Some(0));
        let mut table: toml::Table =
            "radio_hud='custom'\nui_theme='bevy'\n[mod_values.nfsmw]\nui_style_mod='example.a/night'".parse().unwrap();
        assert_eq!(interface(&table), Some(1));
        let before = table.clone();
        for (index, value) in ["original", "custom"].into_iter().enumerate() {
            set_interface(&mut table, index);
            assert_eq!(table["ui_style"].as_str(), Some(value));
            assert_eq!(interface(&table), Some(index));
        }
        table.remove("ui_style");
        assert_eq!(table, before);
    }
}
