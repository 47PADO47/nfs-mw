//! Where a page opens, and the sound of a performance part going into the cart.

use super::{Page, Part, choices};
use crate::garage::Model;
use crate::garage::menu_rows::Row;

/// The entry of a page of brands or groups that holds the rims or the vinyl on the car.
pub(super) fn group(entries: &[choices::Item], model: &Model) -> usize {
    let catalog = model.selected().and_then(|car| car.parts.as_ref());
    let wheel = model.draft.parts.parts[Part::Wheels as usize]
        .and_then(|hash| catalog?.rim_metadata.get(&hash))
        .map(|(brand, _)| *brand);
    let vinyl = model.draft.parts.parts[Part::Vinyl as usize].and_then(|hash| catalog?.part_groups.get(&hash)).copied();
    let holds = |item: &choices::Item| match item.next {
        Some(Page::Rims { brand, .. }) => wheel == Some(brand),
        Some(Page::Vinyls { group, .. }) => vinyl == Some(group),
        _ => false,
    };
    entries.iter().position(holds).unwrap_or(0)
}

/// The sound the page plays for the package's `cue`: a performance page has its category's own in place of the add sound.
pub(super) fn cue(page: Page, cue: Option<i32>) -> Option<i32> {
    use nfsmw_data::car::physics::PerformanceCategory::*;
    let Page::Choices { row: Row::Performance(category), .. } = page else { return cue };
    if cue != Some(4) {
        return cue;
    }
    Some(match category {
        Engine => 49,
        Transmission => 53,
        Chassis | Brakes => 50,
        Nitrous => 52,
        Tires => 54,
        Induction => 51,
    })
}
