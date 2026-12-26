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
    let preview = || Dialog::read(15, "15.2.1", "sprint marker".into(), true).expect("open sprint");
    let row = preview().row;
    assert_eq!(row.map, 0x07CF_AD97);
    assert_eq!(row.cash, 1500);
    assert!(row.cops);
    assert_eq!(Dialog::read(15, "16.1.0", "unlisted marker".into(), true).err().as_deref(), Some("unlisted marker"));
    assert_eq!(Dialog::read(15, "15.2.1", "missing package".into(), false).err().as_deref(), Some("missing package"));
    assert!(h.screens.has_package(PACKAGE));
    h.screens.set_in_game();
    h.open_held(PACKAGE, preview(), pad::ACCEPT);
    assert!(h.commands.is_empty(), "holding Interact must not answer the page");
    h.run(0, 2);
    assert_eq!(h.node(TRACK).text.as_deref(), Some(race::track_name("15.2.1").as_str()));
    assert_eq!(h.node(MODE).text.as_deref(), Some(game_text(0xB94F_D70E).as_str()));
    assert_eq!(h.node(POLICE).text.as_deref(), Some(game_text(0x61D1_C5A5).as_str()));
    assert_eq!(h.node(CASH).text.as_deref(), Some("1,500"));
    assert_eq!(h.node(BEST).text.as_deref(), Some("0.00"));
    assert_eq!(h.node(LAPS).text.as_deref(), Some("1"));
    assert!(h.commands.is_empty());
    h.press(pad::BACK);
    assert!(matches!(h.commands.as_slice(), [Command::Resume]), "{:?}", h.commands);
    h.open(PACKAGE, preview());
    h.press(pad::ACCEPT);
    assert!(matches!(h.commands.as_slice(), [Command::Resume]), "{:?}", h.commands);
    h.open(PACKAGE, preview());
    h.press(pad::LEFT);
    h.press(pad::ACCEPT);
    assert!(
        matches!(h.commands.as_slice(), [Command::AcceptRaceMarker { zone }] if zone=="sprint marker"),
        "{:?}",
        h.commands
    );
    CareerHandle::shared().clear();
}

#[test]
fn road_event_answers_cannot_reenter_handbrake_or_fire_nitrous_until_released() {
    use crate::input::{Bindings, Snapshot};
    use bevy_input::gamepad::GamepadButton::{East, South};
    use bevy_input::keyboard::KeyCode;

    let bindings = Bindings::default();
    let mut held = [false; 3];
    let mut input = ActionState::default();
    for (button, answer, driving) in
        [(South, Action::MenuAccept, Action::Handbrake), (East, Action::MenuBack, Action::Nos)]
    {
        let mut buttons = Snapshot::default();
        buttons.pad_buttons.insert(button);
        buttons.keys.insert(KeyCode::KeyW);
        for showing in [true, false, false] {
            input.update(&bindings, &buttons, false);
            assert!(input.pressed(driving));
            guard_buttons(showing, &mut input, &mut held);
            assert!(input.pressed(answer));
            assert!(input.pressed(Action::Throttle));
            assert!(!input.pressed(driving));
            assert!(!input.pressed(Action::Interact));
        }
        input.update(&bindings, &Snapshot::default(), false);
        guard_buttons(false, &mut input, &mut held);
        input.update(&bindings, &buttons, false);
        guard_buttons(false, &mut input, &mut held);
        assert!(input.just_pressed(driving));
    }
}
