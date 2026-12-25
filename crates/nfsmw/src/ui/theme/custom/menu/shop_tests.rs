//! Tests for the garage's pages: the marks, the money, the card about the part, and the filters under the pointer.

use super::super::look::MenuLook;
use super::super::tests::{ASPECT, built, built_with, colour, list, text_at, texts, theme};
use super::*;
use crate::ui::theme::{ElementId, MenuListCell, MenuStyle};

fn fact(name: &str, value: &str, short: bool) -> CarFact {
    CarFact { name: name.into(), value: value.into(), short }
}

fn card() -> PartCard {
    PartCard {
        name: "Street turbo".into(),
        lines: vec!["Larger compressor wheel.".into()],
        ratings: Some([0.6, 0.5, 0.7]),
        installed: Some([0.5, 0.5, 0.5]),
        price: vec![fact("Price", "4,500", true)],
        wallet: vec![fact("Cash", "1,200", false)],
        filters: vec!["17\"".into(), "18\"".into(), "19\"".into()],
        filter: 1,
        ..PartCard::default()
    }
}

fn part(label: &str, mark: PartMark, new: bool, card: Option<PartCard>) -> MenuEntry {
    let row = PartRow { part: true, mark, new, card: card.map(Box::new), ..PartRow::default() };
    MenuEntry { value: MenuValue::Part(row), ..MenuEntry::plain(label, true) }
}

fn shop(mark: PartMark, card: PartCard) -> MenuList {
    let entries = vec![part("Stock", PartMark::Installed, false, None), part("Street", mark, true, Some(card))];
    MenuList { title: "Turbo".into(), entries, ..list(MenuStyle::Shop, 1) }
}

#[test]
fn a_page_shows_its_rows_the_money_and_the_card() {
    let nodes = built(ElementId::Garage, shop(PartMark::Locked, card()));
    let drawn = texts(&nodes);
    for text in ["TURBO", "STOCK", "STREET", "NEW", "STREET TURBO", "LOCKED", "PRICE", "4,500", "CASH", "1,200", "18\""]
    {
        assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
    }
    assert!(drawn.contains(&"Larger compressor wheel."));
    assert_eq!(text_at(&nodes, "4,500").colour, colour(keys::DANGER), "more than the cash");
    assert_eq!(text_at(&nodes, "18\"").colour, colour(keys::ACCENT), "the open filter");
}

#[test]
fn the_cars_name_stands_still_while_the_selection_moves() {
    let cell = MenuListCell::new();
    let (theme, slot) = (theme(&cell), ElementId::Garage);
    let page = |selected, name: &str| {
        let entry = |label: &str| {
            part(label, PartMark::None, false, Some(PartCard { name: name.into(), refusal: None, ..card() }))
        };
        let entries = vec![entry("Parts"), entry("Performance")];
        cell.set(slot.slot(), MenuList { title: "Customize".into(), entries, ..list(MenuStyle::Shop, selected) });
    };
    let alpha = |time, name: &str| text_at(&built_with(&theme, slot, MenuLook::default(), time), name).colour[3];
    page(0, "Lancer");
    assert!(alpha(10.0, "LANCER") < 20, "it comes in with the page");
    let steps: Vec<_> = (1..=5).map(|step| alpha(10.0 + step as f32 * 0.1, "LANCER")).collect();
    page(1, "Lancer");
    assert_eq!(Some(&alpha(10.6, "LANCER")), steps.last(), "the same car, another row");
    page(1, "Supra");
    assert!(alpha(10.7, "SUPRA") < 20, "another car comes in");
}

#[test]
fn a_page_with_nothing_to_say_has_no_card() {
    let nodes = built(ElementId::Garage, shop(PartMark::None, PartCard { name: String::new(), ..card() }));
    let drawn = texts(&nodes);
    assert!(drawn.contains(&"CASH") && !drawn.contains(&"PRICE"), "{drawn:?}");
}

#[test]
fn a_refused_part_says_why() {
    let refused = PartCard { refusal: Some("Needs a roll cage.".into()), ..card() };
    let nodes = built(ElementId::Garage, shop(PartMark::None, refused));
    assert_eq!(text_at(&nodes, "Needs a roll cage.").colour[..3], colour(keys::DANGER)[..3]);
}

#[test]
fn the_pointer_finds_the_filters_and_nothing_beside_them() {
    let list = shop(PartMark::None, card());
    let frame = MenuFrame::new(ASPECT, 1.0);
    let places = filter_places(list_card(&list), &frame);
    for (i, x, width) in places {
        let on = Vec2::new(x + width / 2.0, filter_y(&frame));
        assert_eq!(filter_at(on, &list, ASPECT, 1.0), Some(FIRST_FILTER + i));
    }
    assert_eq!(filter_at(Vec2::new(300.0, filter_y(&frame)), &list, ASPECT, 1.0), None);
    let row = Vec2::new(frame.text_left() + 20.0, frame.row_y(1));
    assert_eq!(filter_at(row, &list, ASPECT, 1.0), None, "a row is not a filter");
}

#[test]
fn filters_that_do_not_fit_leave_the_open_one() {
    let names = ["Rosewood", "Camden Beach", "Downtown Rockport", "Palmont City"].map(String::from);
    let crowded = PartCard { filters: names.to_vec(), filter: 2, ..card() };
    let frame = MenuFrame::new(ASPECT, 1.0);
    let places = filter_places(&crowded, &frame);
    assert_eq!(places.len(), 1);
    let (i, x, width) = places[0];
    assert_eq!(i, 2);
    let on = Vec2::new(x + width / 2.0, filter_y(&frame));
    assert_eq!(filter_at(on, &shop(PartMark::None, crowded), ASPECT, 1.0), Some(FIRST_FILTER + 2));
}

#[test]
fn the_marks_take_their_room_from_the_name() {
    let sizing = MenuFrame::new(ASPECT, 1.0).sizing();
    let room = |mark, new| mark_room(&part("Street", mark, new, None), sizing, 1.0);
    assert_eq!(room(PartMark::None, false), 0.0);
    assert!(room(PartMark::Locked, true) > room(PartMark::Locked, false));
    assert_eq!(mark_room(&MenuEntry::plain("Career", true), sizing, 1.0), 0.0);
}

fn list_card(list: &MenuList) -> &PartCard {
    super::card(list).expect("the selected row has the card")
}

#[test]
fn an_item_of_the_cart_has_its_price_in_its_row() {
    let row = PartRow { part: true, price: "2,750".into(), mark: PartMark::InCart, ..PartRow::default() };
    let item = MenuEntry { value: MenuValue::Part(row), ..MenuEntry::plain("Hood: Racer", true) };
    let nodes = built(ElementId::Garage, MenuList { entries: vec![item], ..list(MenuStyle::Shop, 0) });
    let x = |text: &str| text_at(&nodes, text).world.w_axis.x;
    assert!(x("HOOD: RACER") < x("2,750"));
}
