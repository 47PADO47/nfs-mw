//! The introduction of a new rival against the installed game's own page.

use blackbox_feng::runtime::pad;

use super::*;
use crate::frontend::career_screens::blacklist::BioLogic;
use crate::frontend::career_screens::rep_sheets::playtest::Harness;
use crate::frontend::ids::screen;
use crate::frontend::logic::Args;

#[test]
fn a_press_brings_the_facts_and_the_next_one_leaves() {
    let mut introduction = Introduction { age: 2.0, ..Introduction::default() };
    assert!(!introduction.is_told());
    assert!(introduction.hurry() && introduction.hurry(), "used, and still used before it is carried out");
    assert_eq!(introduction.skip, Skip::Asked);
    let mut dark = Introduction::default();
    assert!(dark.hurry() && dark.skip == Skip::No, "nothing to skip yet");
    introduction = Introduction { age: SKIPPED_TO, skip: Skip::Done };
    assert!(!introduction.hurry());
    let mut told = Introduction { age: TOLD, ..Introduction::default() };
    assert!(told.is_told() && !told.hurry());
}

fn opened(custom: bool) -> Harness {
    let mut h = Harness::installed();
    if custom {
        h = h.custom();
    }
    crate::audio::menu::take();
    let args = Args { sequence: true, rival: 15, ..Args::default() };
    h.open(screen::SAFE_HOUSE_RIVAL_BIO, Box::new(BioLogic::new(args)));
    h
}

/// The sounds of the next `secs` seconds, each with when it came.
fn heard(h: &mut Harness, from: f32, secs: f32) -> Vec<(f32, i32)> {
    let mut heard = Vec::new();
    for frame in 1..=(secs * 60.0) as usize {
        h.run(0, 1);
        heard.extend(crate::audio::menu::take().into_iter().map(|cue| (from + frame as f32 / 60.0, cue)));
    }
    heard
}

/// How far the page says the introduction is.
fn age(h: &Harness) -> f32 {
    match &h.list().entries[0].value {
        crate::ui::theme::MenuValue::Rival(info) => info.introduced.expect("an introduction"),
        other => panic!("{other:?}"),
    }
}

/// How long the harness runs a page it opened.
const OPENED: f32 = 100.0 / 60.0;

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_introduction_is_heard_at_the_same_times_in_both_looks() {
    let _career = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|err| err.into_inner());
    use crate::ui::theme::rival_intro as beat;
    for custom in [false, true] {
        let mut h = opened(custom);
        assert_eq!(crate::audio::menu::take(), [159, 90], "the two lines, custom {custom}");
        let rest = heard(&mut h, OPENED, 9.0);
        let expected =
            [(beat::NEXT_GOES, 156), (beat::LIT, 158), (beat::TITLE, 159), (beat::ROOM, 156), (beat::FACTS, 130)];
        assert_eq!(rest.iter().map(|(_, cue)| *cue).collect::<Vec<_>>(), expected.map(|(_, cue)| cue), "{rest:?}");
        // The page starts a few frames after it is opened; from there both looks keep to the same clock.
        let late = rest[0].0 - expected[0].0;
        assert!((0.0..0.1).contains(&late), "{late}");
        for ((time, cue), (due, _)) in rest.iter().zip(expected) {
            assert!((time - late - due).abs() < 0.035, "sound {cue} at {time}, the look shows it at {due}");
        }
        if custom {
            assert!((age(&h) - (OPENED + 9.0 - late)).abs() < 0.035, "{} {late}", age(&h));
        }
        assert!(h.commands.is_empty(), "it waits for the player");
    }
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_introduction_is_skipped_with_one_sound_and_left_with_the_next_press() {
    let _career = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|err| err.into_inner());
    let mut h = opened(true);
    assert!((age(&h) - OPENED).abs() < 0.1, "{}", age(&h));
    crate::audio::menu::take();
    h.press(pad::ACCEPT);
    assert!(age(&h) >= SKIPPED_TO && h.commands.is_empty());
    assert_eq!(crate::audio::menu::take(), [130]);
    assert_eq!(heard(&mut h, 0.0, 12.0), [], "nothing of the introduction is left");
    h.press(pad::ACCEPT);
    let left = crate::audio::menu::take();
    let mut original = opened(false);
    original.run(0, 12 * 60);
    crate::audio::menu::take();
    original.press(pad::ACCEPT);
    // The press, and the menu the page goes back to.
    assert_eq!(left, [4, 125]);
    assert_eq!(crate::audio::menu::take(), left);
}
