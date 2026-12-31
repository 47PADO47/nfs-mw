//! Persistent car setups submitted through the normal validated garage transaction.
use super::{Model, Selection};
use anyhow::{Context, Result, ensure};
use nfsmw_data::car::physics::{PerformanceCategory, PerformancePackage, tuning::TuningSelection};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Part {
    slot: usize,
    hash: u32,
}

#[derive(Serialize, Deserialize)]
struct Decal {
    zone: usize,
    position: usize,
    hash: u32,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    #[serde(default, skip_serializing_if = "nfsmw_data::car::finishes::Finishes::is_default")]
    finishes: nfsmw_data::car::finishes::Finishes,
    version: u32,
    car: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<[u8; 3]>,
    levels: [u8; 7],
    junkman: u8,
    tuning: [[i8; 7]; 3],
    active_tuning: u8,
    parts: Vec<Part>,
    #[serde(default)]
    decals: Vec<Decal>,
    #[serde(default)]
    rim_color: Option<[u8; 3]>,
    #[serde(default)]
    vinyl_color1: Option<[u8; 3]>,
    #[serde(default)]
    vinyl_color2: Option<[u8; 3]>,
    #[serde(default)]
    vinyl_color3: Option<[u8; 3]>,
    #[serde(default, with = "super::color_parts")]
    vinyl_color_parts: [Option<u32>; 3],
    #[serde(default)]
    gauges: super::GaugeSelection,
    #[serde(default)]
    exhaust: super::ExhaustSelection,
    /// The components picked in the slots of a vehicle's own components that no model category or level holds (ADR 0014): slot
    /// id to component id, the empty id meaning the slot was emptied on purpose. Kept with the car, as its parts are.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    slots: std::collections::BTreeMap<String, String>,
}

/// The upgrades of a stored setup, without checking its parts against the installed car.
pub(crate) fn package(payload: &str) -> Result<PerformancePackage> {
    let stored: Stored = toml::from_str(payload).context("Invalid stored car setup")?;
    Ok(PerformancePackage { levels: stored.levels, junkman: stored.junkman })
}

pub(crate) fn encode(selection: &Selection) -> Result<String> {
    selection.exhaust.validate()?;
    selection.tuning.validate()?;
    let stored = Stored {
        finishes: selection.parts.finishes,
        version: 1,
        rim_color: selection.parts.rim_color,
        vinyl_color1: selection.parts.vinyl_colors[0],
        vinyl_color2: selection.parts.vinyl_colors[1],
        vinyl_color3: selection.parts.vinyl_colors[2],
        vinyl_color_parts: selection.parts.vinyl_color_parts,
        gauges: selection.gauges.clone(),
        exhaust: selection.exhaust.clone(),
        slots: selection.parts.slots.clone(),
        car: selection.car.clone(),
        color: selection.color,
        levels: selection.performance.levels,
        junkman: selection.performance.junkman,
        tuning: selection.tuning.profiles,
        active_tuning: selection.tuning.active,
        parts: selection
            .parts
            .parts
            .iter()
            .enumerate()
            .filter_map(|(slot, hash)| hash.map(|hash| Part { slot, hash }))
            .collect(),
        decals: selection
            .parts
            .decals
            .iter()
            .enumerate()
            .flat_map(|(zone, positions)| {
                positions
                    .iter()
                    .enumerate()
                    .filter_map(move |(position, hash)| hash.map(|hash| Decal { zone, position, hash }))
            })
            .collect(),
    };
    toml::to_string(&stored).context("Serializing car preset")
}

/// A saved car as far as the parts installed now allow.
pub(crate) struct Restored {
    pub selection: Selection,
    /// The saved choices that are not installed any more; the car wears stock there.
    pub missing: Vec<String>,
}

/// Reads a setup the player submits or shares: every choice in it must be available.
pub(crate) fn decode(text: &str, model: &Model) -> Result<Selection> {
    let mut selection = parse(text, model)?;
    selection.parts.slots = known_slots(&selection.car, selection.parts.slots);
    if let Some(catalog) = catalog(model, &selection.car) {
        selection.gauges.validate(catalog)?;
        catalog.validate(&selection.parts)?;
    }
    Ok(selection)
}

/// Reads a car the player already owns. A part that went away with its mod must not cost the car its other parts and paint.
pub(crate) fn restore(text: &str, model: &Model) -> Result<Restored> {
    let mut selection = parse(text, model)?;
    selection.parts.slots = known_slots(&selection.car, selection.parts.slots);
    let Some(catalog) = catalog(model, &selection.car) else {
        return Ok(Restored { selection, missing: Vec::new() });
    };
    let mut missing = catalog.drop_unavailable(&mut selection.parts);
    missing.extend(selection.gauges.drop_unavailable(catalog));
    if !missing.is_empty() {
        log::warn!("{}: saved parts are not installed, using stock: {}", selection.car, missing.join(", "));
    }
    Ok(Restored { selection, missing })
}

/// The setup to store for a car that was last saved as `previous`: `selection`, plus the names of the parts [`restore`] could
/// not fit. They come back when their mod does.
pub(crate) fn keep_missing(selection: &Selection, previous: Option<&str>, model: &Model) -> Selection {
    let mut stored = selection.clone();
    let Some(previous) = previous else { return stored };
    let (saved, fitted) =
        match parse(previous, model).and_then(|saved| Ok((saved, restore(previous, model)?.selection))) {
            Ok(setups) => setups,
            Err(error) => {
                log::warn!("{}: the previous setup is not carried over: {error:#}", selection.car);
                return stored;
            }
        };
    if saved.car != selection.car {
        return stored;
    }
    stored.parts.keep_dropped(&saved.parts, &fitted.parts);
    stored.gauges.keep_dropped(&saved.gauges, &fitted.gauges);
    stored
}

fn catalog<'a>(model: &'a Model, folder: &str) -> Option<&'a nfsmw_data::car::customization::Catalog> {
    model.cars.iter().find(|car| car.folder == folder)?.parts.as_deref()
}

/// Everything but the availability of the parts.
fn parse(text: &str, model: &Model) -> Result<Selection> {
    let mut stored: Stored = toml::from_str(text).context("Invalid car preset")?;
    stored.exhaust.validate()?;
    // Earlier presets wrote both default swatches even when the player never edited them.
    if matches!(
        (stored.exhaust.root, stored.exhaust.tail),
        ([80, 160, 255], [212, 175, 140]) | ([90, 200, 255], [42, 64, 255])
    ) {
        let defaults = super::ExhaustSelection::default();
        stored.exhaust.root = defaults.root;
        stored.exhaust.tail = defaults.tail;
    }
    ensure!(stored.version == 1, "Unsupported car preset schema");
    let car = model.cars.iter().find(|c| c.folder == stored.car).context("Preset car is not installed")?;
    ensure!(car.unavailable.is_none(), "Preset car is unavailable");
    ensure!(stored.color.is_none() || car.paintable, "Preset paint requires a paintable car");
    let performance = PerformancePackage { levels: stored.levels, junkman: stored.junkman };
    ensure!(performance.junkman & 128 == 0, "Invalid Junkman category");
    for category in PerformanceCategory::ALL {
        ensure!(
            performance.get(category) <= car.performance.categories[category as usize].max_level,
            "Preset {} stage is unavailable",
            category.label()
        );
        ensure!(
            !performance.has_junkman(category) || car.performance.junkman_available(category, performance),
            "Preset {} Junkman package is unavailable",
            category.label()
        );
    }
    let tuning = TuningSelection { profiles: stored.tuning, active: stored.active_tuning };
    tuning.validate()?;
    let mut parts = nfsmw_data::car::customization::Selection::default();
    for part in stored.parts {
        let slot = parts.parts.get_mut(part.slot).context("Invalid preset part slot")?;
        ensure!(slot.is_none(), "Duplicate preset part slot");
        *slot = Some(part.hash);
    }
    parts.slots = stored.slots;
    parts.finishes = stored.finishes;
    parts.rim_color = stored.rim_color;
    parts.vinyl_colors = [stored.vinyl_color1, stored.vinyl_color2, stored.vinyl_color3];
    parts.vinyl_color_parts = stored.vinyl_color_parts;
    for decal in stored.decals {
        let slot = parts
            .decals
            .get_mut(decal.zone)
            .and_then(|zone| zone.get_mut(decal.position))
            .context("Invalid preset decal position")?;
        ensure!(slot.is_none(), "Duplicate preset decal position");
        *slot = Some(decal.hash);
    }
    Ok(Selection {
        car: stored.car,
        color: stored.color,
        performance,
        tuning,
        parts,
        gauges: stored.gauges,
        exhaust: stored.exhaust,
        // The rider's gear is the profile's (`rider_gear`), not the car's: a car record has none.
        gear: Default::default(),
    })
}

/// The component picks of a saved car that its vehicle still accepts: a slot or a component the mod no longer has falls back to the
/// stock part (the log says which), as every other saved choice of a mod car does.
fn known_slots(
    folder: &str,
    saved: std::collections::BTreeMap<String, String>,
) -> std::collections::BTreeMap<String, String> {
    let own = nfsmw_data::car::mods::components::of(folder);
    saved
        .into_iter()
        .filter(|(slot, id)| {
            if super::light_kit::active().is_some_and(|kit| kit.accepts(slot, id)) {
                return true;
            }
            let accepted = own.and_then(|own| own.vehicle.slot(slot)).is_some_and(|slot| match id.is_empty() {
                true => slot.can_be_empty(),
                false => slot.offer(id).is_some(),
            });
            if !accepted {
                log::warn!(
                    "{folder}: the saved part {id:?} of {slot:?} is not offered any more; the stock part is used"
                );
            }
            accepted
        })
        .collect()
}

pub(super) fn show(ui: &mut egui::Ui, model: &mut Model) {
    match model.preset_picker.show(ui, "garage-presets.toml") {
        Some(crate::preset_store::Action::Save) => {
            let payload = encode(&model.draft).and_then(|text| {
                decode(&text, model)?;
                Ok(text)
            });
            model.preset_picker.save(payload);
        }
        Some(crate::preset_store::Action::Load) => {
            let result = model.preset_picker.load().and_then(|text| restore(&text, model));
            match result {
                Ok(Restored { selection, missing }) => {
                    model.category =
                        model.cars.iter().find(|c| c.folder == selection.car).expect("validated car").category;
                    model.draft = selection;
                    model.message = None;
                    model.preset_picker.report(Ok(match missing.is_empty() {
                        true => "Car preset loaded.".into(),
                        false => format!("Car preset loaded. Not installed: {}.", missing.join(", ")),
                    }));
                }
                Err(error) => model.preset_picker.report(Err(error)),
            }
        }
        None => {}
    }
}

#[cfg(test)]
mod tests;
