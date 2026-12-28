//! Original tuning steps and equipment gates, applied on selection.

use nfsmw_data::car::physics::tuning::TuningCategory;

use super::Model;
use crate::devtools::kit::{self, Fmt};

pub(super) fn show(ui: &mut egui::Ui, model: &mut Model) {
    let Some(car) = model.selected() else {
        kit::note(ui, "Start driving to tune the car.");
        return;
    };
    let aero = car.parts.as_ref().is_some_and(|parts| parts.aero_changed(&model.draft.parts));
    let tuning = &mut model.draft.tuning;
    let name = |profile: &u8| format!("{}", profile + 1);
    kit::pick_named(ui, "Profile", &mut tuning.active, &[0, 1, 2], None, name, "Three setups of the sliders below.");
    let Some(profile) = tuning.profiles.get_mut(tuning.active as usize) else { return };
    for category in TuningCategory::ALL {
        let (left, right) = category.directions();
        let help = format!("{left} to {right}.");
        let locked = format!("Locked: {}. A set value still counts.", category.requirement());
        kit::needs(ui, category.available(model.draft.performance, aero), &locked, |ui| {
            let value = &mut profile[category as usize];
            kit::slider(ui, category.label(), value, -5..=5, 0, Fmt::shown(|value| format!("{value:+.0}")), &help);
        });
    }
    if kit::action(ui, "This profile", "All to zero", "") {
        *profile = [0; 7];
    }
}
