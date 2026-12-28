//! What the vehicle panel's Appearance page takes from the garage beside the options' own rows: the vinyl's colours, the rim colour,
//! the gauges and the licence plate.
use nfsmw_data::car::customization::{Catalog, Category};

use super::Model;
use crate::devtools::kit;
use crate::settings::{Settings, UiStyle};

const WHITE: [u8; 3] = [255; 3];

pub(crate) fn extras(ui: &mut egui::Ui, model: &mut Model, settings: &mut Settings) {
    let Some(catalog) = model.selected().and_then(|car| car.parts.clone()) else { return };
    kit::heading(ui, "Colours");
    rims(ui, model, &catalog);
    vinyl(ui, model, &catalog);
    kit::heading(ui, "Gauges");
    gauges(ui, model, &catalog, settings);
    super::plate_edit::show(ui, model, &catalog);
    kit::heading(ui, "All of it");
    if kit::action(ui, "Appearance", "Back to stock", "Paint, tint, rims, vinyl and gauges. The parts stay.") {
        restore(model);
    }
}

fn restore(model: &mut Model) {
    let draft = &mut model.draft;
    for category in [Category::Paint, Category::WindowTint, Category::RimPaint, Category::Vinyl] {
        draft.parts.parts[category as usize] = None;
    }
    draft.parts.rim_color = None;
    draft.parts.vinyl_colors = [None; 3];
    draft.parts.vinyl_color_parts = [None; 3];
    draft.gauges = Default::default();
    draft.parts.finishes = Default::default();
    draft.color = None;
}

fn vinyl(ui: &mut egui::Ui, model: &mut Model, catalog: &Catalog) {
    let parts = &mut model.draft.parts;
    let channels = parts.parts[Category::Vinyl as usize].and_then(|hash| catalog.vinyl_remaps.get(&hash)).copied();
    for at in 0..channels.unwrap_or(0).min(3) {
        let label = format!("Vinyl colour {}", at + 1);
        if kit::colour_or(ui, &label, &mut parts.vinyl_colors[at], (WHITE, "as picked"), "") {
            parts.vinyl_color_parts[at] = None;
        }
    }
}

fn rims(ui: &mut egui::Ui, model: &mut Model, catalog: &Catalog) {
    let parts = &mut model.draft.parts;
    let fitted = parts.parts[Category::Wheels as usize].is_some_and(|hash| catalog.paintable_wheels.contains(&hash));
    kit::needs(ui, fitted || catalog.custom_rim_paint, "Fit other rims on the Parts page first.", |ui| {
        kit::colour_or(ui, "Rim colour", &mut parts.rim_color, (WHITE, "as picked"), "");
    });
}

fn gauges(ui: &mut egui::Ui, model: &mut Model, catalog: &Catalog, settings: &mut Settings) {
    if settings.ui_style != UiStyle::Original
        && kit::action(ui, "Original HUD", "Use it", "Only the Original HUD shows these gauges.")
    {
        settings.ui_style = UiStyle::Original;
    }
    let gauges = &mut model.draft.gauges;
    let styles: Vec<_> =
        std::iter::once(0).chain(catalog.gauge_skins.iter().copied().filter(|skin| *skin != 0)).collect();
    let stock = styles[0];
    let name = |skin: &_| match *skin == stock {
        true => "Stock".to_owned(),
        false => format!("Style {skin}"),
    };
    kit::pick_named(ui, "Gauge style", &mut gauges.skin, &styles, stock, name, "");
    let rows = [("Backing", &mut gauges.backing), ("Needle", &mut gauges.needle), ("Digits", &mut gauges.digits)];
    for (at, (label, value)) in rows.into_iter().enumerate() {
        if kit::colour_or(ui, label, value, (WHITE, "stock"), "") {
            gauges.color_parts[at] = None;
        }
    }
}
