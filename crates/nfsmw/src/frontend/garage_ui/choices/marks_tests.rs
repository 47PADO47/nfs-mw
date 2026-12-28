//! Which category entries carry a lock or NEW marker (`docs/specs/garage-part-order.md`, "Category marks").

use super::super::items;
use super::*;
use nfsmw_career::economy::unlocks::enter_bin;
use nfsmw_career::settings::CareerSettings;
use nfsmw_data::car::customization::{Catalog, Choice};

const RIMS: u32 = 13;

fn choice(hash: u32) -> Choice {
    Choice { hash, label: format!("Part {hash}"), language_hash: None, carbon: false }
}

fn model(awards: &[(u32, i8)]) -> Model {
    let mut catalog = Catalog::default();
    for (hash, brand, level) in [(100, 0x352d_08d1, 1), (101, 0x9136, 4)] {
        catalog.choices[Part::Wheels as usize].push(choice(hash));
        catalog.rim_metadata.insert(hash, (brand, 18));
        catalog.upgrade_levels.insert(hash, level);
    }
    let mut settings = CareerSettings::new_career();
    enter_bin(&mut settings, awards.iter().copied());
    let car = crate::garage::Car { folder: "SAMPLE".into(), parts: Some(catalog.into()), ..Default::default() };
    let draft = crate::garage::Selection { car: car.folder.clone(), ..Default::default() };
    Model {
        cars: vec![car],
        draft,
        shop: true,
        unlocks: Some(View::new(&settings, Filter::Career { backroom: false }, false)),
        ..Model::default()
    }
}

fn marks(page: Page, model: &Model) -> Vec<(String, Option<Mark>)> {
    items(page, model).into_iter().map(|item| (item.label.clone(), mark(&item, model))).collect()
}

fn mark_of(page: Page, label: &str, model: &Model) -> Option<Mark> {
    marks(page, model).into_iter().find(|(name, _)| name == label).unwrap_or_else(|| panic!("{label} is not listed")).1
}

#[test]
fn a_bin_award_marks_its_category_and_the_section_above_it_as_new() {
    let model = model(&[(8, 1)]);
    let performance = Page::Categories { section: Section::Performance, backroom: false };
    assert_eq!(mark_of(performance, "Engine", &model), Some(Mark::New));
    assert_eq!(mark_of(performance, "Brakes", &model), None);
    let engine = Item::page("Performance", 0, performance, true);
    assert_eq!(mark(&engine, &model), Some(Mark::New));
    let parts = Item::page("Parts", 0, Page::Categories { section: Section::Parts, backroom: false }, true);
    assert_eq!(mark(&parts, &model), None);
}

#[test]
fn decal_locations_unlock_at_levels_of_their_own() {
    let zones = Page::DecalZones { backroom: false };
    let visual = Page::Categories { section: Section::Visual, backroom: false };
    let none = model(&[]);
    assert!(marks(zones, &none).iter().all(|(_, mark)| *mark == Some(Mark::Locked)));
    assert_eq!(mark_of(visual, "Decals", &none), Some(Mark::Locked));
    let windows = model(&[(44, 1), (46, 1), (48, 2)]);
    let found: Vec<_> = marks(zones, &windows).into_iter().map(|(_, mark)| mark).collect();
    let (new, locked) = (Some(Mark::New), Some(Mark::Locked));
    assert_eq!(found, [new, new, locked, locked, locked, locked]);
    assert_eq!(mark_of(visual, "Decals", &windows), new);
}

#[test]
fn a_rim_brand_is_locked_until_one_of_its_rims_is_not() {
    let brands = Page::RimBrands { backroom: false };
    let model = model(&[(RIMS, 1)]);
    assert_eq!(mark_of(brands, "Stock", &model), None);
    assert_eq!(mark_of(brands, "5Zigen", &model), None);
    assert_eq!(mark_of(brands, "ADR", &model), Some(Mark::Locked));
}

#[test]
fn a_garage_without_an_unlock_table_marks_nothing() {
    let mut model = model(&[(8, 1)]);
    model.unlocks = None;
    assert!(marks(Page::DecalZones { backroom: false }, &model).iter().all(|(_, mark)| mark.is_none()));
}

#[test]
fn the_brand_of_the_fitted_rim_and_the_brand_in_the_cart_carry_their_markers() {
    let page = Page::RimBrands { backroom: false };
    let model = model(&[]);
    let with = |rim: Option<u32>| {
        let mut parts = Selection::default();
        parts.parts[Part::Wheels as usize] = rim;
        parts
    };
    let markers = |installed: Option<u32>, cart: Option<u32>| -> Vec<(bool, bool)> {
        items(page, &model).iter().map(|item| fitted(page, item, &model, &with(installed), &with(cart))).collect()
    };
    // Only the first three entries (Stock, 5Zigen, ADR) have choices for this car.
    let markers = |a, b| {
        let all = markers(a, b);
        assert!(all[3..].iter().all(|&m| m == (false, false)));
        [all[0], all[1], all[2]]
    };
    let (none, installed, cart) = ((false, false), (true, false), (false, true));
    assert_eq!(markers(None, None), [installed, none, none]);
    assert_eq!(markers(Some(100), Some(100)), [none, installed, none]);
    assert_eq!(markers(Some(100), Some(101)), [none, installed, cart]);
    assert_eq!(markers(Some(100), None), [cart, installed, none]);
}

#[test]
fn a_hud_with_gauges_of_its_own_leaves_the_custom_gauges_out_with_their_marker() {
    let mut model = model(&[(GAUGES, 1)]);
    let entry = |model: &Model| {
        let visual = Page::Categories { section: Section::Visual, backroom: false };
        let above = mark(&Item::page("Visual", 0, visual, true), model);
        (marks(visual, model).iter().filter(|(name, _)| name == "Custom Gauges").count(), above)
    };
    assert_eq!(entry(&model), (1, Some(Mark::New)));
    model.gauges_hidden = true;
    assert_eq!(entry(&model), (0, None), "nothing points at what is not listed");
    model.shop_marker_counts[crate::garage::GAUGE_MARKERS] = 1;
    assert_eq!(entry(&model), (0, None), "the shop takes no markers");
    let backroom = Page::Categories { section: Section::Visual, backroom: true };
    let listed = |model: &Model| items(backroom, model).iter().any(|item| item.label == "Custom Gauges");
    assert!(listed(&model), "a marker can be spent");
    model.shop_marker_counts[crate::garage::GAUGE_MARKERS] = 0;
    assert!(!listed(&model));
}

#[test]
fn gauge_new_uses_the_installed_skin_index_instead_of_the_menu_position() {
    let mut model = model(&[(GAUGES, 2)]);
    let catalog = model.cars[0].parts.as_mut().unwrap();
    catalog.gauge_skins = vec![0, 3, 5];
    catalog.gauge_names.insert(5, choice(222));
    catalog.upgrade_levels.insert(222, 2);
    assert!(unlock_of(&model, Row::Gauge, 0).is_none());
    assert_eq!(part(&model, Row::Gauge, 2), Some(Mark::New));
}

#[test]
fn empty_stock_groups_stay_locked_and_extra_vinyl_groups_survive() {
    let mut model = model(&[(RIMS, 1)]);
    let catalog = model.cars[0].parts.as_mut().unwrap();
    catalog.choices[Part::Vinyl as usize] = vec![choice(111), choice(112)];
    catalog.part_groups.extend([(111, 5), (112, 8)]);
    let rims = items(Page::RimBrands { backroom: false }, &model);
    assert_eq!(rims.len(), 11);
    assert!(rims[3..].iter().all(|item| !item.enabled && mark(item, &model) == Some(Mark::Locked)));
    let groups = items(Page::VinylGroups { backroom: false }, &model);
    assert_eq!(groups.len(), 10);
    for (i, item) in groups.iter().enumerate() {
        let available = matches!(i, 0 | 6 | 9);
        assert_eq!(item.enabled, available);
        assert_eq!(mark(item, &model) == Some(Mark::Locked), !available);
    }
    model.shop = false;
    assert_eq!(items(Page::VinylGroups { backroom: true }, &model).len(), 3);
}
