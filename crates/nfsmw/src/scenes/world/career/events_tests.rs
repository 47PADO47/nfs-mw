use nfsmw_career::blacklist::BinDef;
use nfsmw_career::settings::Flags;

use super::*;

/// A bin with one free race `n.1.1` and one boss race `n.5.1`, and `races_needed` free races to unlock the rival.
fn def(number: u8, races_needed: u32) -> BinDef {
    BinDef {
        number,
        races: vec![format!("{number}.1.1")],
        races_needed,
        challenges_needed: 0,
        bounty_needed: 0,
        rival_events: vec![format!("{number}.5.1")],
    }
}

/// The Blacklist at stage 16 (nothing entered). Only bin 15 needs `races_needed_15` free races; the others need none.
fn blacklist(races_needed_15: u32) -> Blacklist {
    let defs = (1..=LAST_BIN).map(|number| def(number, if number == LAST_BIN { races_needed_15 } else { 0 })).collect();
    Blacklist::new(defs, 16).expect("bins 1 to 15 are all given")
}

#[test]
fn a_race_the_blacklist_does_not_list_is_not_a_career_race() {
    let bl = blacklist(0);
    assert_eq!(race_entry(&bl, "16.1.0"), RaceEntry::NotCareer, "prologue race");
    assert_eq!(race_entry(&bl, "19.8.69"), RaceEntry::NotCareer, "challenge series");
    assert_eq!(race_entry(&bl, "no_such_race"), RaceEntry::NotCareer, "unknown race");
}

#[test]
fn a_race_in_a_bin_not_entered_yet_is_locked() {
    let bl = blacklist(0);
    assert_eq!(race_entry(&bl, "15.1.1"), RaceEntry::Locked, "free race, bin not entered");
    assert_eq!(race_entry(&bl, "15.5.1"), RaceEntry::Locked, "boss race, bin not entered");
}

#[test]
fn an_entered_bin_opens_its_free_races_and_an_unlocked_rival_its_boss_race() {
    let mut bl = blacklist(0);
    assert_eq!(bl.enter_bin(15), vec![15]);
    assert_eq!(race_entry(&bl, "15.1.1"), RaceEntry::Open);
    assert_eq!(race_entry(&bl, "15.5.1"), RaceEntry::Open, "rival unlocked on entry");
}

#[test]
fn a_locked_rival_keeps_its_boss_race_locked_while_the_free_races_open() {
    let mut bl = blacklist(1);
    bl.enter_bin(15);
    assert_eq!(race_entry(&bl, "15.1.1"), RaceEntry::Open, "free race of an entered bin");
    assert_eq!(race_entry(&bl, "15.5.1"), RaceEntry::Locked, "rival needs a free race won");
}

#[test]
fn a_win_removes_only_the_finished_road_event_before_the_gate_opens() {
    let mut bl = blacklist(2);
    bl.enter_bin(15);
    let mut flags = Flags::default();
    bl.race_finished("15.1.1", false, &mut flags);
    assert_eq!(race_entry(&bl, "15.1.1"), RaceEntry::Open);
    bl.race_finished("15.1.1", true, &mut flags);
    assert_eq!(race_entry(&bl, "15.1.1"), RaceEntry::Locked);
    assert_eq!(race_entry(&bl, "15.5.1"), RaceEntry::Locked);
}

#[test]
fn winning_the_gate_race_opens_the_rival() {
    let mut bl = blacklist(1);
    bl.enter_bin(15);
    let mut flags = Flags::default();
    assert!(bl.race_finished("15.1.1", true, &mut flags).is_empty(), "the gate opens, the bin is not done");
    assert_eq!(bl.bin(15).and_then(|record| record.state), Some(BinState::RivalUnlocked));
    assert_eq!(race_entry(&bl, "15.5.1"), RaceEntry::Open);
}

#[test]
fn a_done_bin_removes_its_rival_from_the_road_and_hands_the_walk_down() {
    let mut bl = blacklist(0);
    bl.enter_bin(15);
    let mut flags = Flags::default();
    assert_eq!(bl.race_finished("15.5.1", true, &mut flags), vec![15], "boss race won, bin 15 done");
    assert_eq!(race_entry(&bl, "15.5.1"), RaceEntry::Locked, "replays use the Blacklist page");
    assert_eq!(race_entry(&bl, "14.1.1"), RaceEntry::Open, "bin 14 entered after bin 15 is done");
    assert_eq!(race_entry(&bl, "13.1.1"), RaceEntry::Locked, "bin 13 not reached yet");
}

#[test]
fn a_first_place_marks_the_event_won_in_the_career_and_a_loss_does_not() {
    let mut nodes = NodeStates::default();
    assert!(!note_career_win(&mut nodes, "16.2.2", 2), "a loss writes nothing");
    assert!(nodes.get("16.2.2").is_none());
    assert!(note_career_win(&mut nodes, "16.2.2", 1));
    assert!(nodes.get("16.2.2").is_some_and(|state| state.won_in_career()));
    assert!(!note_career_win(&mut nodes, "16.2.2", 1), "a repeat win changes nothing");
}

#[test]
fn a_boss_race_is_told_apart_from_a_free_race() {
    let bl = blacklist(0);
    assert!(is_boss_race(&bl, "15.5.1"));
    assert!(!is_boss_race(&bl, "15.1.1"), "a free race is not a boss race");
    assert!(!is_boss_race(&bl, "99.5.1"), "an unknown race is not a boss race");
}

#[test]
fn the_script_of_a_bin_watches_the_races_only_while_its_rival_is_locked() {
    let mut bl = blacklist(1);
    bl.enter_bin(15);
    assert_eq!(locked_bin(&bl), Some(15));
    let mut flags = Flags::default();
    bl.race_finished("15.1.1", true, &mut flags);
    assert_eq!(locked_bin(&bl), None, "the rival is open");
}

#[test]
fn the_last_rival_replay_guard_is_limited_to_already_won_legs() {
    let bl = blacklist(0);
    assert!(!final_leg_won(&bl, "1.5.1", false));
    assert!(final_leg_won(&bl, "1.5.1", true));
    assert!(!final_leg_won(&bl, "1.1.1", true));
    assert!(!final_leg_won(&bl, "15.5.1", true));
    assert!(!final_leg_won(&bl, "1.8.1", false));
    assert!(final_leg_won(&bl, "1.8.1", true));
}
