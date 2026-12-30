//! Native choice labels; diagnostic row names stay outside the original screen bindings.

use super::super::{Page, choices::Item};
use crate::frontend::{ids, logic::Cx};
use crate::garage::{Model, menu_rows::Row};
use crate::ui::Text;
use nfsmw_data::car::customization::Category as Part;

/// The name of `item`, or `None` for a performance package, which its description names (`details::package`).
pub(super) fn label(page: Page, item: &Item, model: &Model) -> Option<String> {
    // Resolve the installed choice at presentation time. A parent page is
    // retained while the player changes the cart on a child page.
    if page == Page::LightKit
        && let Some(Page::Choices { row, .. }) = item.next
        && let Some((_, current)) = crate::garage::menu_slots::describe(model, row, &model.draft)
    {
        return Some(format!("{} - {current}", item.label));
    }
    // The original's package names are the 2005 cars'; a vehicle's own component keeps its name.
    let own = item.row.is_some_and(|row| crate::garage::menu_slots::label(model, row).is_some());
    if matches!(item.row, Some(Row::Performance(_) | Row::Junkman(_))) && !own {
        return None;
    }
    Some(match item.row.zip(item.option) {
        Some((row, option)) => part(model, row, option, &item.label),
        // A vehicle's component slot keeps its own name: the original category's would call an exhaust a spoiler.
        None if component_slot(item.next, model) => item.label.clone(),
        None => category(page, item.next, model).unwrap_or_else(|| item.label.clone()),
    })
}

pub(super) fn refresh(cx: &mut Cx, page: Page, item: &Item, model: &Model) {
    let Some(label) = label(page, item, model) else { return };
    if matches!(page, Page::Vinyls { .. }) && crate::modding::finish_lab() {
        let finish = model.draft.parts.finishes.vinyl.map_or("Auto", |f| f.label());
        cx.text_object(0x7800_8599, finish);
    }
    for hash in [ids::ICON_TITLE, ids::ICON_TITLE_SHADOW] {
        cx.text_object(hash, &label);
    }
}

/// Whether `next` is the page of one of the slots of a vehicle that has components.
fn component_slot(next: Option<Page>, model: &Model) -> bool {
    let Some(Page::Choices {
        row: row @ (Row::Part(_) | Row::Performance(_) | Row::Junkman(_) | Row::Slot(_)), ..
    }) = next
    else {
        return false;
    };
    let row = match row {
        Row::Junkman(category) => Row::Performance(category),
        other => other,
    };
    crate::garage::menu_slots::label(model, row).is_some()
}

fn part(model: &Model, row: Row, option: usize, fallback: &str) -> String {
    let stock = || game(0x60a6_62f5).unwrap_or_else(|| "Stock".into());
    let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) else { return fallback.into() };
    if let Row::Gauge = row {
        let skin = option
            .checked_sub(1)
            .and_then(|at| catalog.gauge_skins.iter().filter(|skin| **skin > 0).nth(at))
            .copied()
            .unwrap_or(0);
        return catalog
            .gauge_names
            .get(&skin)
            .map(|choice| choice.language_hash.and_then(game).unwrap_or_else(|| choice.label.clone()))
            .unwrap_or_else(stock);
    }
    let (hash, choice) = match row {
        Row::Part(part) => {
            let choice = option.checked_sub(1).and_then(|at| catalog.choices[part as usize].get(at));
            (choice.map(|choice| choice.hash).or(catalog.stock[part as usize]), choice)
        }
        Row::Decal(zone, _) => {
            let body = model.draft.parts.parts[Part::Body as usize].or(catalog.stock[Part::Body as usize]);
            let choice = option.checked_sub(1).and_then(|at| {
                catalog.decals[zone]
                    .choices
                    .iter()
                    .filter(|choice| catalog.decals[zone].supports(body, choice.hash))
                    .nth(at)
            });
            (choice.map(|choice| choice.hash), choice)
        }
        _ => return fallback.into(),
    };
    if option == 0 && matches!(row, Row::Part(Part::Vinyl | Part::Wheels) | Row::Decal(_, _)) {
        return stock();
    }
    let native = hash.and_then(|hash| catalog.native_names.get(&hash));
    let language = choice.and_then(|choice| choice.language_hash).or_else(|| native.and_then(|name| name.1));
    if let Some(label) = language.and_then(game) {
        return label;
    }
    if let Some((name, _)) = native {
        if matches!(row, Row::Part(Part::Wheels)) {
            let end = name.char_indices().rev().nth(5).map(|(at, _)| at).unwrap_or(name.len());
            return name[..end].to_owned();
        }
        return name.clone();
    }
    if option == 0 {
        return stock();
    }
    fallback.into()
}

fn category(page: Page, next: Option<Page>, model: &Model) -> Option<String> {
    let next = next?;
    let label = match (page, next) {
        (Page::RimBrands { .. }, _) => return None,
        (Page::VinylGroups { .. }, Page::Vinyls { group, .. }) => {
            *super::super::pages::VINYL_STYLES.get(usize::from(group))?
        }
        (Page::DecalZones { .. }, Page::DecalSlots { zone, .. } | Page::Choices { row: Row::Decal(zone, _), .. }) => {
            *[0x301d_edd3, 0x48e6_ca49, 0x3436_7c86, 0xddf8_0259, 0x8a76_97d6, 0xb1f9_b0c9].get(zone)?
        }
        (Page::DecalSlots { .. }, Page::Choices { row: Row::Decal(_, position), .. }) => 0x7d21_2cfa + position as u32,
        _ => next.title_label(model)?,
    };
    game(label)
}

fn game(hash: u32) -> Option<String> {
    Text::Game(hash).resolve()
}
