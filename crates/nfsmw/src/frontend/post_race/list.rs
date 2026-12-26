//! The post-race page as the list a theme draws (`MenuStyle::Report`): the place and the time first, then the rows of
//! the page (`pages.rs`). In the standings the player's own row is marked, and every other racer who finished says how
//! far from the player that was.

use super::pages::{Cell, Page, label, race_time, speed_cell, standings_racers, table};
use super::screen::{label_text, resolve};
use crate::settings::SpeedUnits;
use crate::ui::theme::{DEFAULT_ASPECT, EntryFlags, Headline, MenuEntry, MenuList, MenuStyle, MenuValue, ResultLine};
use crate::viewer::{RaceReport, ReportRacer};

/// The page `page` of `report`, about the racer `shown` (the standings are about the player).
pub(super) fn list_of(report: &RaceReport, page: Page, shown: usize, units: SpeedUnits) -> MenuList {
    let shows = table(report, page, shown, units);
    let about = match page {
        Page::Standings => 0,
        Page::Statistics | Page::Stages => shown,
    };
    let racers = report.racers.iter().filter(|_| shows.filter).map(|racer| racer.name.clone()).collect();
    let headline = Headline { racers, racer: about, ..headline(report, about, units) };
    let mut entries = vec![MenuEntry { value: MenuValue::Headline(headline), ..MenuEntry::plain("", true) }];
    let columns = shows.headers.map(|header| header.map(label_text).unwrap_or_default());
    let has_columns = shows.headers.iter().any(Option::is_some);
    if has_columns {
        let [lead, about, value] = columns;
        entries.push(MenuEntry {
            flags: EntryFlags::TITLE,
            ..entry(about, ResultLine { lead, value, ..Default::default() })
        });
    }
    let own = match page {
        Page::Standings => own_lines(report),
        Page::Statistics | Page::Stages => Vec::new(),
    };
    for (i, cells) in shows.rows.iter().enumerate() {
        let [first, middle, last] = cells.each_ref().map(resolve);
        let (mine, gap) = own.get(i).cloned().unwrap_or_default();
        let (lead, about) = match has_columns {
            true => (first, middle),
            false => (String::new(), first),
        };
        entries.push(entry(about, ResultLine { lead, value: last, gap, mine, ..Default::default() }));
    }
    MenuList {
        title: label_text(shows.title),
        message: String::new(),
        entries,
        selected: 0,
        first: 0,
        hints: Vec::new(),
        style: MenuStyle::Report,
        nudge: None,
        scroll: 0.0,
        aspect: DEFAULT_ASPECT,
    }
}

fn entry(about: String, line: ResultLine) -> MenuEntry {
    MenuEntry { value: MenuValue::Result(line), ..MenuEntry::plain(about, true) }
}

/// The racer's place among all of them, with the time (or the speed, in a speed trap race) and the top speed.
fn headline(report: &RaceReport, about: usize, units: SpeedUnits) -> Headline {
    let Some(racer) = report.racers.get(about) else { return Headline::default() };
    let standings = table(report, Page::Standings, 0, units);
    let row = standings_racers(report).iter().position(|other| std::ptr::eq(*other, racer));
    let last = row.and_then(|row| standings.rows.get(row)).map(|[_, _, last]| resolve(last));
    let named = standings.headers[2].map(label_text).unwrap_or_default();
    let top: Cell = speed_cell(racer.stats.top_speed, units);
    let facts = [(named, last.unwrap_or_default()), (label_text(label::TOP_SPEED), resolve(&top))];
    Headline {
        figure: racer.place.to_string(),
        of: format!("/{}", report.racers.len()),
        won: racer.place == 1,
        facts: facts.into_iter().filter(|(_, value)| !value.is_empty()).collect(),
        ..Headline::default()
    }
}

/// For each line of the standings, whether it is the player's and how far that racer finished from the player.
fn own_lines(report: &RaceReport) -> Vec<(bool, String)> {
    let Some(player) = report.racers.first() else { return Vec::new() };
    let line = |racer: &ReportRacer| {
        if std::ptr::eq(racer, player) {
            return (true, String::new());
        }
        (false, player.time.zip(racer.time).map(|(mine, theirs)| gap(theirs - mine)).unwrap_or_default())
    };
    standings_racers(report).into_iter().map(line).collect()
}

/// A difference in time with its sign: "+1.92" for a racer who came in later.
fn gap(secs: f32) -> String {
    let sign = match secs < 0.0 {
        true => '-',
        false => '+',
    };
    format!("{sign}{}", race_time(secs.abs()))
}
