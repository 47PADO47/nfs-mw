//! When the rival's page comes up, and (with the install) what it shows and answers.

use super::*;

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn the_page_follows_a_won_race_while_the_rival_has_another() {
    let races = ids(&["15.b1", "15.b2"]);
    assert!(show_after_photo(15, &races, &[], "15.b1"));
    assert!(show_after_photo(15, &races, &ids(&["15.b1"]), "15.b1"), "the win is in the career by now");
    assert!(!show_after_photo(15, &races, &[], "15.w1"), "a free race has no rival");
}

#[test]
fn the_page_stays_away_after_the_last_race() {
    assert!(!show_after_photo(15, &ids(&["15.b1", "15.b2"]), &ids(&["15.b1", "15.b2"]), "15.b2"));
}

#[test]
fn the_completed_replay_shows_the_page_after_each_duel_including_the_last() {
    let races = ids(&["1.b1", "1.b2", FINAL_RACE_EVENT]);
    assert!(show_after_photo(1, &races, &races, "1.b1"));
    assert!(show_after_photo(1, &races, &races, "1.b2"));
    assert!(!show_after_photo(1, &races, &races, FINAL_RACE_EVENT));
}

#[test]
fn the_final_pursuit_starts_without_the_page() {
    let races = ids(&["1.b1", "1.b2", FINAL_RACE_EVENT]);
    assert!(show_after_photo(1, &races, &ids(&["1.b1"]), "1.b1"), "one duel left");
    assert!(!show_after_photo(1, &races, &ids(&["1.b1", "1.b2"]), "1.b2"));
}

#[test]
fn accept_goes_on_or_starts_the_first_race() {
    let page = |place| RivalRaces::new(15, place);
    assert!(matches!(page(Place::BetweenRaces).accept(), Command::RaceAnswer(RaceAnswer::Exit)));
    assert!(matches!(page(Place::StartPoint).accept(), Command::ChallengeRival { bin: 15 }));
}

#[test]
#[ignore = "needs the stock in-game packages and career data (set NFSMW_GAME_DIR)"]
fn the_installed_page_shows_the_rows_and_one_set_of_prompts() {
    use std::sync::Arc;

    use blackbox_text::label_hash;
    use game_install::GameDir;

    use crate::career::{Career, CareerData, CareerHandle};
    use crate::frontend::career_screens::rep_sheets::playtest::Harness;
    use crate::frontend::ids::screen::IN_GAME_RIVAL_CHALLENGE;
    use crate::frontend::prompts::HintLabel;
    use crate::frontend::quick_play::text::track_label_key;
    use crate::input::InputDevice;

    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let mut career = Career::new("RIVAL", Arc::new(CareerData::load(&dir).unwrap()), &Default::default()).unwrap();
    career.blacklist.enter_bin(15);
    let tracks: Vec<String> = (career.blacklist.bin(15).unwrap().def.rival_events.iter())
        .map(|event| crate::i18n::game(label_hash(&track_label_key(event))).unwrap_or_else(|| event.clone()))
        .collect();
    CareerHandle::shared().set(career);
    CareerHandle::shared().begin_play();
    let back = HintLabel::Back.text();
    for (place, backs) in [(Place::BetweenRaces, 0), (Place::StartPoint, 1)] {
        let mut h = Harness::installed();
        h.open(IN_GAME_RIVAL_CHALLENGE, Box::new(RivalRaces::new(15, place)));
        for device in [InputDevice::Xbox, InputDevice::Keyboard, InputDevice::Xbox] {
            let shown = h.presented(device);
            let drawn =
                || shown.draw_order.iter().map(|&i| &shown.nodes[i]).filter(|n| n.visible && n.world_colour[3] > 0);
            let texts: Vec<_> = drawn().filter_map(|n| n.text.as_deref()).collect();
            let shown_times = |text: &str| texts.iter().filter(|t| **t == text).count();
            for name in &tracks {
                assert_eq!(shown_times(name), 2, "{name} and its shadow, {place:?}: {texts:?}");
            }
            assert_eq!(shown_times("TRACK_NAME_HERE"), 0, "{place:?}: {texts:?}");
            let go_on = usize::from(place == Place::BetweenRaces);
            assert_eq!(shown_times(&HintLabel::Continue.text()), go_on, "{place:?}: {texts:?}");
            let count = drawn().filter(|n| n.text.as_deref() == Some(&back)).count();
            assert_eq!(count, backs, "{place:?}");
        }
    }
    CareerHandle::shared().clear();
}
