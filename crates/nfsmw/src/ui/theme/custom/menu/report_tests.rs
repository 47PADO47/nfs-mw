//! Tests for the results page: the figure and its facts, the player's line, the gaps, a checklist and the racers' tabs.

use blackbox_ui::NodeKind;

use super::layout::MenuFrame;
use super::report::{FACT, row_at};
use super::tabs::FIRST_TAB;
use super::tests::{ASPECT, accent, built, list, tab_hints, text_at, texts};
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::{
    Count, ElementId, EntryFlags, Headline, MenuEntry, MenuIcon, MenuList, MenuStyle, MenuValue, ResultLine,
    ResultMark, Tabs, Tally,
};

fn line(about: &str, line: ResultLine) -> MenuEntry {
    MenuEntry { value: MenuValue::Result(line), ..MenuEntry::plain(about, true) }
}

fn page(entries: Vec<MenuEntry>) -> MenuList {
    let headline = Headline {
        figure: "2".into(),
        of: "/4".into(),
        won: false,
        facts: vec![("Time".into(), "1:22.42".into()), ("Top speed".into(), "198 km/h".into())],
        ..Headline::default()
    };
    let first = MenuEntry { value: MenuValue::Headline(headline), ..MenuEntry::plain("", true) };
    MenuList {
        title: "Standings".into(),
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
    page(entries)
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
    let ticked = page(vec![mark("Speeding", ResultMark::Ticked)]);
    let empty = page(vec![mark("Speeding", ResultMark::None)]);
    let nodes = |page: MenuList| built(ElementId::RaceResults, page).len();
    assert!(nodes(ticked) > nodes(empty), "the tick is drawn");
    let both = page(vec![mark("At stake", ResultMark::Ticked), mark("Banked", ResultMark::Banked)]);
    let nodes = built(ElementId::RaceResults, both);
    assert!(text_at(&nodes, "Banked").colour[3] < text_at(&nodes, "At stake").colour[3]);
}

#[test]
fn the_racers_a_page_can_be_about_are_its_tabs() {
    let mut about = page(Vec::new());
    let MenuValue::Headline(headline) = &mut about.entries[0].value else { panic!("the headline") };
    headline.racers = ["You", "Ronnie", "Izzy"].map(String::from).to_vec();
    headline.racer = 1;
    about.hints = tab_hints(Tabs::of(&about).expect("three racers"));
    let nodes = built(ElementId::RaceResults, about.clone());
    let place = text_at(&nodes, "IZZY").world.w_axis;
    let frame = super::garage::frame_of(&about, ASPECT, 1.0);
    let on = glam::Vec2::new(place.x + 4.0, place.y);
    assert_eq!(super::tabs::tab_at(on, &about.hints, &frame), Some(FIRST_TAB + 2));
    assert!(place.y > text_at(&nodes, "STANDINGS").world.w_axis.y, "under the title");
    assert_eq!(Tabs::of(&standings()), None, "the standings are about everybody");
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
    let ticket = MenuList { selected: 3, ..page(entries) };
    let nodes = built(ElementId::RaceResults, ticket.clone());
    let at = |text: &str| text_at(&nodes, text).world.w_axis;
    let (marker, cash, offence) = (at("PAY WITH MARKER"), at("PAY WITH CASH"), at("Speeding"));
    assert!(marker.y == cash.y && marker.x < cash.x && marker.y > offence.y, "under the lines, the marker at the left");
    let hit = |x: f32, y: f32| row_at(glam::Vec2::new(x, y), &ticket, ASPECT, 1.0);
    assert_eq!(hit(marker.x + 4.0, marker.y), Some(2), "its entry's index");
    assert_eq!(hit(cash.x + 4.0, cash.y), Some(3));
    assert_eq!(hit(offence.x + 4.0, offence.y), None, "a line takes no click");
}

#[test]
fn a_page_that_is_counted_out_shows_a_line_once_it_landed_and_the_figure_so_far() {
    let paid = |mine| ResultLine { value: "2,500".into(), mine, ..Default::default() };
    let shown = |secs: f32| {
        let mut tally = Tally::new([false, true]);
        tally.advance(secs);
        let icon = |texture| Some(MenuIcon { texture, uv: [0.0, 0.0, 1.0, 1.0] });
        let mut page = page(vec![
            MenuEntry { icon: icon(0x51), ..line("Duration", paid(false)) },
            MenuEntry { icon: icon(0x52), ..line("Milestone", paid(true)) },
        ]);
        let MenuValue::Headline(headline) = &mut page.entries[0].value else { panic!("the headline") };
        headline.figure = "5,000".into();
        headline.of = String::new();
        headline.count = Some(Count { figure: tally.counted([2_500, 2_500]).to_string(), tally });
        built(ElementId::RaceResults, page)
    };
    let start = shown(0.1);
    assert!(texts(&start).contains(&"0") && !texts(&start).contains(&"Duration"));
    let first = shown(0.5);
    assert!(texts(&first).contains(&"Duration") && !texts(&first).contains(&"Milestone"));
    let end = shown(9.0);
    assert!(["Duration", "Milestone", "5000", "TOP SPEED"].iter().all(|text| texts(&end).contains(text)));
    let picture = |node: &&blackbox_ui::UiNode| matches!(node.kind, NodeKind::Image { texture: 0x51 | 0x52, .. });
    assert_eq!(end.iter().filter(picture).count(), 2, "each with its picture");
}

/// The most a chase can pay for: its two own lines and nine milestones, with a total of seven digits.
#[test]
fn a_full_count_keeps_clear_of_the_facts_and_of_the_footer_even_when_it_is_hit() {
    let line = |i: usize| {
        let icon = MenuIcon { texture: 0x51, uv: [0.0, 0.0, 1.0, 1.0] };
        let paid = ResultLine { value: "125,000".into(), mine: i > 1, ..Default::default() };
        MenuEntry { icon: Some(icon), ..line(&format!("Line {i}"), paid) }
    };
    let shown = |after: f32| {
        let mut tally = Tally::new((0..11).map(|i| i > 1));
        let hit = -tally.total_age();
        assert!(hit < 2.6, "told in time: {hit}");
        tally.advance(hit + after);
        let mut page = page((0..11).map(line).collect());
        let MenuValue::Headline(headline) = &mut page.entries[0].value else { panic!("the headline") };
        (headline.figure, headline.of) = ("1,250,000".into(), String::new());
        headline.facts = vec![("Duration".into(), "12:35.50".into()), ("Cost to state".into(), "1,125,000".into())];
        headline.count = Some(Count { figure: "1,250,000".into(), tally });
        built(ElementId::RaceResults, page)
    };
    let frame = MenuFrame::new(ASPECT, 1.0);
    for after in [0.0, 0.05, 2.0] {
        let nodes = shown(after);
        let place = |text| text_at(&nodes, text).world.w_axis;
        let cost = Label::numeric("1,125,000", FACT).width(frame.sizing());
        assert!(place("1,125,000").x + cost < frame.safe().max_x(), "{after}: {} {cost}", place("1,125,000").x);
        let pitch = place("Line 10").y - place("Line 9").y;
        assert!(pitch > frame.sizing().units(18.0), "readable: {pitch}");
        assert!(place("Line 10").y + pitch < frame.footer_y(), "{} {pitch}", place("Line 10").y);
    }
}
