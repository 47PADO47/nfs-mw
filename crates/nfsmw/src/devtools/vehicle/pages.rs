//! The pages of the vehicle panel: what each lists comes from the vehicle's own data (`garage::options`).

use nfsmw_data::car::customization::Category;

use super::kit;
use super::{GearRow, PanelAction, PanelView};
use crate::devtools::panels::VehiclePage;
use crate::garage::options::{Change, Group, Shortcut, Slot, Store, VehicleOptions, humanize};

/// The page a slot is listed on: the performance levels on Performance, the paint, tint, rim paint and vinyl on Appearance, the
/// rest (model parts, a vehicle's own component slots) on Parts.
pub(super) fn page_of(slot: &Slot) -> VehiclePage {
    match slot.store {
        Store::Level(_) => VehiclePage::Performance,
        Store::Category(Category::Paint | Category::WindowTint | Category::RimPaint | Category::Vinyl) => {
            VehiclePage::Appearance
        }
        Store::Category(_) | Store::Session => VehiclePage::Parts,
    }
}

pub(super) fn body(
    ui: &mut egui::Ui,
    view: &PanelView<'_>,
    page: VehiclePage,
    actions: &mut Vec<PanelAction>,
    hosted: &mut dyn FnMut(&mut egui::Ui, VehiclePage),
) {
    match page {
        VehiclePage::Gear => gear(ui, view, actions),
        VehiclePage::Tuning | VehiclePage::Lights | VehiclePage::Setups => match view.hosted {
            true => hosted(ui, page),
            false => alone(ui, "Start driving to use this page."),
        },
        VehiclePage::Parts | VehiclePage::Appearance | VehiclePage::Performance => match view.options {
            Some(options) => {
                slots(ui, options, page, actions);
                if page == VehiclePage::Appearance && view.hosted {
                    hosted(ui, page);
                }
            }
            None => alone(ui, "No vehicle on show. Start driving, or open one in the car viewer."),
        },
    }
}

/// A line for an empty page. A search over every page leaves it out.
fn alone(ui: &mut egui::Ui, text: &str) {
    if !kit::searching(ui.ctx()) {
        kit::note(ui, text);
    }
}

fn slots(ui: &mut egui::Ui, options: &VehicleOptions, page: VehiclePage, actions: &mut Vec<PanelAction>) {
    match page {
        VehiclePage::Appearance => body_colour(ui, options, actions),
        VehiclePage::Performance => shortcuts(ui, options, actions),
        _ => {}
    }
    let mut listed = false;
    for group in options.groups() {
        listed |= group_section(ui, options, &group, page, actions);
    }
    if page != VehiclePage::Parts {
        return;
    }
    if !listed {
        alone(ui, "This vehicle has no parts to change.");
        return;
    }
    kit::heading(ui, "All of it");
    if kit::action(ui, "This vehicle", "Back to stock", "Parts, paint and performance.") {
        actions.push(PanelAction::Vehicle(Change::Reset));
    }
    for line in &options.missing {
        kit::note(ui, &format!("Not in this vehicle's data: {line}"));
    }
}

/// A group's slots on `page`, under its name and its switch. Whether the group has a slot on the page.
fn group_section(
    ui: &mut egui::Ui,
    options: &VehicleOptions,
    group: &Group,
    page: VehiclePage,
    actions: &mut Vec<PanelAction>,
) -> bool {
    let slots: Vec<&Slot> = options.in_group(&group.name).filter(|slot| page_of(slot) == page).collect();
    if slots.is_empty() {
        return false;
    }
    let title = humanize(&group.name);
    kit::heading(ui, &title);
    if group.switchable {
        let mut on = group.on;
        if kit::toggle(ui, &format!("{title} fitted"), &mut on, None, "Takes all of these off, or puts them back.") {
            actions.push(PanelAction::Vehicle(Change::Group { name: group.name.clone(), on }));
        }
    }
    for slot in slots {
        slot_row(ui, slot, actions);
    }
    true
}

fn slot_row(ui: &mut egui::Ui, slot: &Slot, actions: &mut Vec<PanelAction>) {
    let installed = slot.installed();
    let price = installed.price.map(|price| format!("${price}")).unwrap_or_default();
    let help = installed.blocked.clone().unwrap_or(price);
    let name = |at: &usize| {
        let choice = &slot.choices[*at];
        match &choice.blocked {
            Some(reason) => format!("{} ({reason})", choice.label),
            None => choice.label.clone(),
        }
    };
    let mut index = slot.current.min(slot.choices.len() - 1);
    let all: Vec<usize> = (0..slot.choices.len()).collect();
    if kit::pick_named(ui, &slot.label, &mut index, &all, 0, name, &help) {
        actions.push(PanelAction::Vehicle(Change::Pick { slot: slot.id.clone(), index }));
    }
    let Some(junkman) = slot.junkman else { return };
    kit::needs(ui, junkman.available, "Not with the parts fitted now.", |ui| {
        let mut on = junkman.on;
        if kit::toggle(ui, &format!("{} Junkman", slot.label), &mut on, false, "The unique package on top.") {
            actions.push(PanelAction::Vehicle(Change::Junkman { slot: slot.id.clone(), on }));
        }
    });
}

/// The performance shortcuts of the garage: stock, maximum, maximum with every Junkman package.
fn shortcuts(ui: &mut egui::Ui, options: &VehicleOptions, actions: &mut Vec<PanelAction>) {
    if options.levels.is_none() {
        alone(ui, "The car viewer has no physics: start driving to set the performance.");
        return;
    }
    const ALL: [Shortcut; 3] = [Shortcut::Stock, Shortcut::Maximum, Shortcut::MaximumJunkman];
    if let Some(at) = kit::buttons(ui, "Everything at once", &["Stock", "Maximum", "Junkman"], "") {
        actions.push(PanelAction::Vehicle(Change::Shortcut(ALL[at])));
    }
}

/// The body's own colour, and the catalogue's quick finishes: the colour stays, the finish changes.
fn body_colour(ui: &mut egui::Ui, options: &VehicleOptions, actions: &mut Vec<PanelAction>) {
    kit::heading(ui, "Body");
    let Some(paint) = options.paintwork else {
        alone(ui, "This vehicle has a fixed livery.");
        return;
    };
    let mut colour = paint.custom;
    let shown = paint.original.unwrap_or([128; 3]);
    if kit::colour_or(ui, "Body color", &mut colour, (shown, "own paint"), "") {
        actions.push(PanelAction::Vehicle(Change::Color(colour)));
    }
    if options.finishes.is_empty() {
        return;
    }
    let mut hash = options.finishes.iter().find(|finish| finish.active).map(|finish| finish.hash);
    let all: Vec<Option<u32>> = options.finishes.iter().map(|finish| Some(finish.hash)).collect();
    let name = |hash: &Option<u32>| {
        let finish = options.finishes.iter().find(|finish| Some(finish.hash) == *hash);
        finish.map_or_else(|| "As it comes".to_owned(), |finish| finish.label.clone())
    };
    let changed = kit::pick_named(ui, "Paint finish", &mut hash, &all, None::<Option<u32>>, name, "The color stays.");
    if let Some(hash) = hash.filter(|_| changed) {
        actions.push(PanelAction::Vehicle(Change::Finish(hash)));
    }
}

fn gear(ui: &mut egui::Ui, view: &PanelView<'_>, actions: &mut Vec<PanelAction>) {
    let Some(rows) = view.gear else {
        alone(ui, "No mod offers rider gear.");
        return;
    };
    if !view.options.is_some_and(|options| options.bike) {
        alone(ui, "This is not a bike: the gear is worn on the next one.");
    }
    for row in rows {
        gear_row(ui, row, actions);
    }
}

fn gear_row(ui: &mut egui::Ui, row: &GearRow, actions: &mut Vec<PanelAction>) {
    let mut worn = row.worn;
    let all: Vec<usize> = (0..row.entries.len()).collect();
    let name = |at: &usize| row.entries[*at].label.clone();
    if kit::pick_named(ui, row.part.label(), &mut worn, &all, 0, name, "Kept in your profile.") {
        actions.push(PanelAction::Gear { part: row.part, id: row.entries[worn].id.clone() });
    }
}
