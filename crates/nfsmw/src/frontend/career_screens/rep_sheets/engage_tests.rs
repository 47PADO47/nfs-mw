use std::sync::Arc;

use super::*;
use crate::career::{Career, CareerData, CareerHandle};
use crate::frontend::career_screens::rep_sheets::playtest::Harness;
use blackbox_feng::runtime::pad;
use game_install::GameDir;

#[test]
#[ignore = "needs the installed road marker, dialog and career data"]
fn installed_road_event_preview_preserves_the_marker_until_accept() {
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    crate::i18n::start(&dir, None);
    let mut career = Career::new("MARKER", Arc::new(CareerData::load(&dir).unwrap()), &Default::default()).unwrap();
    career.blacklist.enter_bin(15);
    CareerHandle::shared().set(career);
    let mut h = Harness::installed();
    let preview = || Dialog::read(15, "15.2.1", "sprint marker".into()).expect("open sprint");
    let row = preview().row;
    assert_eq!(row.map, 0x07CF_AD97);
    assert_eq!(row.cash, 1500);
    assert!(row.cops);
    assert!(Dialog::read(15, "16.1.0", "prologue".into()).is_none());
    h.screens.set_in_game();
    h.open(PACKAGE, Box::new(preview()));
    assert_eq!(h.node(TRACK).text.as_deref(), Some(race::track_name("15.2.1").as_str()));
    assert_eq!(h.node(MODE).text.as_deref(), Some(game_text(0xB94F_D70E).as_str()));
    assert_eq!(h.node(POLICE).text.as_deref(), Some(game_text(0x61D1_C5A5).as_str()));
    assert_eq!(h.node(CASH).text.as_deref(), Some("1,500"));
    assert_eq!(h.node(BEST).text.as_deref(), Some("0.00"));
    assert_eq!(h.node(LAPS).text.as_deref(), Some("1"));
    assert!(h.commands.is_empty());
    h.press(pad::BACK);
    assert!(matches!(h.commands.as_slice(), [Command::Resume]), "{:?}", h.commands);
    h.open(PACKAGE, Box::new(preview()));
    h.press(pad::ACCEPT);
    assert!(matches!(h.commands.as_slice(), [Command::Resume]), "{:?}", h.commands);
    h.open(PACKAGE, Box::new(preview()));
    h.press(pad::LEFT);
    h.press(pad::ACCEPT);
    assert!(
        matches!(h.commands.as_slice(), [Command::AcceptRaceMarker { zone }] if zone=="sprint marker"),
        "{:?}",
        h.commands
    );
    CareerHandle::shared().clear();
}
