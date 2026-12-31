//! Category ordering and installed selections offered by the original garage.

use std::borrow::Cow;

use super::{Page, Section};
use crate::garage::{Model, menu_rows::Row};
use nfsmw_career::economy::unlocks::{Filter as UnlockFilter, View as UnlockView};
use nfsmw_data::car::customization::Category as Part;
use nfsmw_data::car::physics::PerformanceCategory as Hardware;

mod availability;
pub(super) mod decal;
pub(super) mod marks;
mod slots;
mod visual;
use visual::visual;

pub(super) struct Item {
    pub label: String,
    pub texture: u32,
    pub enabled: bool,
    pub next: Option<Page>,
    pub option: Option<usize>,
    pub row: Option<Row>,
    /// Why a vehicle's own rules refuse this choice with what the cart holds, in their words (only a vehicle with components has any).
    pub blocked: Option<String>,
}

impl Item {
    fn page(label: &str, texture: u32, next: Page, enabled: bool) -> Self {
        Self { label: label.into(), texture, next: Some(next), option: None, row: None, enabled, blocked: None }
    }

    /// The first entry of the rim brands and vinyl groups: the stock part itself, chosen without another list.
    fn stock(texture: u32) -> Self {
        Self { label: "Stock".into(), texture, enabled: true, next: None, option: Some(0), row: None, blocked: None }
    }
}

pub(super) fn items(page: Page, model: &Model) -> Vec<Item> {
    let mut entries = build(page, model);
    if model.shop && (page.backroom() || (page == Page::Main && model.backroom)) {
        entries.retain(|entry| availability::entry(page, entry, model));
    }
    entries
}

fn build(page: Page, model: &Model) -> Vec<Item> {
    // A vehicle with components lists its own slots in the Parts and Performance sections (`choices/slots.rs`).
    if let Page::Categories { section, backroom } = page
        && let Some(items) = slots::section(section, model, backroom)
    {
        return items;
    }
    match page {
        Page::Main => {
            [
                ("Parts", 0x6e0c_a66c, Section::Parts),
                ("Performance", 0x3987_d054, Section::Performance),
                ("Visual", 0x3e31_ba56, Section::Visual),
            ]
            .into_iter()
            .filter(|(_, _, section)| match section {
                Section::Parts => match slots::section(Section::Parts, model, model.backroom) {
                    // A vehicle with components has its Parts when its slots list a choice.
                    Some(items) => !items.is_empty(),
                    None => model.selected().filter(|car| !car.hero).and_then(|car| car.parts.as_ref()).is_some_and(
                        |catalog| Part::MODELS.into_iter().any(|part| !catalog.choices[part as usize].is_empty()),
                    ),
                },
                Section::Performance => match slots::section(Section::Performance, model, model.backroom) {
                    Some(items) => !items.is_empty(),
                    None => model
                        .selected()
                        .filter(|car| !car.hero)
                        .is_some_and(|car| car.performance.categories.iter().any(|category| category.max_level > 0)),
                },
                Section::Visual => true,
            })
            .map(|(label, texture, section)| {
                Item::page(label, texture, Page::Categories { section, backroom: model.backroom }, true)
            })
            .collect()
        }
        Page::Categories { section: Section::Parts, backroom } => [
            (Part::Body, 0x028c_24f6),
            (Part::Spoiler, 0xbb03_4ea6),
            (Part::Wheels, 0x0294_d2a3),
            (Part::Hood, 0x028f_7092),
            (Part::Roof, 0x7916_5861),
        ]
        .into_iter()
        .map(|(part, texture)| {
            let row = Row::Part(part);
            let available = model
                .selected()
                .and_then(|car| car.parts.as_ref())
                .is_some_and(|parts| !parts.choices[part as usize].is_empty());
            let next = match part {
                Part::Wheels => Page::RimBrands { backroom },
                Part::Spoiler => Page::Spoilers { group: 0, backroom },
                _ => Page::Choices { row, backroom },
            };
            Item::page(part.label(), texture, next, available)
        })
        .collect(),
        Page::Categories { section: Section::Performance, backroom } => [
            Hardware::Engine,
            Hardware::Transmission,
            Hardware::Chassis,
            Hardware::Nitrous,
            Hardware::Tires,
            Hardware::Brakes,
            Hardware::Induction,
        ]
        .into_iter()
        .map(|part| {
            let row = match backroom {
                true => Row::Junkman(part),
                false => Row::Performance(part),
            };
            let enabled = model.selected().is_some_and(|car| car.performance.categories[part as usize].max_level > 0);
            let mut texture = hardware_texture(part, backroom);
            if part == Hardware::Induction && model.selected().is_some_and(|car| !car.performance_details.turbo) {
                texture = match backroom {
                    true => 0x6300_71e4,
                    false => 0x9360_3dfb,
                };
            }
            Item::page(part.label(), texture, Page::Choices { row, backroom }, enabled)
        })
        .collect(),
        Page::Categories { section: Section::Visual, backroom } => visual(model, backroom),
        Page::LightKit => slots::light_kit(model),
        Page::DecalZones { backroom } => decal::zones(model, backroom),
        Page::DecalSlots { zone, backroom } => decal::slots(model, zone, backroom),
        Page::Choices { row, .. } => options(row, model),
        Page::RimBrands { backroom } => rim_brands(model, backroom),
        Page::Rims { brand, radius, .. } => rim_options(model, brand, radius),
        Page::Spoilers { group, .. } => group_options(model, Part::Spoiler, group),
        Page::VinylGroups { backroom } => vinyl_groups(model, backroom),
        Page::Vinyls { group, .. } => group_options(model, Part::Vinyl, group),
        _ => Vec::new(),
    }
}

/// The unlock view of the shop, the entity and the unlock level of `row`'s choice `option` (0 is stock), when the shop
/// reads an unlock table.
pub(super) fn unlock_of(model: &Model, row: Row, option: usize) -> Option<(Cow<'_, UnlockView>, u32, u8)> {
    // All the swatches and list entries can normally share the same unlock table.
    let mut view = Cow::Borrowed(model.unlocks.as_ref()?);
    if let UnlockFilter::Career { backroom } = view.filter
        && backroom != model.backroom
    {
        view.to_mut().filter = UnlockFilter::Career { backroom: model.backroom };
    }
    let car = model.selected()?;
    let (entity, level) = match row {
        Row::Part(part) => {
            let catalog = car.parts.as_ref()?;
            let choice = catalog.choices[part as usize].get(option.checked_sub(1)?)?;
            let level = catalog.upgrade_levels.get(&choice.hash).copied().unwrap_or(0);
            (nfsmw_data::car::shop::visual_entity(part), level)
        }
        Row::Gauge => {
            let catalog = car.parts.as_ref()?;
            let skin = catalog.gauge_skins.iter().filter(|&&skin| skin != 0).nth(option.checked_sub(1)?)?;
            let hash = catalog.gauge_names.get(skin)?.hash;
            (17, *catalog.upgrade_levels.get(&hash)?)
        }
        Row::Decal(zone, _) => (decal::unlock(zone).0, decal_level(model, zone, None, option)?),
        Row::Number(digit) => (43, decal_level(model, 3, Some(digit), option)?),
        Row::Performance(category) => {
            let maximum = car.performance.categories[category as usize].max_level;
            let level = nfsmw_data::car::shop::global_level(category, maximum, u8::try_from(option).ok()?).ok()?;
            (nfsmw_data::car::shop::performance_entity(category), u8::try_from(level).ok()?)
        }
        _ => return None,
    };
    Some((view, entity, level))
}

fn decal_level(model: &Model, zone: usize, digit: Option<usize>, option: usize) -> Option<u8> {
    let choice = crate::garage::menu_rows::available_decals(model, zone, digit).nth(option.checked_sub(1)?)?;
    model.selected()?.parts.as_ref()?.upgrade_levels.get(&choice.hash).copied()
}

/// Whether the list offers `row`'s choice `option`: unique parts once the career is beaten, and in the backroom only what
/// it unlocks (`docs/specs/garage-part-order.md`, "Unlock progress").
fn listed(model: &Model, row: Row, option: usize) -> bool {
    !matches!(row, Row::Part(_))
        || unlock_of(model, row, option).is_none_or(|(view, entity, level)| view.is_listed(entity, level))
}

fn options(row: Row, model: &Model) -> Vec<Item> {
    let (labels, _) = row.options(model);
    let (enabled, mut refused) = (row.enabled(model), crate::garage::menu_slots::blocked_all(model, row));
    let mut result: Vec<_> = labels
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !matches!(row, Row::Performance(_) | Row::Junkman(_)) || *index > 0)
        .filter(|(index, _)| listed(model, row, *index))
        .map(|(index, label)| {
            // A choice the vehicle's own rules refuse with what the cart holds cannot be picked, and says why.
            let blocked = refused.get_mut(index).and_then(Option::take);
            Item {
                label,
                texture: texture(row, model, index),
                enabled: enabled && blocked.is_none(),
                next: None,
                option: Some(index),
                row: Some(row),
                blocked,
            }
        })
        .collect();
    if let Row::Performance(category) = row {
        let unlocked = crate::career::CareerHandle::shared()
            .with_loaded(|career| {
                career.settings.flags.contains(nfsmw_career::settings::Flags::QUICK_RACE_JUNKMAN)
                    || career.career_completed_once()
            })
            .unwrap_or(false);
        if !model.shop
            && unlocked
            && model.selected().is_some_and(|car| !car.hero)
            && Row::Junkman(category).enabled(model)
        {
            result.push(Item {
                label: "Junkman".into(),
                texture: 0xb8c8_c0d4,
                enabled: true,
                next: None,
                option: Some(1),
                row: Some(Row::Junkman(category)),
                blocked: None,
            });
        }
    }
    result
}

pub(super) fn texture(row: Row, model: &Model, index: usize) -> u32 {
    if let Row::Slot(at) = row
        && let Some(options) = crate::garage::options::VehicleOptions::of_draft(model)
        && let Some(slot) = options.slots.get(usize::from(at)).filter(|s| s.group == "light_kit")
    {
        if slot.id == crate::garage::light_kit::COLOR {
            return crate::ui::strip_icon::SWATCH + index as u32;
        }
        if slot.id == crate::garage::light_kit::ENDS && index > 0 {
            return crate::ui::strip_icon::SWATCH + index as u32 - 1;
        }
        return crate::ui::strip_icon::KIT;
    }
    if let Row::Part(part) = row {
        let carbon = index
            .checked_sub(1)
            .and_then(|index| model.selected()?.parts.as_ref()?.choices[part as usize].get(index))
            .is_some_and(|choice| choice.carbon);
        if carbon {
            match (part, model.backroom) {
                (Part::Hood, false) => return 0x6849_5926,
                (Part::Hood, true) => return 0x2478_e136,
                (Part::Roof, false) => return 0xfc61_8215,
                (Part::Roof, true) => return 0xcd6b_4e26,
                (Part::Spoiler, false) => return 0x4d1c_18ba,
                (Part::Spoiler, true) => return 0x611d_142a,
                _ => {}
            }
        }
    }
    match row {
        Row::Part(Part::Body) => 0x028c_24f6,
        Row::Part(Part::Spoiler) => 0xbb03_4ea6,
        Row::Part(Part::Wheels) => 0x0294_d2a3,
        Row::Part(Part::Hood) => 0x028f_7092,
        Row::Part(Part::Roof) => 0x7916_5861,
        Row::Performance(_) | Row::Junkman(_) => 0xb8c8_c0d4,
        Row::Decal(_, _) => decal::CHOICE_ICON,
        Row::Number(_) => 0x697b_4ad4,
        Row::Part(Part::Vinyl) => 0x5577_8e5a,
        Row::Part(Part::WindowTint) => 0x3f23_165c,
        Row::Gauge => 0x028f_88bc,
        _ => 0x3e31_ba56,
    }
}

const RIM_BRANDS: [(&str, u32, u32); 11] = [
    ("5Zigen", 0x352d_08d1, 0xb0da_3de4),
    ("ADR", 0x9136, 0xf224_a729),
    ("BBS", 0x9536, 0xf224_ab29),
    ("Enkei", 0x02b7_7feb, 0x0e38_de9e),
    ("Konig", 0x0324_ac97, 0x0ea6_0b4a),
    ("Lowenhart", 0x48e2_5793, 0xafc6_b9cb),
    ("Racing Hart", 0xdd54_4a02, 0x27eb_d095),
    ("OZ", 0x648, 0x6c2f_a9db),
    ("Volk", 0x1e6a3b, 0x36c5_3e8e),
    ("Roja", 0x1c386b, 0x36c2_d130),
    ("Stock", 0, 0x0f39_90b6),
];

fn rim_brands(model: &Model, backroom: bool) -> Vec<Item> {
    let mut result = Vec::new();
    let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) else { return result };
    let mut brands: Vec<_> = catalog.rim_metadata.values().map(|(brand, _)| *brand).collect();
    brands.sort_unstable();
    brands.dedup();
    result.push(Item::stock(0x0f39_90b6));
    let fixed = !backroom && !model.selected().is_some_and(|car| nfsmw_data::car::mods::is_mod_car(&car.folder));
    for (label, brand, texture) in RIM_BRANDS {
        let available = brands.contains(&brand);
        if brand == 0 || (!fixed && !available) {
            continue;
        }
        let radius = initial_radius(model, brand);
        result.push(Item::page(label, texture, Page::Rims { brand, radius, backroom }, available));
    }
    for brand in
        brands.into_iter().filter(|brand| *brand != 0 && !RIM_BRANDS.iter().any(|(_, known, _)| known == brand))
    {
        let radius = initial_radius(model, brand);
        result.push(Item::page(
            &format!("Rims {brand:08X}"),
            0x0294_d2a3,
            Page::Rims { brand, radius, backroom },
            true,
        ));
    }
    result
}

pub(super) fn radii(model: &Model, brand: u32) -> Vec<u32> {
    let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) else { return Vec::new() };
    let mut radii: Vec<_> =
        catalog.rim_metadata.values().filter(|(candidate, _)| *candidate == brand).map(|(_, radius)| *radius).collect();
    radii.sort_unstable();
    radii.dedup();
    radii
}

fn initial_radius(model: &Model, brand: u32) -> u32 {
    let sizes = radii(model, brand);
    let current = model
        .selected()
        .and_then(|car| car.parts.as_ref())
        .and_then(|catalog| catalog.rim_metadata.get(&model.draft.parts.parts[Part::Wheels as usize]?))
        .map(|(_, radius)| *radius)
        .filter(|radius| sizes.contains(radius));
    current.or_else(|| sizes.first().copied()).unwrap_or(0)
}

fn rim_options(model: &Model, brand: u32, radius: u32) -> Vec<Item> {
    let mut options = options(Row::Part(Part::Wheels), model);
    if brand == 0 {
        options.truncate(1);
        return options;
    }
    let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) else { return Vec::new() };
    options.retain(|item| {
        item.option
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| catalog.choices[Part::Wheels as usize].get(index))
            .and_then(|part| catalog.rim_metadata.get(&part.hash))
            .is_some_and(|entry| *entry == (brand, radius))
    });
    options
}

fn hardware_texture(part: Hardware, backroom: bool) -> u32 {
    let pair = match part {
        Hardware::Engine => (0xc15c_94e6, 0x4f42_4e0f),
        Hardware::Transmission => (0x01a2_9ffa, 0xd142_d3e3),
        Hardware::Chassis => (0x1784_75e7, 0x0019_0eb6),
        Hardware::Nitrous => (0x9701_bde4, 0x6fea_04c8),
        Hardware::Tires => (0x06e8_e477, 0x7373_f1ef),
        Hardware::Brakes => (0xbaa2_3a28, 0x4887_f351),
        Hardware::Induction => (0x06ef_789c, 0x12fe_30a5),
    };
    match backroom {
        true => pair.1,
        false => pair.0,
    }
}

const VINYLS: [(&str, u32); 8] = [
    ("Flames", 0xf814_8554),
    ("Tribal", 0x192d_84da),
    ("Stripes", 0xf735_2706),
    ("Racing Flags", 0x1223_cc89),
    ("National Flags", 0xbc44_bbcb),
    ("Body", 0x694c_a0ca),
    ("Unique", 0x1b3a_8dd3),
    ("Contest", 0x1ba5_08fc),
];

fn vinyl_groups(model: &Model, backroom: bool) -> Vec<Item> {
    let mut result = vec![Item::stock(0x21f3_d114)];
    let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) else { return result };
    let mut groups: Vec<u8> = catalog.choices[Part::Vinyl as usize]
        .iter()
        .map(|choice| catalog.part_groups.get(&choice.hash).copied().unwrap_or(0))
        .collect();
    groups.sort_unstable();
    groups.dedup();
    let custom_car = model.selected().is_some_and(|car| nfsmw_data::car::mods::is_mod_car(&car.folder));
    let fixed = !custom_car && !backroom;
    if fixed {
        for (group, &(label, texture)) in VINYLS.iter().enumerate() {
            let group = group as u8;
            result.push(Item::page(label, texture, Page::Vinyls { group, backroom }, groups.contains(&group)));
        }
    }
    for group in groups.into_iter().filter(|&g| !fixed || usize::from(g) >= VINYLS.len()) {
        let (label, texture) = vinyl_group(group, custom_car);
        result.push(Item::page(label, texture, Page::Vinyls { group, backroom }, true));
    }
    result
}

/// The label and picture of vinyl group `group`. A mod car's vinyls and liveries are all in group 0, which the stock cars use for
/// the flames, so they go under a name of their own.
fn vinyl_group(group: u8, custom_car: bool) -> (&'static str, u32) {
    if custom_car {
        return ("Vinyls & Liveries", 0x5577_8e5a);
    }
    VINYLS.get(group as usize).copied().unwrap_or(("Custom Vinyls", 0x5577_8e5a))
}

fn group_options(model: &Model, category: Part, group: u8) -> Vec<Item> {
    let mut options = options(Row::Part(category), model);
    let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) else { return options };
    options.retain(|item| {
        let Some(index) = item.option.and_then(|index| index.checked_sub(1)) else { return category != Part::Vinyl };
        let Some(choice) = catalog.choices[category as usize].get(index) else { return false };
        let Some(actual) = catalog.part_groups.get(&choice.hash).copied() else { return group == 0 };
        actual == group || (category == Part::Spoiler && actual == 4)
    });
    if category == Part::Vinyl {
        let custom_car = model.selected().is_some_and(|car| nfsmw_data::car::mods::is_mod_car(&car.folder));
        let (_, texture) = vinyl_group(group, custom_car);
        for item in &mut options {
            item.texture = texture;
        }
    }
    options
}

pub(super) fn positions(model: &Model, zone: usize) -> usize {
    let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) else { return 0 };
    let body = model.draft.parts.parts[Part::Body as usize].or(catalog.stock[Part::Body as usize]);
    body.and_then(|body| catalog.decals[zone].body_positions.get(&body)).copied().unwrap_or(0)
}

#[cfg(test)]
#[path = "choices/plate_tests.rs"]
mod plate_tests;
#[cfg(test)]
#[path = "choices/rider_tests.rs"]
mod rider_tests;
#[cfg(test)]
#[path = "choices/slots_tests.rs"]
mod slots_tests;
