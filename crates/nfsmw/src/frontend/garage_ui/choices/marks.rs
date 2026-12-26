//! The lock and NEW marker of a category entry (`docs/specs/garage-part-order.md`, "Category marks"): what the original
//! shows beside the focused entry of the section, rim brand, vinyl group and decal location lists.

use super::{Hardware, Item, Model, Page, Part, RIM_BRANDS, Row, Section, decal, unlock_of};
use nfsmw_career::economy::unlocks::{Filter, View};
use nfsmw_data::car::customization::Selection;

/// The marker of a list entry that opens another list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::garage_ui) enum Mark {
    Locked,
    New,
}

/// The unlockable entities only category entries read: a rim brand and a vinyl group have one each, from these on.
const FIRST_RIM_BRAND: u32 = 25;
const FIRST_VINYL_GROUP: u32 = 35;
const RIM_PAINT: u32 = 24;
const NUMBERS: u32 = 43;
const GAUGES: u32 = 17;

/// One lock or NEW badge per choice, independent of the installed and cart marks.
pub(in crate::frontend::garage_ui) fn part(model: &Model, row: Row, option: usize) -> Option<Mark> {
    let (view, entity, level) = unlock_of(model, row, option)?;
    if !view.is_unlocked(entity, level) {
        return Some(Mark::Locked);
    }
    view.is_new(entity, level).then_some(Mark::New)
}

/// The marker of `item`; `None` for an entry that is neither locked nor new, or that is a choice itself.
pub(in crate::frontend::garage_ui) fn mark(item: &Item, model: &Model) -> Option<Mark> {
    let page = item.next?;
    if !item.enabled && matches!(page, Page::Rims { .. } | Page::Vinyls { .. }) {
        return Some(Mark::Locked);
    }
    let mut view = model.unlocks.clone()?;
    if let Filter::Career { .. } = view.filter {
        view.filter = Filter::Career { backroom: model.backroom };
    }
    if locked(page, model, &view) {
        return Some(Mark::Locked);
    }
    let listed = |entity: &u32| *entity != GAUGES || model.lists_gauges(model.backroom);
    entities(page).into_iter().filter(listed).any(|entity| view.has_new(entity)).then_some(Mark::New)
}

/// A decal location is locked by its entity's level; a rim brand and a vinyl group are when none of their parts is
/// unlocked, and the lists above them when all of theirs are.
fn locked(page: Page, model: &Model, view: &View) -> bool {
    match page {
        Page::DecalZones { .. } => (0..6).all(|zone| decal_locked(zone, view)),
        Page::DecalSlots { zone, .. } | Page::Choices { row: Row::Decal(zone, _), .. } => decal_locked(zone, view),
        Page::Rims { brand, .. } if brand != 0 => !any_unlocked(model, Part::Wheels, |catalog, hash| {
            catalog.rim_metadata.get(&hash).is_some_and(|(actual, _)| *actual == brand)
        }),
        Page::RimBrands { .. } => !any_unlocked(model, Part::Wheels, |_, _| true),
        Page::Vinyls { group, .. } => !any_unlocked(model, Part::Vinyl, |catalog, hash| {
            catalog.part_groups.get(&hash).copied().unwrap_or(0) == group
        }),
        Page::VinylGroups { .. } => !any_unlocked(model, Part::Vinyl, |_, _| true),
        _ => false,
    }
}

fn decal_locked(zone: usize, view: &View) -> bool {
    let (entity, level) = decal::unlock(zone);
    !view.is_unlocked(entity, level)
}

/// Whether the shop has unlocked any part of `part` that `belongs`. A car without a catalogue or without such parts counts as open:
/// its entry is then disabled or missing already.
fn any_unlocked(
    model: &Model,
    part: Part,
    belongs: impl Fn(&nfsmw_data::car::customization::Catalog, u32) -> bool,
) -> bool {
    let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) else { return true };
    let mut parts = catalog.choices[part as usize]
        .iter()
        .enumerate()
        .filter(|(_, choice)| belongs(catalog, choice.hash))
        .map(|(index, _)| index + 1)
        .peekable();
    parts.peek().is_none()
        || parts.any(|option| {
            unlock_of(model, Row::Part(part), option)
                .is_none_or(|(view, entity, level)| view.is_unlocked(entity, level))
        })
}

/// Whether the rim brand or vinyl group `item` of `page` holds the installed part and the one in the cart. The cart's entry shows
/// the cart marker only, also when the installed part is in it too.
pub(in crate::frontend::garage_ui) fn fitted(
    page: Page,
    item: &Item,
    model: &Model,
    installed: &Selection,
    cart: &Selection,
) -> (bool, bool) {
    let part = match page {
        Page::RimBrands { .. } => Part::Wheels,
        Page::VinylGroups { .. } => Part::Vinyl,
        _ => return (false, false),
    };
    let at = part as usize;
    let in_cart = installed.parts[at] != cart.parts[at] && holds(item, part, model, cart);
    (!in_cart && holds(item, part, model, installed), in_cart)
}

fn holds(item: &Item, part: Part, model: &Model, parts: &Selection) -> bool {
    let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) else { return false };
    let own = parts.parts[part as usize].filter(|hash| catalog.stock[part as usize] != Some(*hash));
    match item.next {
        Some(Page::Rims { brand, .. }) => {
            own.and_then(|hash| catalog.rim_metadata.get(&hash)).is_some_and(|(actual, _)| *actual == brand)
        }
        Some(Page::Vinyls { group, .. }) => {
            own.is_some_and(|hash| catalog.part_groups.get(&hash).copied().unwrap_or(0) == group)
        }
        _ => own.is_none(),
    }
}

/// The unlockable entities whose new mark an entry shows: its own, or those of every entry behind it.
fn entities(page: Page) -> Vec<u32> {
    match page {
        Page::Categories { section: Section::Parts, .. } => {
            let mut all: Vec<u32> = [Part::Body, Part::Spoiler, Part::Hood, Part::Roof].map(visual).into();
            all.extend(rim_brands());
            all
        }
        Page::Categories { section: Section::Performance, .. } => {
            Hardware::ALL.into_iter().map(nfsmw_data::car::shop::performance_entity).collect()
        }
        Page::Categories { section: Section::Visual, .. } => {
            let mut all = vec![visual(Part::Paint), RIM_PAINT, visual(Part::WindowTint), NUMBERS, GAUGES];
            all.extend(vinyl_groups());
            all.extend(decal_entities());
            all
        }
        Page::RimBrands { .. } => rim_brands().collect(),
        Page::Rims { brand, .. } => RIM_BRANDS
            .iter()
            .position(|(_, known, _)| *known == brand && brand != 0)
            .map(|index| FIRST_RIM_BRAND + index as u32)
            .into_iter()
            .collect(),
        Page::Spoilers { .. } => vec![visual(Part::Spoiler)],
        Page::VinylGroups { .. } => vinyl_groups().collect(),
        Page::Vinyls { group, .. } => vinyl_groups().nth(usize::from(group)).into_iter().collect(),
        Page::DecalZones { .. } => decal_entities().into(),
        Page::DecalSlots { zone, .. } | Page::Choices { row: Row::Decal(zone, _), .. } => vec![decal::unlock(zone).0],
        Page::Paint { color: 0, .. } => vec![visual(Part::Paint)],
        Page::Paint { color: 1, .. } => vec![RIM_PAINT],
        Page::Numbers => vec![NUMBERS],
        Page::Choices { row: Row::Gauge, .. } => vec![GAUGES],
        Page::Choices { row: Row::Part(part), .. } => vec![visual(part)],
        Page::Choices { row: Row::Performance(part) | Row::Junkman(part), .. } => {
            vec![nfsmw_data::car::shop::performance_entity(part)]
        }
        _ => Vec::new(),
    }
}

fn visual(part: Part) -> u32 {
    nfsmw_data::car::shop::visual_entity(part)
}

fn rim_brands() -> impl Iterator<Item = u32> {
    // The table's last entry is the stock rim, which has no entity.
    (0..RIM_BRANDS.len() as u32 - 1).map(|index| FIRST_RIM_BRAND + index)
}

fn vinyl_groups() -> impl Iterator<Item = u32> {
    (0..super::VINYLS.len() as u32).map(|index| FIRST_VINYL_GROUP + index)
}

fn decal_entities() -> [u32; 3] {
    [0, 2, 4].map(|zone| decal::unlock(zone).0)
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
