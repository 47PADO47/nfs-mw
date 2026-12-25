//! The F8 panel: the pages, and the strip above them that saves, reverts and compares.
use super::kit::{self, Shell};
use super::profiles::Tab;
use super::*;

pub(super) fn show(
    ctx: &egui::Context,
    lab: &mut GraphicsLab,
    settings: &mut Settings,
    metrics: &super::super::metrics::Metrics,
) {
    lab.remember_startup(settings);
    if !lab.open {
        return;
    }
    saved::initialize(lab, settings);
    // The pages follow the renderer that runs, not one that was asked for the next start.
    let requested_renderer = settings.renderer;
    settings.renderer = match blackbox(lab, settings) {
        true => crate::settings::RendererKind::Blackbox,
        false => crate::settings::RendererKind::Bevy,
    };
    let message = lab.message.clone();
    // A page that was asked for by name is listed with the others of its kind.
    lab.developer |= lab.tab.for_developers();
    let listed = match lab.developer {
        true => Tab::ALL.len(),
        false => Tab::SIMPLE,
    };
    let shell = Shell {
        panel: crate::devtools::panels::Panel::GraphicsLab,
        sections: &Tab::LABELS[..listed],
        status: metrics.short_line(),
        message: message.as_deref(),
        dock: kit::Dock::Left,
    };
    let mut at = lab.tab as usize;
    let mut asked = None;
    let stored = lab.saved.is_some();
    let resets = !matches!(lab.tab, Tab::Overview | Tab::Advanced | Tab::Diagnostics) && !kit::searching(ctx);
    let unsaved = saved::unsaved(lab, settings);
    let strip = |ui: &mut egui::Ui| asked = self::strip(ui, unsaved, stored, resets);
    let page = |ui: &mut egui::Ui, at: usize| {
        let search = kit::searching(ui.ctx());
        for tab in Tab::ALL.into_iter().filter(|tab| search || *tab as usize == at) {
            show_page(ui, tab, lab, settings);
        }
    };
    shell.show(ctx, &mut at, strip, page);
    lab.tab = Tab::ALL[at.min(Tab::ALL.len() - 1)];
    match asked {
        Some(Strip::Save) => lab.save_requested = true,
        Some(Strip::Revert) => saved::revert(lab, settings),
        Some(Strip::Reset) => {
            profiles::reset(lab, settings);
            lab.message = Some(format!("{} is back at its defaults.", lab.tab.label()));
        }
        Some(Strip::Store) => presets::store(lab, settings),
        Some(Strip::Swap) => presets::swap(lab, settings),
        None => {}
    }
    settings.renderer = requested_renderer;
}

/// What the strip above the pages can be asked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Strip {
    Save,
    Revert,
    Reset,
    Store,
    Swap,
}

/// The buttons that act on all settings, in sight on every page.
fn strip(ui: &mut egui::Ui, unsaved: bool, stored: bool, resets: bool) -> Option<Strip> {
    let mut asked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let mut button = |ui: &mut egui::Ui, on: bool, label: &str, help: &str, what: Strip| {
            let button = egui::Button::new(label).small();
            if ui.add_enabled(on, button).on_hover_text(help).on_disabled_hover_text(help).clicked() {
                asked = Some(what);
            }
        };
        // Always there: what the run was started with (a launcher's own choice) is not in the file either.
        button(ui, true, "Save", "Keep these graphics for the next start (Ctrl+S).", Strip::Save);
        button(ui, unsaved, "Revert", "Back to the saved graphics.", Strip::Revert);
        button(ui, resets, "Reset page", "This page back to the defaults of the style and quality.", Strip::Reset);
        button(ui, true, "Store A", "Remember these graphics to compare with.", Strip::Store);
        button(ui, stored, "Swap A/B", "Switch between the stored graphics and these.", Strip::Swap);
    });
    ui.add_space(4.0);
    asked
}

fn show_page(ui: &mut egui::Ui, tab: Tab, lab: &mut GraphicsLab, settings: &mut Settings) {
    let everywhere =
        matches!(tab, Tab::Overview | Tab::Advanced | Tab::Video | Tab::Sky | Tab::Diagnostics | Tab::Detail);
    if !everywhere && !blackbox(lab, settings) {
        super::bevy::show(ui, tab, lab, settings);
        return;
    }
    match tab {
        Tab::Overview => presets::show(ui, lab, settings),
        Tab::Advanced => choices::advanced(ui, lab, settings),
        Tab::Video => video::show(ui, lab, settings),
        Tab::Look => look::show(ui, settings),
        Tab::Lighting => lighting::show(ui, lab, settings),
        Tab::Shadows => lighting::shadows::show(ui, lab, settings),
        Tab::Materials => materials::show(ui, lab, settings),
        Tab::Roads => roads::show(ui, lab, settings),
        Tab::Reflections => reflections::show(ui, lab, settings),
        Tab::Detail => detail::show(ui, settings),
        Tab::Effects => effects::show(ui, settings, &mut lab.tail_preview),
        Tab::Sky => environment::sky(ui, lab, settings),
        Tab::Diagnostics => diagnostics::show(ui, lab, settings),
    }
}

pub(super) fn blackbox(lab: &GraphicsLab, settings: &Settings) -> bool {
    lab.caps
        .map(|caps| caps.renderer == "blackbox")
        .unwrap_or(settings.renderer == crate::settings::RendererKind::Blackbox)
}
