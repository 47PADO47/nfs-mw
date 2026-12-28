//! What stands over the game, where, and how large.
use super::kit::{self, Fmt};
use super::{Ask, View};
use crate::devtools::menu::{SHOT_HELP, metrics_row};
use crate::devtools::prefs::{Corner, Prefs, SCALES, ShotFields};
use crate::devtools::readout::ShowReadout;
use crate::settings::{Partial, Settings};

pub(super) fn show(ui: &mut egui::Ui, view: &mut View, asks: &mut Vec<Ask>) {
    let d = Prefs::default();
    let settings = &mut *view.settings;
    let before = (settings.show_metrics, settings.show_readout);
    kit::heading(ui, "Performance");
    metrics_row(ui, &mut settings.show_metrics);
    corner(ui, "Performance corner", &mut view.prefs.metrics_corner, d.metrics_corner);
    kit::heading(ui, "Shot info");
    kit::toggle(ui, "Shot info", &mut view.prefs.shot, d.shot, SHOT_HELP);
    let prefs = &mut *view.prefs;
    let help = "Pictures without the interface still carry the line.";
    kit::toggle(ui, "Stays when hidden", &mut prefs.shot_when_hidden, d.shot_when_hidden, help);
    corner(ui, "Shot info corner", &mut prefs.shot_corner, d.shot_corner);
    fields(ui, &mut prefs.shot_fields, &d.shot_fields);
    kit::note(ui, &view.shot.clone().only(prefs.shot_fields).line());
    let help = "Paste it in the console to come back to this picture: same camera, car, place and weather.";
    if kit::action(ui, "This line", "Copy", help) {
        asks.push(Ask::CopyShot);
    }
    kit::heading(ui, "Car");
    let usual = crate::settings::look::standard().show_readout;
    let all = [ShowReadout::Off, ShowReadout::Minimal, ShowReadout::Full];
    let name = |level: &ShowReadout| match level {
        ShowReadout::Off => "Off".to_owned(),
        ShowReadout::Minimal => "Place".to_owned(),
        ShowReadout::Full => "All".to_owned(),
    };
    let help =
        "Text at the top left: the car and where it is, or also its speed, revs and gear. Shot info replaces Place.";
    kit::pick_named(ui, "Car readout", &mut settings.show_readout, &all, usual, name, help);
    kit::heading(ui, "Size");
    let help = "Of the panels and overlays. They already grow with the resolution.";
    kit::slider(ui, "Panel size", &mut prefs.scale, SCALES, d.scale, Fmt::TIMES, help);
    if before != (settings.show_metrics, settings.show_readout) {
        save(settings);
    }
}

/// Keep the levels of the overlays for the next start.
pub(in crate::devtools) fn save(settings: &Settings) {
    let changes = Partial {
        show_metrics: Some(settings.show_metrics),
        show_readout: Some(settings.show_readout),
        ..Default::default()
    };
    if let Err(error) = Settings::save(&changes) {
        log::warn!("the overlay settings were not saved: {error:#}");
    }
}

fn corner(ui: &mut egui::Ui, label: &str, value: &mut Corner, default: Corner) {
    kit::pick_named(ui, label, value, &Corner::ALL, default, |corner| corner.name().to_owned(), "");
}

fn fields(ui: &mut egui::Ui, fields: &mut ShotFields, d: &ShotFields) {
    kit::group(ui, "What the line says", |ui| {
        for (label, value, default, help) in [
            ("Camera", &mut fields.camera, d.camera, "Position, heading, pitch and field of view."),
            ("The car", &mut fields.car, d.car, ""),
            ("Where the car stands", &mut fields.place, d.place, "Map position and heading."),
            ("Time and weather", &mut fields.weather, d.weather, ""),
            ("District and speed", &mut fields.extras, d.extras, "Only to read: a shot does not set them."),
        ] {
            kit::toggle(ui, label, value, default, help);
        }
    });
}
