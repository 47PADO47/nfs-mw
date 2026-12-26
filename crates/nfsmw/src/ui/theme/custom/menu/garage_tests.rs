//! Tests for the garage's pages: the rows and their marks, the corner, and that the car is left alone.

use glam::Vec2;

use super::super::look::MenuLook;
use super::super::tests::{ASPECT, built, built_with, colour, list, tab_hints, text_at, texts, theme};
use super::*;
use crate::ui::theme::{CarFact, ElementId, MenuListCell, Tabs};

fn fact(name: &str, value: &str, short: bool) -> CarFact {
    CarFact { name: name.into(), value: value.into(), short }
}

fn card() -> PartCard {
    PartCard {
        name: "Street".into(),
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
    let page = MenuList { title: "Turbo".into(), entries, ..list(MenuStyle::Shop, 1) };
    let hints = Tabs::of(&page).map(tab_hints).unwrap_or_default();
    MenuList { hints, ..page }
}

#[test]
fn a_page_shows_its_rows_the_money_and_what_is_known_of_the_part() {
    let nodes = built(ElementId::Garage, shop(PartMark::Locked, card()));
    let drawn = texts(&nodes);
    let said = ["TURBO", "STOCK", "INSTALLED", "STREET", "NEW", "PRICE", "4,500", "CASH", "1,200", "17\"", "18\""];
    for text in said {
        assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
    }
    assert!(drawn.contains(&"Larger compressor wheel."));
    let price = nodes.iter().filter(|node| node.text.as_deref() == Some("4,500"));
    assert!(price.into_iter().any(|node| node.colour == colour(keys::DANGER)), "more than the cash");
    assert!(!drawn.contains(&"LOCKED"), "the padlock says it");
}

#[test]
fn the_corner_repeats_nothing_of_the_row() {
    let nodes = built(ElementId::Garage, shop(PartMark::None, card()));
    assert_eq!(nodes.iter().filter(|node| node.text.as_deref() == Some("STREET")).count(), 1);
    let other = built(ElementId::Garage, shop(PartMark::None, PartCard { name: "Lancer".into(), ..card() }));
    assert!(texts(&other).contains(&"LANCER"), "the car's name is not in a row");
}

#[test]
fn the_mark_stands_right_behind_the_name() {
    let nodes = built(ElementId::Garage, shop(PartMark::None, card()));
    let x = |text: &str| text_at(&nodes, text).world.w_axis.x;
    assert!(x("STOCK") < x("INSTALLED"));
    let frame = frame_of(&shop(PartMark::None, card()), ASPECT, 1.0);
    assert!(x("INSTALLED") < frame.row_right(false));
}

#[test]
fn the_rows_are_as_wide_as_their_words_and_leave_the_car_alone() {
    let named = |label: &str| MenuList {
        entries: vec![part(label, PartMark::None, false, None)],
        ..shop(PartMark::None, card())
    };
    let right = |page: &MenuList, aspect: f32| frame_of(page, aspect, 1.0).row_right(false);
    let (short, long) = (named("Stock"), named("Carbon fibre street wing"));
    assert!(right(&short, ASPECT) < right(&long, ASPECT));
    let endless = named("A name that goes on and on far past everything that was ever written on a spoiler");
    for aspect in [4.0 / 3.0, ASPECT, 32.0 / 9.0] {
        let frame = frame_of(&endless, aspect, 1.0);
        assert!(frame.row_right(false) < frame.safe().min_x() + 0.45 * frame.safe().w, "at {aspect}");
        assert!(frame.pitch() < MenuFrame::new(aspect, 1.0).pitch(), "smaller rows");
    }
}

#[test]
fn the_pointer_finds_the_tabs_and_the_rows_under_them() {
    let page = shop(PartMark::None, card());
    let frame = frame_of(&page, ASPECT, 1.0);
    let row = tabs::row(&page.hints, &frame).expect("three sizes");
    assert_eq!(row.tabs.len(), 3);
    for tab in &row.tabs {
        let on = Vec2::new(tab.rect.x, tab.rect.y);
        assert_eq!(tabs::tab_at(on, &page.hints, &frame), Some(tabs::FIRST_TAB + tab.index));
        assert!(tab.rect.max_y() < frame.list_top(), "clear of the rows");
    }
    let on_row = Vec2::new(frame.text_left() + 20.0, frame.row_y(1));
    assert_eq!(tabs::tab_at(on_row, &page.hints, &frame), None, "a row is not a tab");
}

#[test]
fn the_cars_name_stands_still_while_the_selection_moves() {
    let cell = MenuListCell::new();
    let (theme, slot) = (theme(&cell), ElementId::Garage);
    let page = |selected, name: &str| {
        let entry = |label: &str| part(label, PartMark::None, false, Some(PartCard { name: name.into(), ..card() }));
        let entries = vec![entry("Parts"), entry("Performance")];
        cell.set(slot.slot(), MenuList { title: "Customize".into(), entries, ..list(MenuStyle::Shop, selected) });
    };
    let alpha = |time, name: &str| {
        let nodes = built_with(&theme, slot, MenuLook::default(), time);
        nodes.iter().rev().find(|node| node.text.as_deref() == Some(name)).expect("the name").colour[3]
    };
    page(0, "Lancer");
    assert!(alpha(10.0, "LANCER") < 20, "it comes in with the page");
    let steps: Vec<_> = (1..=5).map(|step| alpha(10.0 + step as f32 * 0.1, "LANCER")).collect();
    page(1, "Lancer");
    assert_eq!(Some(&alpha(10.6, "LANCER")), steps.last(), "the same car, another row");
    page(1, "Supra");
    assert!(alpha(10.7, "SUPRA") < 20, "another car comes in");
}

#[test]
fn a_refused_part_says_why() {
    let refused = PartCard { refusal: Some("Needs a roll cage.".into()), ..card() };
    let nodes = built(ElementId::Garage, shop(PartMark::None, refused));
    let said = nodes.iter().filter(|node| node.text.as_deref() == Some("Needs a roll cage."));
    assert!(said.into_iter().any(|node| node.colour[..3] == colour(keys::DANGER)[..3]));
}

#[test]
fn an_item_of_the_cart_has_its_price_in_its_row() {
    let row = PartRow { part: true, price: "2,750".into(), mark: PartMark::InCart, ..PartRow::default() };
    let item = MenuEntry { value: MenuValue::Part(row), ..MenuEntry::plain("Hood: Racer", true) };
    let nodes = built(ElementId::Garage, MenuList { entries: vec![item], ..list(MenuStyle::Shop, 0) });
    let x = |text: &str| text_at(&nodes, text).world.w_axis.x;
    assert!(x("HOOD: RACER") < x("2,750"));
}
