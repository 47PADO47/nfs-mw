//! The F6 panel: the cars to drive, one press each, and the exhaust flames every car shares.

use super::{Category, Model, Selection};
use crate::devtools::kit::{self, Asked, Dock, Entry, Shell};
use crate::devtools::panels::{Panel, Request};
use crate::settings::Settings;

const PAGES: [&str; 4] = ["Racing", "Police", "Exhaust", "Backfire"];
const CARS: [Category; 2] = [Category::Racing, Category::Police];

pub fn show(ctx: &egui::Context, model: &mut Model, settings: &mut Settings) -> Option<Selection> {
    model.draft.exhaust.set_style(settings.exhaust_style);
    let before = model.draft.clone();
    let mut page = match model.page {
        0 | 1 => CARS.iter().position(|category| *category == model.category).unwrap_or(0),
        page => page,
    };
    let car = model.selected().map_or_else(|| model.draft.car.clone(), |car| car.name.clone());
    let error = match &model.message {
        Some(Err(error)) => Some(error.clone()),
        _ => None,
    };
    let shell =
        Shell { panel: Panel::Garage, sections: &PAGES, status: car, message: error.as_deref(), dock: Dock::Left };
    shell.show(
        ctx,
        &mut page,
        |_| {},
        |ui, at| {
            let search = kit::searching(ui.ctx());
            for page in (0..PAGES.len()).filter(|page| search || *page == at) {
                match page {
                    0 | 1 => cars(ui, model, CARS[page]),
                    2 => super::controls::exhaust(ui, model, settings),
                    _ => super::backfire::show(ui, model, settings),
                }
            }
        },
    );
    model.page = page;
    if let Some(category) = CARS.get(page) {
        model.category = *category;
    }
    save_flames(ctx, model, settings);
    if before == model.draft || model.selected().is_none_or(|car| car.unavailable.is_some()) {
        return None;
    }
    Some(model.draft.clone())
}

/// Show the page called `name`; `None` when there is none.
pub(crate) fn go_to(model: &mut Model, name: &str) -> Option<()> {
    let page = PAGES.iter().position(|page| page.eq_ignore_ascii_case(name))?;
    model.page = page;
    if let Some(category) = CARS.get(page) {
        model.category = *category;
    }
    Some(())
}

/// Keep the flames every car shares, once a slider is let go.
fn save_flames(ctx: &egui::Context, model: &mut Model, settings: &Settings) {
    if !model.exhaust_style_dirty || ctx.input(|i| i.pointer.any_down()) {
        return;
    }
    model.exhaust_style_dirty = false;
    let Some(path) = model.exhaust_style_path.as_ref() else { return };
    let changes = crate::settings::Partial {
        exhaust_style: Some(settings.exhaust_style),
        backfire_style: Some(settings.backfire_style),
        ..Default::default()
    };
    if let Err(error) = crate::settings::write_file(path, &changes) {
        log::warn!("saving shared exhaust style: {error}");
        model.message = Some(Err(format!("The exhaust style was not saved: {error}")));
    }
}

fn cars(ui: &mut egui::Ui, model: &mut Model, category: Category) {
    let cars = || model.cars.iter().filter(|car| car.category == category && car.unavailable.is_none());
    if !kit::searching(ui.ctx()) && kit::link(ui, "Change this car", "parts, paint, tuning", "The Vehicle panel, F11.")
    {
        kit::request(ui.ctx(), Request::Open { panel: Panel::Vehicle, from_menu: false });
    }
    let entries: Vec<Entry> = cars()
        .map(|car| Entry {
            name: car.name.clone(),
            detail: match car.manufacturer.is_empty() {
                true => car.folder.clone(),
                false => car.manufacturer.clone(),
            },
            chosen: car.folder == model.draft.car,
            ..Default::default()
        })
        .collect();
    let asked = kit::list(ui, category.label(), &entries, "Drives it at once, where you are.");
    let Some(Asked::Take(at)) = asked else { return };
    let Some(folder) = cars().nth(at).map(|car| car.folder.clone()) else { return };
    if folder != model.draft.car {
        model.select(folder);
    }
}
