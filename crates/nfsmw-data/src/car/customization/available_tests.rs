use super::super::{Choice, ColorChoice};
use super::*;

const KIT: u32 = 10;
const SCOOP: u32 = 20;
const RIMS: u32 = 30;
const RIM_PAINT: u32 = 40;
const DECAL: u32 = 50;
const HOOD: u32 = 60;

fn choice(hash: u32) -> Choice {
    Choice { hash, label: String::new(), language_hash: None, carbon: false }
}

/// A kit with two decal positions on the left door, where the stock body has one.
fn catalog() -> Catalog {
    let mut catalog = Catalog::default();
    for (category, hash) in [
        (Category::Body, KIT),
        (Category::Roof, SCOOP),
        (Category::Wheels, RIMS),
        (Category::RimPaint, RIM_PAINT),
        (Category::Hood, HOOD),
    ] {
        catalog.choices[category as usize].push(choice(hash));
    }
    catalog.paintable_wheels.insert(RIMS);
    let door = &mut catalog.decals[DecalZone::LeftDoor as usize];
    door.choices.push(choice(DECAL));
    door.positions = 1;
    door.body_positions.insert(KIT, 2);
    catalog
}

fn without(category: Category) -> Catalog {
    let mut catalog = catalog();
    catalog.choices[category as usize].clear();
    catalog
}

fn saved() -> Selection {
    let mut saved = Selection { rim_color: Some([1, 2, 3]), ..Default::default() };
    for (category, hash) in [
        (Category::Body, KIT),
        (Category::Roof, SCOOP),
        (Category::Wheels, RIMS),
        (Category::RimPaint, RIM_PAINT),
        (Category::Hood, HOOD),
    ] {
        saved.parts[category as usize] = Some(hash);
    }
    saved.decals[DecalZone::LeftDoor as usize][0] = Some(DECAL);
    saved.decals[DecalZone::LeftDoor as usize][1] = Some(DECAL);
    saved
}

fn fitted(catalog: &Catalog) -> Selection {
    let mut fitted = saved();
    catalog.drop_unavailable(&mut fitted);
    catalog.validate(&fitted).expect("what is left can be fitted");
    fitted
}

#[test]
fn an_installed_selection_is_left_alone() {
    let mut selection = saved();
    assert!(catalog().drop_unavailable(&mut selection).is_empty());
    assert_eq!(selection, saved());
}

#[test]
fn only_the_missing_part_goes_back_to_stock() {
    let mut expected = saved();
    expected.parts[Category::Roof as usize] = None;
    assert_eq!(fitted(&without(Category::Roof)), expected);
}

#[test]
fn a_missing_kit_takes_only_the_decals_that_need_it() {
    let fitted = fitted(&without(Category::Body));
    assert_eq!(fitted.parts[Category::Body as usize], None);
    assert_eq!(fitted.decals[DecalZone::LeftDoor as usize][..2], [Some(DECAL), None]);
    assert_eq!(fitted.parts[Category::Hood as usize], Some(HOOD));
}

#[test]
fn missing_rims_take_their_paint_along() {
    let fitted = fitted(&without(Category::Wheels));
    assert_eq!((fitted.parts[Category::RimPaint as usize], fitted.rim_color), (None, None));
}

#[test]
fn a_missing_colour_part_keeps_the_colour() {
    let mut catalog = catalog();
    let mut selection = saved();
    selection.vinyl_colors[0] = Some([9, 8, 7]);
    selection.vinyl_color_parts[0] = Some(70);
    catalog.drop_unavailable(&mut selection);
    assert_eq!((selection.vinyl_colors[0], selection.vinyl_color_parts[0]), (Some([9, 8, 7]), None));
    catalog.color_palettes[0].push(ColorChoice { hash: 70, rgb: [9, 8, 7], upgrade_level: 0 });
    let mut now = selection.clone();
    selection.vinyl_color_parts[0] = Some(70);
    now.keep_dropped(&selection, &now.clone());
    assert_eq!(now, selection);
}

#[test]
fn saving_with_the_mod_away_brings_everything_back_with_it() {
    for category in [Category::Body, Category::Roof, Category::Wheels] {
        let fitted = fitted(&without(category));
        let mut stored = fitted.clone();
        stored.keep_dropped(&saved(), &fitted);
        assert_eq!(stored, saved(), "{}", category.label());
    }
}

#[test]
fn a_new_choice_replaces_the_missing_one_and_what_hung_on_it() {
    let missing_body = fitted(&without(Category::Body));
    let mut stored = missing_body.clone();
    stored.parts[Category::Body as usize] = Some(11);
    stored.keep_dropped(&saved(), &missing_body);
    assert_eq!(stored.parts[Category::Body as usize], Some(11));
    assert_eq!(stored.decals, missing_body.decals, "the old kit's decals do not move to the new one");

    let missing_rims = fitted(&without(Category::Wheels));
    let mut stored = missing_rims.clone();
    stored.parts[Category::Wheels as usize] = Some(31);
    stored.keep_dropped(&saved(), &missing_rims);
    assert_eq!((stored.parts[Category::RimPaint as usize], stored.rim_color), (None, None));
}

#[test]
fn a_part_taken_off_on_purpose_stays_off() {
    let fitted = fitted(&without(Category::Roof));
    let mut stored = fitted.clone();
    stored.parts[Category::Hood as usize] = None;
    stored.keep_dropped(&saved(), &fitted);
    assert_eq!(stored.parts[Category::Hood as usize], None);
    assert_eq!(stored.parts[Category::Roof as usize], Some(SCOOP));
}
