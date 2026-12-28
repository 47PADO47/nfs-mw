use std::sync::Arc;

use nfsmw_career::blacklist::BinDef;
use nfsmw_career::settings::NewCareer;

use super::*;
use crate::career::CareerData;

/// The smallest career table: the 15 bins and nothing in them.
fn empty_data() -> Arc<CareerData> {
    let bin = |number| BinDef {
        number,
        races: Vec::new(),
        races_needed: 0,
        challenges_needed: 0,
        bounty_needed: 0,
        rival_events: Vec::new(),
    };
    Arc::new(CareerData {
        bins: (1..=15).map(bin).collect(),
        milestones: Vec::new(),
        traps: Vec::new(),
        cars: Vec::new(),
        heat: Default::default(),
        ranks: Default::default(),
        gameplay: Default::default(),
        shop_awards: Vec::new(),
    })
}

fn career(ug2_bonus: bool) -> Career {
    Career::new("UG2", empty_data(), &NewCareer { ug2_bonus, ..NewCareer::default() }).unwrap()
}

#[test]
fn the_bonus_is_paid_once_and_the_save_remembers_it() {
    let mut career = career(false);
    assert!(!paid(&career));
    assert!(pay(&mut career));
    assert_eq!(career.cash(), 10_000);
    let bytes = career.profile_bytes();
    let mut back = Career::from_profile_bytes("UG2", &bytes, empty_data()).unwrap();
    assert!(!pay(&mut back), "a saved career has had it");
    assert_eq!(back.cash(), 10_000);
}

#[test]
fn a_career_made_with_the_bonus_does_not_get_it_again() {
    let mut career = career(true);
    assert!(paid(&career));
    assert!(!pay(&mut career));
    assert_eq!(career.cash(), 10_000);
}

#[test]
fn the_folder_counts_only_with_something_in_it() {
    let root = std::env::temp_dir().join(format!("nfsmw-ug2-bonus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = folder(Some(root.clone().into_os_string())).unwrap();
    assert!(!has_save(&dir), "no folder");
    std::fs::create_dir_all(&dir).unwrap();
    assert!(!has_save(&dir), "an empty folder");
    std::fs::create_dir(dir.join("PLAYER")).unwrap();
    assert!(has_save(&dir));
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(folder(None), None);
    assert_eq!(folder(Some(OsString::new())), None);
}
