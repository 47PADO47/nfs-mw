//! Backfire appearance is independent of the continuous NOS style.
use crate::devtools::kit::{self, Fmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackfireEvent {
    Shift,
    Pop,
}

pub(super) fn show(ui: &mut egui::Ui, model: &mut super::Model, settings: &mut crate::settings::Settings) {
    kit::heading(ui, "Backfire");
    let ready = settings.enhanced_exhaust && settings.exhaust_flames;
    kit::needs(ui, ready, "Turn on Enhanced exhaust and exhaust flames in Graphics, Effects.", |ui| {
        let help = "One flash: the engine and the nitrous stay as they are.";
        if let Some(at) = kit::buttons(ui, "Preview", &["Shift", "Pop"], help) {
            model.exhaust_preview = false;
            model.backfire_preview = Some([BackfireEvent::Shift, BackfireEvent::Pop][at]);
        }
    });
    let before = settings.backfire_style;
    let d = crate::settings::BackfireStyle::default();
    let style = &mut settings.backfire_style;
    kit::colour(ui, "Colour at the pipe", &mut style.root, d.root, "");
    kit::colour(ui, "Colour at the tip", &mut style.tail, d.tail, "");
    for (label, field, default) in [
        ("Size", &mut style.size, d.size),
        ("Brightness", &mut style.brightness, d.brightness),
        ("Duration", &mut style.duration, d.duration),
        ("Variation", &mut style.variation, d.variation),
    ] {
        kit::slider(ui, label, field, 0..=200, default, Fmt::PERCENT, "The same for every car.");
    }
    model.exhaust_style_dirty |= before != settings.backfire_style;
}
