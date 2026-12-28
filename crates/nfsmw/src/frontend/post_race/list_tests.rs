//! Tests for the results as a list: what the headline says, whose row is marked and the gaps to the player.

use super::list::list_of;
use super::pages::Page;
use crate::settings::SpeedUnits;
use crate::ui::theme::{Headline, MenuList, MenuStyle, MenuValue, ResultLine, Tabs};
use crate::viewer::RaceReport;

fn page(report: &RaceReport, page: Page, shown: usize) -> MenuList {
    list_of(report, page, shown, SpeedUnits::Metric)
}

fn headline(list: &MenuList) -> &Headline {
    match &list.entries[0].value {
        MenuValue::Headline(headline) => headline,
        other => panic!("the first entry is the headline, not {other:?}"),
    }
}

/// The lines under the headline and the column names.
fn lines(list: &MenuList) -> Vec<(&str, &ResultLine)> {
    let line = |entry: &'_ crate::ui::theme::MenuEntry| entry.flags.highlightable;
    list.entries
        .iter()
        .skip(1)
        .filter(|entry| line(entry))
        .filter_map(|entry| match &entry.value {
            MenuValue::Result(result) => Some((entry.label.as_str(), result)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_standings_mark_the_player_and_give_every_other_racer_the_gap_to_them() {
    let report = RaceReport::sample();
    let list = page(&report, Page::Standings, 2);
    assert_eq!((list.style, list.message.as_str()), (MenuStyle::Report, ""), "the standings are about nobody else");
    let lines = lines(&list);
    assert_eq!(lines.len(), report.racers.len());
    let mine: Vec<&str> = lines.iter().filter(|(_, line)| line.mine).map(|(name, _)| *name).collect();
    assert_eq!(mine, [report.racers[0].name.as_str()]);
    let player = report.racers[0].place;
    for (name, line) in lines.into_iter().filter(|(_, line)| !line.mine) {
        let place: u32 = line.lead.parse().unwrap();
        let sign = if place < player { '-' } else { '+' };
        assert!(line.gap.starts_with(sign), "{name} at {place} has the gap {}", line.gap);
    }
}

#[test]
fn the_headline_is_the_place_of_the_racer_the_page_is_about() {
    let report = RaceReport::sample();
    let standings = page(&report, Page::Standings, 1);
    assert_eq!(headline(&standings).figure, report.racers[0].place.to_string(), "the player's");
    let statistics = page(&report, Page::Statistics, 1);
    assert_eq!((headline(&statistics).racer, headline(&statistics).racers.len()), (1, report.racers.len()));
    let head = headline(&statistics);
    assert_eq!((head.figure.as_str(), head.of.as_str()), (report.racers[1].place.to_string().as_str(), "/4"));
    assert_eq!(head.won, report.racers[1].place == 1);
}

#[test]
fn a_racer_who_did_not_finish_has_no_gap() {
    let mut report = RaceReport::sample();
    report.racers[1].time = None;
    let list = page(&report, Page::Standings, 0);
    let name = report.racers[1].name.clone();
    let line = lines(&list).into_iter().find(|(about, _)| *about == name).unwrap().1;
    assert_eq!(line.gap, "");
}

#[test]
fn a_racer_alone_is_not_named_as_one_to_change() {
    let mut report = RaceReport::sample();
    report.racers.truncate(1);
    assert_eq!(Tabs::of(&page(&report, Page::Statistics, 0)), None);
}
