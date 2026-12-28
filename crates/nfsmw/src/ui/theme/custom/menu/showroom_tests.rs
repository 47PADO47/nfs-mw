//! Tests for the car select: what it says about a car, the bars, which way the name comes in, and where a press lands.

use super::super::tests::{ASPECT, built, colour, list, tab_hints, text_at, texts};
use super::*;
use crate::ui::theme::{CarFact, CarHeat, CarRival, ElementId, MenuEntry, MenuStyle, Tabs};

fn card() -> CarCard {
    CarCard {
        maker: "Porsche".into(),
        place: 3,
        count: 14,
        ratings: Some([0.5, 0.25, 0.75]),
        facts: vec![CarFact { name: "Cost:".into(), value: "120,000".into(), short: true }],
        strikes: Some((1, 3)),
        heat: Some(CarHeat { level: 2, steps: [HeatStep::On; 10] }),
        tabs: vec!["Stock".into(), "Career".into(), "Bonus".into()],
        tab: 1,
        ..CarCard::default()
    }
}

fn showroom(card: CarCard) -> MenuList {
    let entry = MenuEntry { value: MenuValue::Car(Box::new(card)), ..MenuEntry::plain("Carrera GT", true) };
    let page = MenuList { title: "Car select".into(), entries: vec![entry], ..list(MenuStyle::Showroom, 0) };
    let hints = Tabs::of(&page).map(tab_hints).unwrap_or_default();
    MenuList { hints, ..page }
}

#[test]
fn a_car_shows_its_place_its_name_its_facts_and_its_bars() {
    let nodes = built(ElementId::CarLot, showroom(card()));
    let drawn = texts(&nodes);
    let said = ["CAR SELECT", "STOCK", "CAREER", "3", " / 14", "PORSCHE", "CARRERA GT", "COST", "120,000", "x2"];
    for text in said {
        assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
    }
    assert_eq!(text_at(&nodes, "120,000").colour, colour(keys::DANGER), "a price above the cash");
    assert!(!drawn.contains(&"IMPOUNDED"));
}

#[test]
fn a_car_the_police_hold_is_stamped_and_a_locked_one_says_what_opens_it() {
    let held = built(ElementId::CarLot, showroom(CarCard { impounded: true, strikes: None, ..card() }));
    assert!(texts(&held).contains(&"IMPOUNDED"));
    let locked = built(ElementId::CarLot, showroom(CarCard { locked: Some("Beat Webster.".into()), ..card() }));
    let drawn = texts(&locked);
    assert!(drawn.contains(&"LOCKED") && drawn.contains(&"Beat Webster."), "{drawn:?}");
}

#[test]
fn an_empty_list_says_why_and_shows_no_car() {
    let none = CarCard { place: 0, count: 0, ..card() };
    let nodes = built(ElementId::CarLot, MenuList { message: "No cars here.".into(), ..showroom(none) });
    let drawn = texts(&nodes);
    assert!(drawn.contains(&"No cars here.") && !drawn.contains(&"CARRERA GT"), "{drawn:?}");
}

#[test]
fn a_better_car_shows_the_difference_and_the_car_it_is_measured_against() {
    let cells = |ratings: [f32; 3], key: &str| {
        let against = Some(CarRival { name: "Cobalt SS".into(), ratings });
        let list = showroom(CarCard { against, heat: None, strikes: None, facts: Vec::new(), ..card() });
        let nodes = built(ElementId::CarLot, list);
        nodes.iter().filter(|node| node.text.is_none() && node.colour == colour(key)).count()
    };
    assert!(cells([0.2, 0.1, 0.3], keys::SUCCESS) > 0, "the shown car is better");
    assert_eq!(cells([0.9, 0.9, 0.9], keys::SUCCESS), 0, "it is worse");
}

#[test]
fn the_name_comes_from_the_side_the_player_went_also_past_the_end() {
    let at = |place: usize| CarCard { place, count: 14, tab: 1, ..CarCard::default() };
    let from = |place: usize| Some(LISTS + place);
    assert_eq!(way(from(3), &at(4)), 1.0);
    assert_eq!(way(from(4), &at(3)), -1.0);
    assert_eq!(way(from(14), &at(1)), 1.0, "past the end");
    assert_eq!(way(from(1), &at(14)), -1.0, "past the start");
    assert_eq!(way(from(1), &CarCard { count: 2, ..at(2) }), 1.0, "two cars");
    assert_eq!(way(Some(3), &at(4)), 0.0, "from another list");
    assert_eq!(way(None, &at(4)), 0.0);
}

#[test]
fn a_press_lands_on_the_arrows() {
    let frame = MenuFrame::new(ASPECT, 1.0);
    let list = showroom(card());
    let at = |point: Vec2| row_at(point, &list, ASPECT, 1.0);
    assert_eq!(at(arrow(&frame, -1.0)), Some(BEFORE));
    assert_eq!(at(arrow(&frame, 1.0)), Some(AFTER));
    assert_eq!(at(Vec2::ZERO), None, "the car");
    let one = showroom(CarCard { count: 1, tabs: vec!["Lot".into()], ..card() });
    assert_eq!(row_at(arrow(&frame, 1.0), &one, ASPECT, 1.0), None, "one car has no next");
    assert_eq!(Tabs::of(&one), None, "one list is no choice");
}

#[test]
fn showcase_has_the_identity_and_controls_without_a_car_selector() {
    let page = MenuList {
        title: "Golf GTI".into(),
        message: "Volkswagen".into(),
        entries: Vec::new(),
        ..list(MenuStyle::Showcase, 0)
    };
    let nodes = built(ElementId::Garage, page);
    let shown = texts(&nodes);
    assert!(shown.contains(&"VOLKSWAGEN") && shown.contains(&"GOLF GTI"));
    assert!(shown.contains(&"BACK"));
    assert!(!shown.iter().any(|text| text.contains('/') || text.contains("SPEED")));
}
