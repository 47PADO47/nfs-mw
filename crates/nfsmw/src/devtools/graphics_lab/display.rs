//! Output state and calibration are separate from artistic colour treatment.
use super::kit::{self, Fmt};
use super::{GraphicsLab, PageSetting, rule};
use crate::settings::{Settings, appearance::display::DisplayMode};

pub(super) fn show(ui: &mut egui::Ui, lab: &GraphicsLab, settings: &mut Settings) {
    let status = lab.display;
    let missing = lab.missing_page(settings, PageSetting::HdrBrightness);
    kit::heading(ui, "HDR");
    let d = crate::settings::Appearance::default().display;
    let tuning = &mut settings.appearance.display;
    kit::pick(ui, "HDR", &mut tuning.mode, &DisplayMode::ALL, d.mode, status.note);
    kit::stat(
        ui,
        "Running",
        match status.active {
            true => "HDR",
            false => "SDR",
        },
    );
    rule(ui, missing, |ui| {
        let mut automatic = tuning.peak_nits == 0.0;
        if kit::toggle(
            ui,
            "Auto peak brightness",
            &mut automatic,
            true,
            "Uses the peak brightness the display reports.",
        ) {
            tuning.peak_nits = match automatic {
                true => 0.0,
                false => status.peak_nits,
            };
        }
        // Zero stands for automatic: the slider must not see it, or it would clamp it to its own least value.
        let mut peak = match automatic {
            true => status.peak_nits,
            false => tuning.peak_nits,
        };
        kit::needs(ui, !automatic, "Turn off Auto peak brightness.", |ui| {
            let fmt = Fmt::unit(" nits").log();
            if kit::slider(
                ui,
                "Peak brightness",
                &mut peak,
                80.0..=10000.0,
                None,
                fmt,
                "The brightest the display goes.",
            ) {
                tuning.peak_nits = peak;
            }
        });
        let nits = Fmt::unit(" nits");
        kit::slider(ui, "HDR paper white", &mut tuning.scene_white_nits, 16.0..=500.0, d.scene_white_nits, nits, "");
        kit::slider(ui, "UI brightness", &mut tuning.ui_white_nits, 16.0..=500.0, d.ui_white_nits, nits, "");
    });
    if kit::action(
        ui,
        "HDR defaults",
        "Reset",
        "Automatic HDR and the default brightness. Reset page leaves these alone.",
    ) {
        settings.appearance.display = d;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_hdr_controls_does_not_replace_automatic_peak_with_the_slider_minimum() {
        for supported in [true, false] {
            let ctx = egui::Context::default();
            let mut settings = Settings::from(crate::settings::Partial::default());
            let before = settings.appearance.display;
            let status =
                blackbox_gfx::DisplayStatus { supported, active: supported, peak_nits: 1350.0, ..Default::default() };
            let lab = GraphicsLab { display: status, ..Default::default() };
            for _ in 0..3 {
                let mut output = ctx.run_ui(Default::default(), |ui| show(ui, &lab, &mut settings));
                output.textures_delta.clear();
                assert_eq!(
                    settings.appearance.display, before,
                    "Opening controls must preserve Auto and stored calibration"
                );
            }
        }
    }
}
