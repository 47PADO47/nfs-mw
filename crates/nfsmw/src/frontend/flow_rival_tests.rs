use nfsmw_career::blacklist::{BinDef, Blacklist};

use super::*;

/// The fifteen rivals, each with two boss races (`<bin>.8.1` first), the bin `without` with none.
fn blacklist(without: Option<u8>) -> Blacklist {
    let defs = (1..=15u8)
        .map(|number| BinDef {
            number,
            races: vec![format!("{number}.1.1")],
            races_needed: 1,
            challenges_needed: 1,
            bounty_needed: 1000 * u32::from(number),
            rival_events: if without == Some(number) {
                Vec::new()
            } else {
                vec![format!("{number}.8.1"), format!("{number}.8.2")]
            },
        })
        .collect();
    Blacklist::new(defs, 16).expect("fifteen bins")
}

#[test]
fn a_challenge_starts_the_first_boss_race_of_its_bin() {
    let mut bl = blacklist(None);
    let mut flags = Flags::EMPTY;
    bl.enter_bin(15);
    assert_eq!(first_boss_race(&bl, 15, flags), None);
    bl.bounty_changed(15_000);
    bl.challenge_passed(15, "challenge");
    bl.race_finished("15.1.1", true, &mut flags);
    assert_eq!(first_boss_race(&bl, 15, flags).as_deref(), Some("15.8.1"));
    assert_eq!(first_boss_race(&bl, 3, flags), None);
    bl.race_finished("15.8.1", true, &mut flags);
    bl.race_finished("15.8.2", true, &mut flags);
    assert_eq!(first_boss_race(&bl, 14, flags), None);
    assert_eq!(first_boss_race(&bl, 15, flags).as_deref(), Some("15.8.1"), "replay");
    let rank = bl.current_bin();
    for race in ["15.8.1", "15.8.2"] {
        assert!(bl.race_finished(race, true, &mut flags).is_empty(), "no repeat rival rewards");
    }
    assert_eq!(bl.current_bin(), rank);
}

#[test]
fn a_bin_without_boss_races_or_outside_the_rivals_starts_nothing() {
    let bl = blacklist(Some(7));
    assert_eq!(first_boss_race(&bl, 7, Flags::CAREER_COMPLETE), None);
    assert_eq!(first_boss_race(&bl, 16, Flags::CAREER_COMPLETE), None, "the prologue is not a rival");
}
