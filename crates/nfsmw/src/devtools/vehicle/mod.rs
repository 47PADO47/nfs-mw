//! The vehicle panel (F11): everything about the vehicle on show, page by page. What it lists comes from the vehicle's own data
//! (`garage::options`), not from a list of its own, and a change is on the vehicle at once, in the world and in the car viewer.
//!
//! The view is a pure function of what the vehicle offers: it returns what was asked, and `run_ui` applies it.

mod gear;
mod pages;

use super::kit::{self, Dock, Shell};
use super::panels::{Panel, VehiclePage};
use crate::garage::options::{Change, VehicleOptions};
use crate::garage::rider_gear::Part;
pub(crate) use gear::{
    GearRow, current as current_gear, ensure_catalogue as ensure_gear_catalogue, list as gear_list, set as set_gear,
    stock as stock_gear,
};

/// What the panel asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PanelAction {
    Vehicle(Change),
    /// Wear this item (its id; empty: the rider's own gear) on a part of the rider.
    Gear {
        part: Part,
        id: String,
    },
}

/// What the panel shows.
pub(crate) struct PanelView<'a> {
    pub options: Option<&'a VehicleOptions>,
    pub gear: Option<&'a [GearRow]>,
    /// What the last change said.
    pub message: Option<&'a str>,
    /// The scene has a garage: the pages that need it (tuning, lights, setups, the vinyl colours, gauges and plate) are hosted.
    pub hosted: bool,
}

pub(crate) fn show(
    ctx: &egui::Context,
    view: &PanelView<'_>,
    page: &mut VehiclePage,
    hosted: &mut dyn FnMut(&mut egui::Ui, VehiclePage),
) -> Vec<PanelAction> {
    let mut actions = Vec::new();
    let mut section = VehiclePage::ALL.iter().position(|listed| listed == page).unwrap_or(0);
    let shell = Shell {
        panel: Panel::Vehicle,
        sections: &VehiclePage::ALL.map(VehiclePage::label),
        status: view.options.map(|options| options.name.clone()).unwrap_or_default(),
        message: view.message,
        dock: Dock::Left,
    };
    shell.show(
        ctx,
        &mut section,
        |_| {},
        |ui, at| {
            let search = kit::searching(ui.ctx());
            for (index, page) in VehiclePage::ALL.into_iter().enumerate() {
                if search || index == at {
                    pages::body(ui, view, page, &mut actions, hosted);
                }
            }
        },
    );
    *page = VehiclePage::ALL[section];
    actions
}
