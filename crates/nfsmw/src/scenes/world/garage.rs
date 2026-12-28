//! Discover installed vehicles and apply garage requests without modifying installed assets.

use anyhow::{Context, Result, ensure};
use blackbox_gfx::RenderBackend;
use game_install::GameDir;
use nfsmw_data::car::mods as car_mods;
use nfsmw_data::car::{
    CarTables, Paint, customization,
    physics::{PerformanceCatalog, PhysicsData},
    slot, stock_parts,
};

use super::WorldScene;
pub(super) use crate::garage::Model;
use crate::garage::{Car, Category, Selection};

mod camera;
mod checkout;
pub(super) mod command;
mod driven;
mod options;
use crate::car_names as names;
mod pause_tuning;
mod persistence;
pub(super) use persistence::current_career_car;
pub(super) mod plate_command;
mod quote;
mod records;
pub(super) mod session;
mod showroom;

pub(crate) fn catalog(dir: &GameDir, physics: &PhysicsData) -> Result<Model> {
    // The rider's gear a mod offers (`RIDER/GEAR/gear.json`): the Visual category lists its pages for a bike.
    crate::garage::rider_gear::scan(dir);
    let tables = CarTables::load(dir)?;
    let ratings = nfsmw_data::car::physics::ratings::RatingBook::load(dir)?;
    let mut frontend = physics.database().clone();
    frontend.load(&nfsmw_data::read_unwrapped(dir, nfsmw_data::career_cars::FE_ATTRIB_FILE)?)?;
    let mut cars = Vec::new();
    let brands: Vec<_> = tables.types.iter().map(|car| car.manufacturer.clone()).collect();

    for folder in nfsmw_data::car::list(dir) {
        // Shared accessory folders have geometry but are not vehicle types.
        let Some(car_type) = tables.car_type_for_folder(&folder) else { continue };
        let Some(category) = Category::from_usage(car_type.usage_type) else { continue };
        // A mod's cop-only car is a police car (usage 1): it is listed under Police like the stock cops, for the developer
        // garage. The player's lists take racing cars only (`frontend/garage_scene.rs`), so it is not offered there.
        let Ok(data) = physics.car(&car_type.type_name) else { continue };
        if data.spec.engine.torque.len() < 2
            || !data.spec.engine.torque.iter().any(|t| *t > 0.0)
            || data.spec.engine.red_line <= data.spec.engine.idle
            || data.spec.transmission.gear_ratio.len() <= 2
            || data.spec.transmission.gear_ratio[2] <= 0.0
        {
            continue;
        }
        let (name, manufacturer) =
            names::display(&car_type.type_name, &car_type.manufacturer, &brands, &crate::i18n::game);
        let original_color = stock_parts(&tables, car_type)[slot::BASE_PAINT].map(|part| Paint::of(&tables, &part).rgb);
        // A mod car's upgrades, bars and package texts come from its own stats (nothing of a stock car's record).
        let own_stats = car_mods::stats(&folder);
        let record = car_mods::handling_record(&car_type.type_name);
        let performance = match own_stats {
            Some(stats) => car_mods::components::catalog::performance(&folder, stats),
            None => PerformanceCatalog::read(physics.database(), record)?,
        };
        let details_name = own_stats.map_or(record, |_| folder.as_str());
        let performance_details = nfsmw_data::car::physics::performance::PerformanceDetails::read(
            &frontend,
            details_name,
            &performance,
            data.spec.induction.kind() == blackbox_vehicle::induction::InductionKind::Turbo,
        );
        let performance_ratings = match own_stats {
            Some(stats) => ratings.for_stats(stats),
            None => ratings.for_car(record),
        };
        cars.push(Car {
            folder,
            name,
            manufacturer,
            category,
            original_color,
            paintable: car_type.skinnable,
            hero: car_type.index == 0x29
                && tables.stock_types.iter().any(|native| native.type_name_hash == car_type.type_name_hash),
            physics_name: car_type.type_name.clone(),
            performance,
            performance_details,
            performance_ratings,
            parts: None,
            unavailable: None,
        });
    }
    cars.sort_by(|a, b| (&a.manufacturer, &a.name).cmp(&(&b.manufacturer, &b.name)));
    let config = crate::settings::Settings::config_path();
    let lighting = crate::garage::vehicle_lighting::Overrides::load(config.as_deref());
    Ok(Model { cars, lighting, exhaust_style_path: config, ..Model::default() })
}

/// Imported original My Cars records retain their exact handle identity.
pub(crate) fn native_my_car_handle(
    dir: &GameDir,
    model: &Model,
    folder: &str,
    handle: u32,
) -> Result<Option<Selection>> {
    let entry = model.cars.iter().find(|entry| entry.folder == folder).context("Car is not installed")?;
    let vehicle_key = blackbox_attrib::vlt_hash(&entry.physics_name.to_ascii_lowercase());
    let record = crate::career::CareerHandle::shared()
        .with_loaded(|career| {
            let car = career
                .stable
                .cars
                .iter()
                .find(|car| car.is_quick_race() && car.vehicle_key == vehicle_key && car.handle == handle)?;
            career.stable.customization_for_handle(car.handle)
        })
        .flatten();
    let Some(record) = record else { return Ok(None) };
    Ok(Some(records::read(&record, &CarTables::load(dir)?, folder, model)?))
}

/// Resolve an owned car for its preview or the road. An unavailable mod cannot hide a valid native car.
pub(crate) fn career_preview_selection(
    dir: &GameDir,
    model: &Model,
    folder: &str,
    alias: &str,
    handle: u32,
    record: &nfsmw_career::stable::CustomizationRecord,
    profiles: Option<&crate::career::ProfileDir>,
) -> Result<Selection> {
    let native = records::read(record, &CarTables::load(dir)?, folder, model);
    let Some(profiles) = profiles else { return native };
    let mut saved = match persistence::extension(profiles, alias, handle, record, model) {
        Ok(Some(saved)) => saved,
        Ok(None) => return native,
        Err(error) => {
            log::warn!("garage extension unavailable for {folder}: {error:#}");
            return native;
        }
    };
    ensure!(saved.car == folder, "The saved garage extension belongs to a different car");
    // The extension names its parts. The record's indices move when a mod with parts is added or removed, so what they
    // point at now cannot overrule it.
    match native {
        Ok(native) => saved.inherit_native_color_parts(&native),
        Err(error) => log::warn!("{folder}: the native record does not fit the installed parts: {error:#}"),
    }
    Ok(saved)
}

/// Finds the parts that fit the car in `folder`, once.
pub(super) fn discover_parts(dir: &GameDir, garage: &mut Model, folder: &str) -> Result<()> {
    let Some(car) = garage.cars.iter_mut().find(|car| car.folder == folder) else { return Ok(()) };
    if car.parts.is_some() {
        return Ok(());
    }
    let mut catalog = customization::Inventory::shared(dir)?.catalog(dir, folder)?;
    crate::garage::listing::arrange(&mut catalog, &crate::i18n::game);
    car.parts = Some(catalog.into());
    Ok(())
}

#[cfg(test)]
mod checkout_tests;
#[cfg(test)]
mod customization_tests;
#[cfg(test)]
mod driven_tests;
#[cfg(test)]
mod room_light_tests;
#[cfg(test)]
mod tests;

impl WorldScene {
    pub(super) fn discover_garage_parts(&mut self, folder: &str) -> Result<()> {
        discover_parts(&self.dir, &mut self.garage, folder)
    }

    pub(super) fn apply_garage_selection(
        &mut self,
        renderer: &mut dyn RenderBackend,
        selection: Selection,
    ) -> Result<()> {
        let worn = self.garage.worn().clone();
        let driven::Checked { tunings, physics, changed_parts } = self.check_garage_selection(&selection, &worn)?;
        if selection.car == self.last_car
            && !changed_parts
            && selection.color == worn.color
            && let Some(drive) = self.players.lead_mut()
        {
            if let Some(physics) = physics {
                drive.set_performance(physics, selection.performance);
            }
            self.commit_garage_selection(selection, tunings);
            return Ok(());
        }
        if selection.car == self.last_car
            && !changed_parts
            && let Some(rgb) = selection.color
            && let Some(drive) = self.players.lead_mut()
        {
            drive.recolor(renderer, rgb, self.sun.to_sun())?;
            if let Some(physics) = physics {
                drive.set_performance(physics, selection.performance);
            }
            self.commit_garage_selection(selection, tunings);
            self.reflection_last = None;
            return Ok(());
        }
        let folder = selection.car.clone();
        let options = nfsmw_data::car::LoadOptions { lod: 'A', all_parts: false, preset: None };
        let rebuild = blackbox_trace::scope("Garage: car rebuild");
        let prepared = self.prepared_cars.take(&folder, None, &selection.parts);
        let previews = self.career.garage.as_ref().map(|session| &session.previews);
        let mut model = match (prepared, previews) {
            (Some(model), _) => model,
            (None, Some(previews)) => previews.load_driving(&self.dir, &folder, &options, &selection.parts)?,
            (None, None) => nfsmw_data::car::load_customized_driving(&self.dir, &folder, &options, &selection.parts)?,
        };
        if let Some(color) = selection.color {
            model.set_body_color(color)?;
        }
        drop(rebuild);
        // Loading, paint validation and physics validation precede replacing the active rig.
        self.physics_of(&model)?;
        if folder == self.last_car
            && let Some(drive) = self.players.lead_mut()
        {
            drive.replace_model(renderer, model, self.car_shading, self.sun.to_sun());
            if let Some(physics) = physics {
                drive.set_performance(physics, selection.performance);
            }
            self.commit_garage_selection(selection, tunings);
            self.reflection_last = None;
            return Ok(());
        }
        // Comparison placement is useful only after the player explicitly detaches the view.
        // A normal car swap must never create a fixed camera bookmark.
        let comparing = self.extra.freecam || self.extra.selected_bookmark.is_some();
        let preserved = self
            .players
            .lead()
            .filter(|_| self.extra.camera.preserve_framing && comparing)
            .and_then(|drive| drive.last_good());
        self.start_driving_setup(renderer, folder, model, None, false)?;
        self.reset_player_night_lights();
        if let (Some(drive), Some(spawn)) = (self.players.lead_mut(), preserved) {
            drive.respawn_at(spawn);
        }
        if let Some(drive) = self.players.lead_mut()
            && let Some(physics) = physics
        {
            drive.set_performance(physics, selection.performance);
        }
        self.commit_garage_selection(selection, tunings);
        self.prepare_drive();
        if self.extra.freecam {
            self.view = super::View::Fly;
        }
        self.reflection_last = None;
        Ok(())
    }

    fn commit_garage_selection(&mut self, selection: Selection, tunings: blackbox_vehicle::Tunings) {
        // Applying is a preview or a developer experiment. Only normal checkout changes the career.
        if let Some(drive) = self.players.lead_mut() {
            drive.set_tuning(selection.tuning, tunings);
        }
        self.garage.worn = None;
        self.garage.applied = selection.clone();
        self.garage.draft = selection;
    }
}
