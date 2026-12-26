use nfsmw_data::gameplay::Character;

use super::*;
use crate::palmont::story::story;

/// The racers of the career, with the levels of the game's files.
fn data() -> GameplayData {
    let racer = |(name, skill_level): (&str, i32)| Character {
        key: 0,
        name: name.to_owned(),
        skill_level,
        min_performance: 0.0,
        preset_ride: None,
        car_type: None,
        is_boss: false,
        racer_name: None,
        force_start: None,
    };
    let racers = [("race_bin_01/character1", 80), ("race_bin_08/character1", 45), ("race_bin_14/character1", 10)];
    GameplayData { characters: racers.map(racer).to_vec(), ..Default::default() }
}

/// The skill on the street, then of the three duels in the order of the story.
fn skills(career: Option<(u8, f32)>) -> Vec<f32> {
    let duels = story().duels().map(|duel| duel.skill);
    let data = data();
    std::iter::once(story().race.skill).chain(duels).map(|range| range.drivers(&data, career).skill).collect()
}

#[test]
fn every_career_meets_the_drivers_in_the_order_of_the_story() {
    let careers = [None, Some((16, 0.0)), Some((15, -1.0)), Some((8, 0.0)), Some((1, 1.0)), Some((0, 1.0))];
    for career in careers {
        let skills = skills(career);
        assert_eq!(skills.len(), 4);
        assert!(skills.is_sorted_by(|a, b| a < b), "{career:?}: {skills:?}");
        assert!(skills.iter().all(|skill| (0.0..=1.0).contains(skill)), "{career:?}: {skills:?}");
    }
}

#[test]
fn a_beginner_races_slower_drivers_than_a_quick_race_has() {
    let skills = skills(Some((15, 0.0)));
    assert!(skills[0] > 0.0 && skills[3] < NO_CAREER, "{skills:?}");
}

#[test]
fn the_middle_of_the_career_is_near_its_own_racers() {
    let skills = skills(Some((8, 0.0)));
    assert!((skills[0] - 0.45).abs() < 0.05, "{skills:?}");
}

/// A career at the last rival, or past it, with the highest bonus.
#[test]
fn a_career_that_wins_everything_races_near_the_top() {
    for stage in [1, 0] {
        let skills = skills(Some((stage, 1.0)));
        assert!(skills[0] >= 0.9 && skills[3] == 1.0, "{skills:?}");
    }
    assert!(skills(Some((1, 0.0)))[0] > 0.7, "without the bonus it is still far from a beginner's");
}

#[test]
fn no_career_drives_as_a_medium_quick_race() {
    let street = story().race.skill.drivers(&data(), None);
    assert!((street.skill - NO_CAREER).abs() < 0.03 && street.adaptive == 0.0, "{street:?}");
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn the_games_files_have_a_racer_for_every_stage() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let dir = game_install::GameDir::open(path).unwrap();
    let data = nfsmw_data::gameplay::load(&dir).unwrap();
    let levels: Vec<f32> = (1..=15).map(|stage| racers_skill(&data, stage)).collect();
    println!("{levels:?}");
    assert_eq!((levels[0], levels[13], levels[14]), (0.8, 0.1, 0.0));
    assert!(levels.is_sorted_by(|a, b| a >= b));
}
