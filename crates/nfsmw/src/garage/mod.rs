//! Session-local garage selections, shared by the overlay and driving scenes.

mod appearance;
mod catalog_snapshot;
pub use catalog_snapshot::CatalogSnapshot;
mod color_parts;
mod controls;
mod exhaust;
pub(crate) mod hosted;
pub use exhaust::ExhaustSelection;
mod backfire;
pub use backfire::BackfireEvent;
#[cfg(test)]
mod hosted_tests;
#[cfg(test)]
mod interaction_tests;
pub(crate) mod light_kit;
mod lighting_ui;
pub(crate) mod listing;
mod menu;
#[cfg(test)]
pub(crate) mod menu_fixture;
pub(crate) mod menu_rows;
pub(crate) mod menu_slots;
#[cfg(test)]
mod menu_slots_tests;
#[cfg(test)]
mod menu_tests;
pub(crate) mod my_cars;
pub(crate) mod options;
pub(crate) mod plate_edit;
pub(crate) mod plates;
pub(crate) mod presets;
pub(crate) mod pricing;
pub(crate) mod rider_gear;
#[cfg(test)]
mod tests;
mod tuning;
pub(crate) mod vehicle_lighting;
mod view;

use bevy_ecs::resource::Resource;

use crate::input::{MouseCapture, UiFocus};

pub use menu::MenuEvent;
pub(crate) use menu::can_confirm;
pub(crate) use view::go_to;
pub use view::show;

/// Installed front-end platform displayed by a normal garage page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The Add New Car tile, before opening the stock selector.
    EmptyCars,
    Cars,
    Customization,
    Backroom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    Racing,
    Police,
}

impl Category {
    /// CarTypeInfos usage values documented in docs/formats/cardata.md.
    pub fn from_usage(usage: i32) -> Option<Self> {
        match usage {
            0 => Some(Self::Racing),
            1 => Some(Self::Police),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Racing => "Racing cars",
            Self::Police => "Police",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Car {
    pub folder: String,
    pub name: String,
    pub manufacturer: String,
    pub category: Category,
    pub original_color: Option<[u8; 3]>,
    pub paintable: bool,
    /// Original fixed hero-car restriction, derived from the packed native CarType identifier.
    pub hero: bool,
    pub physics_name: String,
    pub performance: nfsmw_data::car::physics::PerformanceCatalog,
    pub performance_details: nfsmw_data::car::physics::performance::PerformanceDetails,
    /// Original frontend stock/max endpoints, normalized across the installed vehicle population.
    pub performance_ratings: Option<nfsmw_data::car::physics::ratings::RatingEndpoints>,
    pub parts: Option<CatalogSnapshot>,
    /// An installed vehicle that cannot be driven remains listed with a reason.
    pub unavailable: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub car: String,
    /// None restores the installed paint.
    pub color: Option<[u8; 3]>,
    pub performance: nfsmw_data::car::physics::PerformancePackage,
    pub tuning: nfsmw_data::car::physics::tuning::TuningSelection,
    pub parts: nfsmw_data::car::customization::Selection,
    pub gauges: GaugeSelection,
    pub exhaust: ExhaustSelection,
    /// The rider's gear a bike's shop sells (`rider_gear`): the player's, so it is the same for every bike and is not kept with
    /// the car (`presets` and the career's garage extension leave it out; the profile's `rider-gear.toml` keeps it). Only a shop
    /// session reads or changes it: it is the profile's kept choice there, and a purchase writes it back.
    pub gear: rider_gear::Choice,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GaugeSelection {
    pub skin: u8,
    pub backing: Option<[u8; 3]>,
    pub needle: Option<[u8; 3]>,
    pub digits: Option<[u8; 3]>,
    #[serde(default, with = "color_parts")]
    pub color_parts: [Option<u32>; 3],
}

impl GaugeSelection {
    pub fn colors(&self) -> [Option<[u8; 3]>; 3] {
        [self.backing, self.needle, self.digits]
    }

    pub fn validate(&self, catalog: &nfsmw_data::car::customization::Catalog) -> anyhow::Result<()> {
        anyhow::ensure!(self.skin == 0 || catalog.gauge_skins.contains(&self.skin), "Gauge skin is unavailable");
        for (index, hash) in self.color_parts.into_iter().enumerate() {
            catalog.validate_palette_color(3 + index, hash, self.colors()[index])?;
        }
        Ok(())
    }

    /// `Catalog::drop_unavailable` for the gauges.
    pub(crate) fn drop_unavailable(&mut self, catalog: &nfsmw_data::car::customization::Catalog) -> Option<String> {
        let colors = self.colors();
        for (index, part) in self.color_parts.iter_mut().enumerate() {
            if catalog.validate_palette_color(3 + index, *part, colors[index]).is_err() {
                *part = None;
            }
        }
        if self.skin == 0 || catalog.gauge_skins.contains(&self.skin) {
            return None;
        }
        Some(format!("gauges {}", std::mem::take(&mut self.skin)))
    }

    /// `customization::Selection::keep_dropped` for the gauges.
    pub(crate) fn keep_dropped(&mut self, saved: &Self, fitted: &Self) {
        if self.skin == 0 && fitted.skin == 0 {
            self.skin = saved.skin;
        }
        for index in 0..self.color_parts.len() {
            if self.colors()[index] == saved.colors()[index] && fitted.color_parts[index].is_none() {
                self.color_parts[index] = self.color_parts[index].or(saved.color_parts[index]);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum OptionsTab {
    #[default]
    Performance,
    Tuning,
    Appearance,
    Parts,
}

#[derive(Clone, Default)]
pub struct Model {
    /// The preview is preparing on a worker; menus can browse, but cannot accept it yet.
    pub preview_loading: bool,
    /// One-shot scene completion consumed by the native frontend controller.
    pub preview_update: PreviewUpdate,
    pub open_requested: bool,
    /// Career shop limits the session to the selected owned vehicle.
    pub shop: bool,
    pub lock_car: bool,
    pub backroom: bool,
    /// Latest validated checkout quote; an absent quote blocks a shop purchase.
    pub shop_total: Option<u32>,
    pub shop_refund: Option<u32>,
    /// The validated cart lines, from installed prices and trade-in rules.
    pub shop_items: Vec<nfsmw_career::economy::shop::Item>,
    pub shop_cash: Option<u32>,
    pub shop_markers: Option<u32>,
    pub shop_marker_counts: [u32; 17],
    pub pricing: Option<pricing::Pricing>,
    pub shop_heat: Option<(f32, f32)>,
    pub gauge_max_rpm: f32,
    pub gauge_has_turbo: bool,
    /// Whether the HUD in use draws gauges of its own instead of the ones the car has: there is nothing to see of a new
    /// set then ([`Self::lists_gauges`]).
    pub gauges_hidden: bool,
    /// Persisted reward entitlement used by the original Ford GT performance-detail variant.
    pub castrol_unlocked: bool,
    /// The highest unlocked ordinary package for each category in My Cars; Junkman remains unchanged.
    pub maximum_regular: Option<nfsmw_data::car::physics::PerformancePackage>,
    pub custom_slots: Vec<(String, String)>,
    pub custom_slot_cars: std::collections::HashMap<String, String>,
    pub custom_slot: Option<String>,
    pub custom_slots_enabled: bool,
    pub custom_slot_limit: usize,
    /// Number of cars at the front of the catalogue that Add Car offers. Other entries can still load a save.
    pub add_car_count: Option<usize>,
    pub pending_delete: bool,
    pub shop_error: Option<String>,
    pub selection_locked: bool,
    /// The language label that explains the selection's lock (`CUSTOMIZATION_<category>_<level>`), shown in place of
    /// `shop_error` when the install has it.
    pub lock_blurb: Option<u32>,
    /// The shop's unlock table (`docs/specs/garage-part-order.md`, "Unlock progress"): which choices the lists offer and
    /// which are new. `None` lists every choice and marks none new.
    pub unlocks: Option<nfsmw_career::economy::unlocks::View>,
    /// Focus for device-independent menu navigation.
    pub menu_row: usize,
    pub(super) menu_scroll: bool,
    /// The page of the F6 panel on show; the first two follow `category`.
    pub page: usize,
    /// Cosmetic flame preview while the F6 world is frozen; never stored in a car preset.
    pub exhaust_preview: bool,
    pub backfire_preview: Option<BackfireEvent>,
    pub(super) exhaust_style_dirty: bool,
    /// Only a real garage session owns a config destination; standalone UI models remain side-effect free.
    pub(crate) exhaust_style_path: Option<std::path::PathBuf>,
    pub(crate) lighting: vehicle_lighting::Overrides,
    pub category: Category,
    pub cars: Vec<Car>,
    pub applied: Selection,
    /// What the driven car wears while `applied` is shown only on a showroom's car (`scenes/world/garage/driven.rs`).
    pub(crate) worn: Option<Selection>,
    pub draft: Selection,
    pub message: Option<Result<String, String>>,
    pub preset_picker: crate::preset_store::Picker,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewUpdate {
    #[default]
    None,
    SlotReady,
    Failed,
}

/// Where [`Model::shop_marker_counts`] has the markers for a set of gauges.
pub(crate) const GAUGE_MARKERS: usize = 13;

impl Model {
    pub fn add_cars(&self) -> impl Iterator<Item = &Car> {
        self.cars.iter().filter(|car| car.category == Category::Racing).take(self.add_car_count.unwrap_or(usize::MAX))
    }

    pub fn selected(&self) -> Option<&Car> {
        self.cars.iter().find(|car| car.folder == self.draft.car)
    }

    /// Whether the shop's lists, or the backroom's, have the gauges. A HUD with its own leaves them out, except where a
    /// marker waits to be spent on them.
    pub(crate) fn lists_gauges(&self, backroom: bool) -> bool {
        !self.gauges_hidden || (backroom && self.shop_marker_counts[GAUGE_MARKERS] > 0)
    }

    /// The selection the driven car wears.
    pub(crate) fn worn(&self) -> &Selection {
        self.worn.as_ref().unwrap_or(&self.applied)
    }

    pub fn select(&mut self, car: String) {
        let style = self.draft.exhaust.style();
        // The rider's gear is the player's, not the car's: the next car is worn by the same rider.
        let gear = std::mem::take(&mut self.draft.gear);
        self.draft = Selection { car, gear, ..Selection::default() };
        self.draft.exhaust.set_style(style);
        self.message = None;
    }

    pub fn reset_draft(&mut self) {
        self.pending_delete = false;
        self.menu_row = 0;
        self.menu_scroll = true;
        self.draft = self.applied.clone();
        if self.draft.car.is_empty()
            && let Some(car) = self.cars.iter().find(|car| car.category == self.category && car.unavailable.is_none())
        {
            self.draft.car = car.folder.clone();
        }
        self.message = None;
        if let Some(car) = self.selected() {
            self.category = car.category;
        }
    }
}

/// Input ownership belongs to the app, not a particular world scene.
#[derive(Resource, Default)]
pub struct Overlay {
    /// Normal garage presentation; F6 retains the developer overlay.
    pub menu: bool,
    pub menu_requested: bool,
    pub open: bool,
    /// A startup request can wait while the front end creates its driving scene.
    pub start_requested: bool,
    /// Also blocks the opening/closing frame from reaching the front end.
    pub had_input: bool,
    restore_capture: bool,
}

impl Overlay {
    pub fn set_open(&mut self, open: bool, capture: &mut MouseCapture, focus: &mut UiFocus) {
        if open == self.open {
            return;
        }
        self.had_input = true;
        self.open = open;
        focus.0 = open;
        if open {
            self.restore_capture = capture.0;
            capture.0 = false;
            return;
        }
        capture.0 = self.restore_capture;
    }
}

/// Opens a garage at startup (`--open-garage`): the F6 car browser, or with a tab the vehicle panel (F11) on the page the tab was.
pub fn start(app: &mut bevy_app::App, tab: Option<OptionsTab>) {
    let world = app.world_mut();
    if let Some(tab) = tab {
        let mut panels = world.resource_mut::<crate::devtools::panels::DevPanels>();
        panels.page = match tab {
            OptionsTab::Performance => crate::devtools::panels::VehiclePage::Performance,
            OptionsTab::Tuning => crate::devtools::panels::VehiclePage::Tuning,
            OptionsTab::Appearance => crate::devtools::panels::VehiclePage::Appearance,
            OptionsTab::Parts => crate::devtools::panels::VehiclePage::Parts,
        };
        panels.request(crate::devtools::panels::Request::Open {
            panel: crate::devtools::panels::Panel::Vehicle,
            from_menu: false,
        });
        return;
    }
    let mut host = world.non_send_mut::<crate::app::Host>();
    let Some(model) = host.scene.garage() else {
        world.resource_mut::<Overlay>().start_requested = true;
        return;
    };
    model.reset_draft();
    world.resource_mut::<Overlay>().open = true;
    world.resource_mut::<UiFocus>().0 = true;
    world.resource_mut::<MouseCapture>().0 = false;
}
