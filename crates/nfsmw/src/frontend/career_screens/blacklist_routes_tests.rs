//! The Blacklist, a rival's page, every row on it and the way back, from each place that opens the Blacklist.

use blackbox_feng::runtime::pad;

use super::playtest::custom_career;
use super::*;
use crate::frontend::career_screens::rep_sheets::playtest::Harness;
use crate::frontend::career_screens::reputation_overview::{SHEETS, Sheet, package};
use crate::input::Action;

/// A beaten rival, the career's own and one still to come: their rows on the list.
const ROWS: [usize; 3] = [0, 7, 12];

fn walk(args: Args, mouse: bool) -> Harness {
    let mut h = custom_career();
    let (overview, pause) = (package(args.pause), args.pause);
    if pause {
        h.screens.set_in_game();
    }
    h.open(screen::SAFE_HOUSE_RIVAL_CHALLENGE, Box::new(ChallengeLogic::new(args)));
    for row in ROWS {
        h.choose(row, mouse);
        assert_eq!(h.screens.top(), Some(overview), "row {row}");
        let title = rank_title(FIRST_RIVAL_STAGE - row as u8);
        assert_eq!(Some(h.list().title), title, "the page is the chosen rival's");
        for (at, sheet) in SHEETS.into_iter().enumerate() {
            h.choose(at, mouse);
            assert_eq!(h.screens.top(), sheet.in_context(pause), "row {row}, {sheet:?}");
            assert!(offers(&h, way_out(sheet)), "row {row}, {sheet:?}");
            leave(&mut h, way_out(sheet));
            assert_eq!(h.screens.top(), Some(overview), "back from {sheet:?}");
            assert_eq!(h.list().selected, at, "back on {sheet:?}");
            assert_eq!(Some(h.list().title), title, "and on the same rival");
        }
        assert!(offers(&h, Action::MenuBack));
        leave(&mut h, Action::MenuBack);
        assert_eq!(h.screens.top(), Some(screen::SAFE_HOUSE_RIVAL_CHALLENGE));
        assert_eq!(h.list().selected, row, "the list is on the rival the page was about");
    }
    h.commands.clear();
    leave(&mut h, Action::MenuBack);
    CareerHandle::shared().clear();
    h
}

fn leave(h: &mut Harness, action: Action) {
    h.press(match action {
        Action::MenuAccept => pad::ACCEPT,
        _ => pad::BACK,
    });
    h.run(0, 60);
}

/// The footer has a hint the mouse can press for `action`.
fn offers(h: &Harness, action: Action) -> bool {
    h.list().hints.iter().any(|hint| hint.action == Some(action))
}

/// What leaves a sheet: Back, and the one button of the original's rival page, Continue.
fn way_out(sheet: Sheet) -> Action {
    match sheet {
        Sheet::Bio => Action::MenuAccept,
        _ => Action::MenuBack,
    }
}

#[test]
#[ignore = "requires the installed rival packages"]
fn installed_custom_view_rival_from_the_safe_house() {
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    for mouse in [false, true] {
        let h = walk(Args { safehouse: true, ..Args::default() }, mouse);
        assert_eq!(h.screens.top(), Some(screen::MAIN_MENU_SUB));
    }
}

#[test]
#[ignore = "requires the installed rival packages"]
fn installed_custom_view_rival_from_the_pause_menu() {
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    for mouse in [false, true] {
        let h = walk(Args { safehouse: true, pause: true, ..Args::default() }, mouse);
        assert_eq!(h.screens.top(), Some(screen::PAUSE_MENU));
    }
}

#[test]
#[ignore = "requires the installed rival packages"]
fn installed_custom_view_rival_from_the_world() {
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    for mouse in [false, true] {
        let h = walk(Args { safehouse: true, pause: true, from_world: true, ..Args::default() }, mouse);
        assert_eq!(h.commands, [Command::Resume], "back to driving, not to a pause menu");
    }
}
