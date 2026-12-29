//! The panel's side of the rules for when an option can be changed. They are those of the game's menu.
use super::{GraphicsLab, kit};
use crate::frontend::graphics_page::PageSetting;
use crate::frontend::graphics_switches::Switch;
use crate::frontend::needs::{Need, Running};
use crate::frontend::options::Setting;
use crate::settings::Settings;
use blackbox_gfx::{Capabilities, GraphicsApi};

impl GraphicsLab {
    /// What the option of the menu's `row` still needs; `None` when it can be changed.
    pub(super) fn missing(&self, settings: &Settings, row: Setting) -> Option<Need> {
        let mut settings = *settings;
        settings.appearance.lighting = self.options;
        let caps = self.caps.unwrap_or_else(|| Capabilities::baseline("blackbox", GraphicsApi::Auto));
        row.missing(
            &settings,
            &Running { caps, rays: self.rays, hdr: self.display.supported, hdr_output: self.display.active },
        )
    }

    pub(super) fn missing_page(&self, settings: &Settings, row: PageSetting) -> Option<Need> {
        self.missing(settings, Setting::Page(row))
    }

    pub(super) fn missing_switch(&self, settings: &Settings, row: Switch) -> Option<Need> {
        self.missing_page(settings, PageSetting::Switch(row))
    }
}

/// The rows of `add` can be used only when nothing is `missing`; else the footer says what.
pub(super) fn rule<R>(ui: &mut egui::Ui, missing: Option<Need>, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    kit::needs(ui, missing.is_none(), &missing.map(Need::text).unwrap_or_default(), add)
}
