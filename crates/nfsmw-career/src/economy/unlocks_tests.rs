//! The original's unlock-table rules (`docs/specs/garage-part-order.md`, "Unlock progress").
use super::*;

const SPOILERS: u32 = 12;
const ENGINE: u32 = 8;
const CAREER: Filter = Filter::Career { backroom: false };
const BACKROOM: Filter = Filter::Career { backroom: true };

fn fresh() -> CareerSettings {
    CareerSettings::new_career()
}

#[test]
fn ordinary_levels_unlock_up_to_the_career_level_and_level_zero_always() {
    let mut settings = fresh();
    enter_bin(&mut settings, [(SPOILERS, 2)]);
    assert!(is_unlocked(&settings, CAREER, SPOILERS, 0, false));
    assert!(is_unlocked(&settings, CAREER, SPOILERS, 2, false));
    assert!(!is_unlocked(&settings, CAREER, SPOILERS, 3, false));
    assert!(is_unlocked(&settings, CAREER, SPOILERS, 3, true), "a beaten career unlocks every level");
    assert!(is_unlocked(&settings, Filter::QuickRace, SPOILERS, 2, false), "a career award opens quick race too");
}

#[test]
fn the_backroom_allows_one_level_more_and_unique_parts_once_the_ordinary_ones_are_all_unlocked() {
    let mut settings = fresh();
    enter_bin(&mut settings, [(SPOILERS, 4)]);
    assert!(is_unlocked(&settings, BACKROOM, SPOILERS, 5, false));
    assert!(!is_unlocked(&settings, BACKROOM, SPOILERS, UNIQUE_LEVEL, false));
    assert!(!is_unlocked(&settings, CAREER, SPOILERS, 5, false));
    enter_bin(&mut settings, [(SPOILERS, max_level(SPOILERS))]);
    assert!(is_unlocked(&settings, BACKROOM, SPOILERS, UNIQUE_LEVEL, false));
    assert!(!is_unlocked(&settings, CAREER, SPOILERS, UNIQUE_LEVEL, false));
}

#[test]
fn entering_a_bin_clears_every_new_mark_then_marks_its_own_awards() {
    let mut settings = fresh();
    enter_bin(&mut settings, [(SPOILERS, 1), (ENGINE, 1)]);
    assert!(View::new(&settings, CAREER, false).is_new(SPOILERS, 1));
    assert!(View::new(&settings, Filter::QuickRace, false).is_new(ENGINE, 1));
    assert!(!View::new(&settings, CAREER, false).is_new(SPOILERS, 0));
    enter_bin(&mut settings, [(ENGINE, 2)]);
    assert!(!View::new(&settings, CAREER, false).has_new(SPOILERS), "the previous bin's marks are gone");
    assert!(View::new(&settings, CAREER, false).is_new(ENGINE, 2));
    assert!(!View::new(&settings, CAREER, false).is_new(ENGINE, 1));
}

#[test]
fn an_award_sets_the_level_and_clamps_it_at_zero() {
    let mut settings = fresh();
    enter_bin(&mut settings, [(ENGINE, 3)]);
    enter_bin(&mut settings, [(ENGINE, 1)]);
    assert!(!is_unlocked(&settings, CAREER, ENGINE, 2, false), "set, not raised");
    enter_bin(&mut settings, [(ENGINE, -4)]);
    assert!(View::new(&settings, CAREER, false).is_new(ENGINE, 0));
}

#[test]
fn the_fourth_visit_clears_the_new_mark_without_resetting_the_count_on_a_new_award() {
    let mut settings = fresh();
    enter_bin(&mut settings, [(SPOILERS, 1)]);
    for _ in 0..3 {
        mark_seen(&mut settings, CAREER);
        assert!(View::new(&settings, CAREER, false).is_new(SPOILERS, 1));
    }
    mark_seen(&mut settings, CAREER);
    assert!(!View::new(&settings, CAREER, false).has_new(SPOILERS));
    assert!(View::new(&settings, Filter::QuickRace, false).is_new(SPOILERS, 1), "My Cars counts its own visits");
    mark_seen(&mut settings, CAREER);
    mark_seen(&mut settings, CAREER);
    enter_bin(&mut settings, [(SPOILERS, 2)]);
    mark_seen(&mut settings, BACKROOM);
    assert!(View::new(&settings, CAREER, false).is_new(SPOILERS, 2));
    mark_seen(&mut settings, CAREER);
    assert!(!View::new(&settings, CAREER, false).has_new(SPOILERS), "the count carried on from before the award");
}

#[test]
fn the_highest_ordinary_levels_are_the_originals() {
    let table: Vec<_> = (0..ENTITIES as u32).map(max_level).collect();
    let mut expected = vec![0; ENTITIES];
    for (entity, level) in
        [(4, 3), (5, 4), (6, 3), (7, 4), (8, 4), (9, 3), (10, 3), (11, 4), (12, 5), (13, 6), (14, 6), (15, 6)]
            .into_iter()
            .chain([(17, 4), (18, 4), (23, 3), (40, 6)])
    {
        expected[entity] = level;
    }
    assert_eq!(table, expected);
}

#[test]
fn unique_parts_are_listed_once_the_career_is_beaten_and_the_backroom_lists_what_it_unlocks() {
    let mut settings = fresh();
    enter_bin(&mut settings, [(SPOILERS, 2)]);
    let shop = View::new(&settings, CAREER, false);
    assert!(shop.is_listed(SPOILERS, 6), "an ordinary list shows locked levels");
    assert!(!shop.is_listed(SPOILERS, UNIQUE_LEVEL));
    let backroom = View::new(&settings, BACKROOM, false);
    assert!(backroom.is_listed(SPOILERS, 3));
    assert!(!backroom.is_listed(SPOILERS, 4), "the backroom lists only what it unlocks");
    assert!(!backroom.is_listed(SPOILERS, UNIQUE_LEVEL));
    assert!(View::new(&settings, CAREER, true).unlock_all);
    assert!(!View::new(&settings, CAREER, true).is_listed(SPOILERS, UNIQUE_LEVEL), "only the career flag lists them");
    settings.flags.insert(Flags::CAREER_COMPLETE);
    assert!(View::new(&settings, Filter::QuickRace, false).is_listed(SPOILERS, UNIQUE_LEVEL));
}

#[test]
fn visiting_my_cars_updates_its_open_view_and_preserves_career_marks() {
    let mut settings = fresh();
    enter_bin(&mut settings, [(SPOILERS, 1)]);
    let mut view = View::new(&settings, Filter::QuickRace, false);
    for _ in 0..3 {
        view.visit(&mut settings);
        assert!(view.is_new(SPOILERS, 1));
    }
    view.visit(&mut settings);
    assert!(!view.has_new(SPOILERS));
    assert!(view.is_unlocked(SPOILERS, 1));
    assert!(View::new(&settings, CAREER, false).is_new(SPOILERS, 1));
}
