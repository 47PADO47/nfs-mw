//! Tests for the results page: the figure and its facts, the player's line, the gaps, a checklist and the arrows beside
//! the racer's name.

use super::layout::MenuFrame;
use super::report::row_at;
use super::tests::{ASPECT, accent, built, list, text_at, texts};
use crate::ui::theme::{
    ElementId, EntryFlags, Headline, MenuEntry, MenuList, MenuStyle, MenuValue, ResultLine, ResultMark,
};

fn line(about: &str, line: ResultLine) -> MenuEntry {
    MenuEntry { value: MenuValue::Result(line), ..MenuEntry::plain(about, true) }
}

fn page(entries: Vec<MenuEntry>, name: &str) -> MenuList {
    let headline = Headline {
        figure: "2".into(),
        of: "/4".into(),
        won: false,
        facts: vec![("Time".into(), "1:22.42".into()), ("Top speed".into(), "198 km/h".into())],
    };
    let first = MenuEntry { value: MenuValue::Headline(headline), ..MenuEntry::plain("", true) };
    MenuList {
        title: "Standings".into(),
        message: name.into(),
        entries: std::iter::once(first).chain(entries).collect(),
        ..list(MenuStyle::Report, 0)
    }
}

fn standings() -> MenuList {
    let names = ResultLine { lead: "Position".into(), value: "Time".into(), ..Default::default() };
    let racer = |lead: &str, value: &str, gap: &str, mine: bool| ResultLine {
        lead: lead.into(),
        value: value.into(),
        gap: gap.into(),
        mine,
        mark: ResultMark::None,
    };
    let entries = vec![
        MenuEntry { flags: EntryFlags::TITLE, ..line("Name", names) },
        line("Ronnie", racer("1", "1:20.50", "-1.92", false)),
        line("Player", racer("2", "1:22.40", "", true)),
        line("Izzy", racer("3", "1:25.10", "+2.70", false)),
    ];
    page(entries, "")
}

#[test]
fn the_page_shows_the_place_the_facts_and_a_line_for_every_racer() {
    let nodes = built(ElementId::RaceResults, standings());
    let drawn = texts(&nodes);
    for text in ["STANDINGS", "2", "/4", "TIME", "1:22.42", "TOP SPEED", "NAME", "Ronnie", "1:20.50", "-1.92", "+2.70"]
    {
        assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
    }
}

#[test]
fn the_players_place_is_in_the_accent_and_the_lines_go_down() {
    let nodes = built(ElementId::RaceResults, standings());
    let places: Vec<_> = nodes.iter().filter(|node| node.text.as_deref() == Some("2")).collect();
    assert!(places.iter().any(|node| node.colour == accent()), "the player's own place");
    let y = |text: &str| text_at(&nodes, text).world.w_axis.y;
    assert!(y("Ronnie") < y("Player") && y("Player") < y("Izzy"));
    assert_eq!(y("Izzy"), y("+2.70"), "a gap is on its racer's line");
    let x = |text: &str| text_at(&nodes, text).world.w_axis.x;
    assert!(x("1:25.10") < x("+2.70"), "the gaps come after the times");
}

#[test]
fn a_checklist_draws_a_mark_for_each_line_and_dims_a_banked_one() {
    let mark = |about: &str, mark| line(about, ResultLine { mark, ..Default::default() });
    let ticked = page(vec![mark("Speeding", ResultMark::Ticked)], "");
    let empty = page(vec![mark("Speeding", ResultMark::None)], "");
    let nodes = |page: MenuList| built(ElementId::RaceResults, page).len();
    assert!(nodes(ticked) > nodes(empty), "the tick is drawn");
    let both = page(vec![mark("At stake", ResultMark::Ticked), mark("Banked", ResultMark::Banked)], "");
    let nodes = built(ElementId::RaceResults, both);
    assert!(text_at(&nodes, "Banked").colour[3] < text_at(&nodes, "At stake").colour[3]);
}

#[test]
fn the_arrows_beside_the_name_go_to_the_racer_before_and_after() {
    let named = page(Vec::new(), "Ronnie");
    let nodes = built(ElementId::RaceResults, named.clone());
    let name = text_at(&nodes, "RONNIE").world.w_axis;
    let frame = MenuFrame::new(ASPECT, 1.0);
    let hit = |list: &MenuList| {
        let across = |x: f32| row_at(glam::Vec2::new(x, frame.title_y()), list, ASPECT, 1.0);
        let steps = (0..300).map(|x| name.x - 150.0 + x as f32);
        steps.filter_map(across).collect::<Vec<_>>()
    };
    let hits = hit(&named);
    assert!(hits.contains(&0) && hits.contains(&1), "both arrows take a click");
    assert!(hits.is_sorted(), "the one before is on the left");
    assert!(hit(&standings()).is_empty(), "the standings are about nobody to change");
}

#[test]
fn a_ticket_ends_in_its_two_payments_side_by_side_and_a_click_finds_them() {
    let pay = |label: &str, text: &str, enabled| MenuEntry {
        value: MenuValue::Choice { text: text.into(), arrows: false },
        ..MenuEntry::plain(label, enabled)
    };
    let fine = ResultLine { value: "750".into(), ..Default::default() };
    let entries =
        vec![line("Speeding", fine), pay("Pay with marker", "2 left", true), pay("Pay with cash", "750", true)];
    let ticket = MenuList { selected: 3, ..page(entries, "") };
    let nodes = built(ElementId::RaceResults, ticket.clone());
    let at = |text: &str| text_at(&nodes, text).world.w_axis;
    let (marker, cash, offence) = (at("PAY WITH MARKER"), at("PAY WITH CASH"), at("Speeding"));
    assert!(marker.y == cash.y && marker.x < cash.x && marker.y > offence.y, "under the lines, the marker at the left");
    let hit = |x: f32, y: f32| row_at(glam::Vec2::new(x, y), &ticket, ASPECT, 1.0);
    assert_eq!(hit(marker.x + 4.0, marker.y), Some(2), "its entry's index");
    assert_eq!(hit(cash.x + 4.0, cash.y), Some(3));
    assert_eq!(hit(offence.x + 4.0, offence.y), None, "a line takes no click");
}
