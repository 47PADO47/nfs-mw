use std::sync::Arc;

use nfsmw_career::blacklist::BinDef;
use nfsmw_career::settings::NewCareer;

use super::*;
use crate::career::CareerData;

fn bin(number: u8) -> BinDef {
    BinDef {
        number,
        races: Vec::new(),
        races_needed: 0,
        challenges_needed: 0,
        bounty_needed: 0,
        rival_events: Vec::new(),
    }
}

/// A new career with two pursuits behind it.
pub(crate) fn career() -> Career {
    let data = CareerData {
        bins: (1..=15).map(bin).collect(),
        milestones: Vec::new(),
        traps: Vec::new(),
        cars: Vec::new(),
        heat: Default::default(),
        ranks: Default::default(),
        gameplay: Default::default(),
        shop_awards: Vec::new(),
    };
    let mut career = Career::new("Rick", Arc::new(data), &NewCareer::default()).unwrap();
    for (entry, bounty) in career.history.top.iter_mut().zip([50_000, 20_000]) {
        *entry = PursuitEntry { ticks: 4000 * 90, bounty, cops_destroyed: 7, spikes_dodged: 3, ..*entry };
    }
    career
}

pub(crate) fn card(list: &MenuList, row: usize) -> Option<&PartCard> {
    match &list.entries[row].value {
        MenuValue::Part(row) => row.card.as_deref(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn every_page_is_read_beside_its_row() {
    let career = career();
    let rows = [8, 0, 8, 9, 2, 10];
    for (at, count) in rows.into_iter().enumerate() {
        let list = main(&career, at);
        assert_eq!((list.entries.len(), list.selected), (6, at));
        let icons: Vec<u32> = list.entries.iter().filter_map(|entry| entry.icon).map(|icon| icon.texture).collect();
        assert!(icons.len() == 6 && icons.iter().all(|icon| *icon != key("entry")), "each page has an icon of its own");
        let shown = card(&list, at).expect("the selected page has a sheet");
        assert_eq!(shown.table.rows.len(), count, "page {at}");
        assert_eq!((0..6).filter(|&row| card(&list, row).is_some()).count(), 1);
    }
}

#[test]
fn a_pursuit_is_listed_with_its_figures() {
    let career = career();
    let list = top_pursuits(&career, 1);
    assert_eq!((list.entries.len(), list.selected), (2, 1));
    let shown = card(&list, 1).unwrap();
    assert_eq!(shown.price[0].value, "20,000");
    let figures: Vec<&str> = shown.table.rows.iter().map(|row| row.cells[2].as_str()).collect();
    assert_eq!(figures, ["0", "0", "7", "0", "3", "0", "0", "0"]);
}

#[test]
fn a_list_with_nothing_in_it_says_so_in_a_row_that_cannot_be_chosen() {
    let mut career = career();
    career.history.top = Default::default();
    for list in [vehicles(&career, 3), top_pursuits(&career, 3)] {
        assert_eq!((list.entries.len(), list.selected), (1, 0));
        assert!(!list.entries[0].enabled);
    }
}

#[test]
fn the_board_of_a_ranking_has_everybody_and_marks_the_player() {
    let career = career();
    for lifetime in [false, true] {
        let list = rankings(&career, 9, lifetime);
        assert_eq!(list.entries.len(), 10);
        let shown = card(&list, 9).unwrap();
        assert_eq!((shown.filters.len(), shown.filter), (2, usize::from(lifetime)));
        // Without a pursuit the player is after the fifteen.
        assert_eq!(shown.table.rows.len(), 16);
        let mine: Vec<&TableRow> = shown.table.rows.iter().filter(|row| row.mine).collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].cells[0], "--  Rick");
    }
}

#[test]
fn the_marks_of_the_typewriter_pages_are_left_out() {
    assert_eq!(bare("> VEHICLE DATABASE"), "VEHICLE DATABASE");
    assert_eq!(bare("< CONFIRMED TO DRIVE >"), "CONFIRMED TO DRIVE");
}
