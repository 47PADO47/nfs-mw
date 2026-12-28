//! Tests for the row of tabs: where they stand, what a press finds, and the keys at their ends.

use super::super::list::{count_labels, count_right};
use super::super::tests::{ASPECT, tab_hints};
use super::*;
use crate::ui::theme::Tabs;

fn hints(names: &[&str], open: usize, stops: bool) -> Vec<MenuHint> {
    tab_hints(Tabs { names: names.iter().map(|name| (*name).to_owned()).collect(), open, stops })
}

#[test]
fn tabs_that_fit_all_show_between_their_keys() {
    let frame = MenuFrame::new(ASPECT, 1.0);
    let row = row(&hints(&["Stock", "Street", "Pro"], 1, false), &frame).unwrap();
    assert_eq!((row.tabs.len(), row.open, row.count), (3, 1, 3));
    assert!(row.keys[0].0.rect.max_x() <= row.tabs[0].rect.min_x());
    assert!(row.tabs.windows(2).all(|pair| pair[0].rect.max_x() <= pair[1].rect.min_x()));
    assert!(row.keys[1].0.rect.min_x() >= row.tabs[2].rect.max_x());
    assert!((row.keys[0].0.rect.min_x() - frame.text_left()).abs() < 4.0, "in line with the title");
}

#[test]
fn a_crowded_row_keeps_the_open_tab_and_its_neighbours() {
    let names = ["Rosewood", "Camden Beach", "Downtown Rockport", "Palmont City", "Silverton", "Fortuna"];
    let frame = MenuFrame::new(ASPECT, 1.0);
    let last_key = |open| {
        let row = row(&hints(&names, open, true), &frame).unwrap();
        assert!(row.tabs.len() < names.len() && row.tabs.iter().any(|tab| tab.index == open), "{open}");
        assert!(row.keys[1].0.rect.max_x() <= frame.tabs_right() + 1e-3);
        row.keys[1].0.rect.x
    };
    let ends: Vec<_> = (0..names.len()).map(last_key).collect();
    assert!(ends.iter().all(|x| (x - ends[0]).abs() < 1e-3), "the key stays under the pointer: {ends:?}");
}

#[test]
fn the_count_of_the_list_stands_clear_of_the_tabs() {
    let long = ["All of the regions", "Downtown Rockport", "Camden Beach and the harbour", "Palmont"];
    let crowd: Vec<_> = (0..14).map(|i| format!("Tab {i}")).collect();
    let crowd: Vec<_> = crowd.iter().map(String::as_str).collect();
    let rows: [&[&str]; 4] = [&["A", "B"], &["Stock", "Street", "Pro"], &long, &crowd];
    let caps = [Prompt::Icon(crate::ui::input_icons::Glyph::Rt), Prompt::Key("Page Down".into())];
    for (text_size, names, cap) in every(&rows, &caps) {
        let page = MenuFrame::new(ASPECT, text_size);
        let garage = page.compact(120.0, true);
        for (open, frame) in (0..names.len()).flat_map(|open| [(open, page), (open, garage)]) {
            let mut hints = hints(names, open, true);
            hints.last_mut().unwrap().keys = vec![cap.clone()];
            let row = row(&hints, &frame).unwrap();
            let [at, total] = count_labels(240, 240);
            let count = at.width(frame.sizing()) + total.width(frame.sizing());
            let (end, right) = (row.keys[1].0.rect.max_x(), count_right(&hints, 240, &frame, false));
            assert!(end + 4.0 <= right - count, "{names:?} {open} {cap:?} at text size {text_size}");
            assert!(right <= frame.safe().max_x(), "{names:?} {open} {cap:?} at text size {text_size}");
            assert!(row.keys[1].0.rect.min_x() >= row.tabs[row.tabs.len() - 1].rect.max_x() - 1e-3);
        }
    }
}

/// Every text size the player can set with each of `rows` and each of `caps`.
fn every<'a>(rows: &'a [&'a [&'a str]], caps: &'a [Prompt]) -> impl Iterator<Item = (f32, &'a [&'a str], &'a Prompt)> {
    let sizes = [0.8, 1.0, 1.3];
    sizes.into_iter().flat_map(move |s| rows.iter().flat_map(move |row| caps.iter().map(move |cap| (s, *row, cap))))
}

#[test]
fn a_key_presses_its_action_until_there_is_nothing_further() {
    let frame = MenuFrame::new(ASPECT, 1.0);
    let pressed = |open, stops, end: usize| {
        let hints = hints(&["Stock", "Street", "Pro"], open, stops);
        let key = &row(&hints, &frame).unwrap().keys[end].0;
        key_at(Vec2::new(key.rect.x, key.rect.y), &hints, &frame)
    };
    assert_eq!(pressed(1, true, 0), Some(Action::MenuTriggerLeft));
    assert_eq!(pressed(1, true, 1), Some(Action::MenuTriggerRight));
    assert_eq!(pressed(0, true, 0), None, "the first one");
    assert_eq!(pressed(2, true, 1), None, "the last one");
    assert_eq!(pressed(2, false, 1), Some(Action::MenuTriggerRight), "these go round");
}

#[test]
fn a_page_without_tabs_has_no_row() {
    assert_eq!(row(&super::super::tests::hints(), &MenuFrame::new(ASPECT, 1.0)), None);
}

#[test]
fn the_pressed_key_is_on_the_side_the_player_went() {
    assert_eq!(way(Some(0), 1, 4), 1.0);
    assert_eq!(way(Some(2), 1, 4), -1.0);
    assert_eq!(way(Some(3), 0, 4), 1.0, "round past the last");
    assert_eq!(way(None, 0, 4), 0.0);
}
