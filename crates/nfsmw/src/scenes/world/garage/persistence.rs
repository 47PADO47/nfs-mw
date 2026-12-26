//! Native customization saves plus versioned extensions for RGB and mod fields.
use anyhow::{Context, Result};
use blackbox_gfx::RenderBackend;
use game_install::GameDir;

use super::{WorldScene, records};
use crate::career::{CareerHandle, ProfileDir};
use crate::garage::{Model, Selection, presets};

fn path(profiles: &ProfileDir, alias: &str) -> Result<std::path::PathBuf> {
    Ok(profiles.mod_data_dir(alias)?.join("garage.toml"))
}

fn extension_payload(
    profiles: &ProfileDir,
    alias: &str,
    handle: u32,
    record: &nfsmw_career::stable::CustomizationRecord,
    selection: &Selection,
) -> Result<String> {
    let mut table = toml::Table::new();
    table.insert("record".into(), records::fingerprint(record).into());
    table.insert("selection".into(), presets::encode(selection)?.into());
    crate::preset_store::updated(&path(profiles, alias)?, &format!("{handle:08x}"), &toml::to_string(&table)?)
}

#[cfg(test)]
fn save_extension(
    profiles: &ProfileDir,
    alias: &str,
    handle: u32,
    record: &nfsmw_career::stable::CustomizationRecord,
    selection: &Selection,
) -> Result<()> {
    let file = path(profiles, alias)?;
    std::fs::create_dir_all(file.parent().context("Missing extension folder")?)?;
    std::fs::write(file, extension_payload(profiles, alias, handle, record, selection)?)?;
    Ok(())
}

/// Replacing the native file is the commit point. A failed native write restores the prior extension.
pub(super) fn save_purchase(
    profiles: &ProfileDir,
    alias: &str,
    handle: u32,
    record: &nfsmw_career::stable::CustomizationRecord,
    selection: &Selection,
    native: &[u8],
) -> Result<()> {
    profiles.recover_extensions(alias)?;
    let extension = extension_payload(profiles, alias, handle, record, selection)?;
    profiles.write_with_extension(alias, native, "garage.toml", extension.as_bytes())
}

/// The setup last stored for the car, if it still describes the native `record`.
fn stored(
    profiles: &ProfileDir,
    alias: &str,
    handle: u32,
    record: &nfsmw_career::stable::CustomizationRecord,
) -> Result<Option<String>> {
    profiles.recover_extensions(alias)?;
    let file = path(profiles, alias)?;
    let key = format!("{handle:08x}");
    if !crate::preset_store::names(&file)?.contains(&key) {
        return Ok(None);
    }
    let table: toml::Table = crate::preset_store::load(&file, &key)?.parse()?;
    if table.get("record").and_then(toml::Value::as_str) != Some(records::fingerprint(record).as_str()) {
        return Ok(None);
    }
    let payload = table.get("selection").and_then(toml::Value::as_str).context("Invalid garage extension")?;
    Ok(Some(payload.to_owned()))
}

pub(super) fn extension(
    profiles: &ProfileDir,
    alias: &str,
    handle: u32,
    record: &nfsmw_career::stable::CustomizationRecord,
    model: &Model,
) -> Result<Option<Selection>> {
    let Some(payload) = stored(profiles, alias, handle, record)? else { return Ok(None) };
    Ok(Some(presets::restore(&payload, model)?.selection))
}

/// The setup to store with the purchase of `selection`. The native record can name only installed parts; the extension also
/// keeps the names of the car's parts whose mod is away. `record` is the native record before the purchase.
pub(super) fn keep_missing(
    profiles: &ProfileDir,
    alias: &str,
    handle: u32,
    record: &nfsmw_career::stable::CustomizationRecord,
    selection: &Selection,
    model: &Model,
) -> Selection {
    let previous = stored(profiles, alias, handle, record).unwrap_or_else(|error| {
        log::warn!("the previous garage extension of {} is not readable: {error:#}", selection.car);
        None
    });
    presets::keep_missing(selection, previous.as_deref(), model)
}

#[cfg(test)]
#[path = "persistence_tests.rs"]
mod tests;

impl WorldScene {
    pub(in crate::scenes::world) fn driving_current_career_car(&self) -> bool {
        self.career
            .handle
            .with(|career| {
                let Some(car) = career.stable.car_by_handle(career.settings.car_handle) else { return false };
                self.garage.cars.iter().find(|entry| entry.folder == self.last_car).is_some_and(|entry| {
                    car.vehicle_key == blackbox_attrib::vlt_hash(&entry.physics_name.to_ascii_lowercase())
                })
            })
            .unwrap_or(false)
    }

    /// Restores only the current owned car. An unavailable mod part is reported and left at stock.
    pub(in crate::scenes::world) fn restore_career_garage(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        let profiles = self.career.profiles.as_ref();
        let current = current_career_car(&self.dir, &mut self.garage, &self.career.handle, profiles)?;
        let Some((handle, selection)) = current else { return Ok(()) };
        // Loading a profile is not fitting a new purchase and must not cool its heat.
        self.career.garage = Some(super::session::ShopSession::new(self.garage.applied.clone(), Some(handle)));
        let result = self.apply_garage_selection(renderer, selection);
        self.career.garage = None;
        result
    }
}

/// The handle of the car the career is in now, and how it is fitted; `None` without a career or for a car it does not
/// own. Its parts are found first.
pub(in crate::scenes::world) fn current_career_car(
    dir: &GameDir,
    garage: &mut Model,
    career: &CareerHandle,
    profiles: Option<&ProfileDir>,
) -> Result<Option<(u32, Selection)>> {
    let saved = career.with(|career| {
        let handle = career.settings.car_handle;
        let car = career.stable.car_by_handle(handle)?;
        let named = |physics: &str| blackbox_attrib::vlt_hash(&physics.to_ascii_lowercase());
        let entry = garage.cars.iter().find(|entry| car.vehicle_key == named(&entry.physics_name))?;
        let record = career.stable.customization_for_handle(handle)?;
        Some((career.alias.clone(), handle, entry.folder.clone(), record))
    });
    let Some((alias, handle, folder, record)) = saved.flatten() else { return Ok(None) };
    super::discover_parts(dir, garage, &folder)?;
    super::career_preview_selection(dir, garage, &folder, &alias, handle, &record, profiles)
        .map(|selection| Some((handle, selection)))
}
