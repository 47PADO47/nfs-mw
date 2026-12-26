//! Tests for the row of tabs: where they stand, what a press finds, and the keys at their ends.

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
