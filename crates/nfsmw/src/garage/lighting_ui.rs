//! The headlamps of the car, kept for each car in `vehicle-lighting.toml`.
use super::{
    Model,
    vehicle_lighting::{Daytime, Optics},
};
use crate::devtools::kit::{self, Fmt};

pub(super) fn show(ui: &mut egui::Ui, model: &mut Model) {
    let car = model.applied.car.clone();
    if car.is_empty() {
        kit::note(ui, "Start driving to set the lamps of the car.");
        return;
    }
    let key = egui::Id::new(("headlamp draft", &car));
    let saved = model.lighting.resolve(&car);
    let own = Optics::factory(&car);
    let mut draft = ui.data(|data| data.get_temp::<Optics>(key)).unwrap_or(saved);
    rows(ui, &mut draft, own);
    // A slider being dragged is saved once, when it is let go.
    if draft != saved && !ui.input(|i| i.pointer.any_down()) {
        if let Err(error) = model.lighting.save(&car, Some(draft).filter(|draft| *draft != own)) {
            model.message = Some(Err(error.to_string()));
        }
        ui.data_mut(|data| data.remove::<Optics>(key));
        return;
    }
    ui.data_mut(|data| data.insert_temp(key, draft));
}

fn rows(ui: &mut egui::Ui, draft: &mut Optics, own: Optics) {
    let kinds = [own, Optics::HALOGEN, Optics::PROJECTOR, Optics::CLASSIC];
    let name = |kind: &Optics| match *kind {
        kind if kind == own => "This car's own",
        Optics::HALOGEN => "Halogen",
        Optics::PROJECTOR => "Projector",
        Optics::CLASSIC => "Classic",
        _ => "Custom",
    };
    kit::heading(ui, "Headlamps");
    kit::pick_named(ui, "Lamp type", draft, &kinds, own, |kind| name(kind).to_owned(), "Sets the rows below.");
    let modes = [Daytime::Separate, Daytime::Dimmed, Daytime::Off];
    let mode = |mode: &Daytime| match mode {
        Daytime::Separate => "Separate".to_owned(),
        Daytime::Dimmed => "Dimmed".to_owned(),
        Daytime::Off => "Off".to_owned(),
    };
    let help = "Separate uses the car's own daytime lamps where it has them, else the main ones.";
    kit::pick_named(ui, "By day", &mut draft.daytime, &modes, own.daytime, mode, help);
    kit::slider(ui, "White tone", &mut draft.white, 0.0..=1.0, own.white, Fmt::NUMBER, "Warm to cool.");
    kit::slider(ui, "Low beam brightness", &mut draft.brightness, 0.5..=1.5, own.brightness, Fmt::TIMES, "");
    kit::slider(ui, "Beam spread", &mut draft.spread, 32.0..=62.0, own.spread, Fmt::unit("°"), "");
    kit::slider(ui, "Beam reach", &mut draft.reach, 28.0..=75.0, own.reach, Fmt::METRES, "");
}
