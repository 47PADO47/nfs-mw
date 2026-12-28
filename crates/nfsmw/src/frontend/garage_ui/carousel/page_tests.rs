//! Tests for the garage's pages as lists: how a part stands with the car, what the page says about it, and the filters.

use nfsmw_data::car::customization::Category as Part;

use super::*;
use crate::frontend::garage_ui::GarageUi;
use crate::garage::{Car, Category};
use nfsmw_data::car::customization::{Catalog, Choice};

/// A car with three body kits and a spoiler.
fn model() -> Model {
    let mut parts = Catalog::default();
    let choice = |hash: u32, label: &str| Choice { hash, label: label.into(), language_hash: None, carbon: false };
    parts.choices[Part::Body as usize] = vec![choice(1, "Kit A"), choice(2, "Kit B"), choice(3, "Kit C")];
    parts.choices[Part::Spoiler as usize] = vec![choice(9, "Wing")];
    let car = Car {
        folder: "BMWM3GTR".into(),
        name: "BMW M3 GTR".into(),
        manufacturer: "BMW".into(),
        category: Category::Racing,
        parts: Some(parts.into()),
        ..Car::default()
    };
    let draft = Selection { car: car.folder.clone(), ..Selection::default() };
    Model { cars: vec![car], draft, ..Model::default() }
}

fn kits() -> Page {
    Page::Choices { row: Row::Part(Part::Body), backroom: false }
}

/// The page on `model`, with `state` changed by `change`, and its entry `picked`.
fn list(page: Page, model: &Model, picked: usize, change: impl FnOnce(&mut State)) -> MenuList {
    let handle = GarageUi::new();
    handle.sync(model);
    change(&mut handle.0.lock().unwrap());
    let mut carousel = Carousel::new(handle.clone(), page);
    carousel.picked = picked;
    let state = handle.0.lock().unwrap();
    carousel.list_of(&state, 0)
}

fn row(list: &MenuList, i: usize) -> &PartRow {
    match &list.entries[i].value {
        MenuValue::Part(row) => row,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_part_on_the_car_and_the_one_in_the_cart_are_marked() {
    let list = list(kits(), &model(), 3, |state| state.cart.parts.parts[Part::Body as usize] = Some(2));
    let marks: Vec<PartMark> = (0..4).map(|i| row(&list, i).mark).collect();
    assert_eq!(marks, [PartMark::Installed, PartMark::None, PartMark::InCart, PartMark::None]);
    assert!((0..4).all(|i| row(&list, i).part && list.entries[i].icon.is_none()));
    let cards: Vec<bool> = (0..4).map(|i| row(&list, i).card.is_some()).collect();
    assert_eq!(cards, [false, false, false, true], "only the selected row has the card");
    assert_eq!((list.selected, list.style), (3, MenuStyle::Shop));
    assert_eq!(row(&list, 3).card.as_ref().unwrap().name, list.entries[3].label);
}

#[test]
fn a_page_of_pages_has_pictures_and_no_card_about_a_part() {
    let list = list(Page::Categories { section: Section::Parts, backroom: false }, &model(), 0, |_| {});
    assert!(list.entries.iter().all(|entry| entry.icon.is_some()));
    assert!(!row(&list, 0).part);
    assert_eq!(row(&list, 0).card.as_ref().unwrap().name, "", "nothing to say");
    assert!(!list.has_values(), "the marks stand in the row");
}

#[test]
fn a_locked_part_says_why() {
    let mut model = model();
    model.selection_locked = true;
    model.shop_error = Some("Beat Baron.".into());
    let list = list(kits(), &model, 1, |_| {});
    assert_eq!(row(&list, 1).card.as_ref().unwrap().refusal.as_deref(), Some("Beat Baron."));
}

#[test]
fn spoilers_step_through_their_four_families() {
    let list = list(Page::Spoilers { group: 2, backroom: false }, &model(), 0, |_| {});
    let card = row(&list, 0).card.as_ref().unwrap();
    // The open family is the one of the spoiler on the car, which has none here.
    assert_eq!((card.filters.len(), card.filter), (4, 0));
}
