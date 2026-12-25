use nfsmw_career::rapsheet::PursuitHistory;
use nfsmw_career::stable::Stable;

use super::*;

#[test]
fn pursuit_length_shows_as_a_time_and_the_other_statistics_as_numbers() {
    assert_eq!(value_text(0, 1800 * 4000), "30:00");
    assert_eq!(value_text(1, 1_234), "1,234");
    assert_eq!(threshold_text(0, 600.0), "10:00");
    assert_eq!(threshold_text(1, 25.0), "25");
}

#[test]
fn a_ranked_player_is_listed_in_place_of_a_threshold() {
    let mut history = PursuitHistory::default();
    history.best[1].value = 150;
    let stable = Stable::empty();
    let built = rows(None, &stable, &history, 1, false);
    assert_eq!(built.len(), 15);
    assert_eq!(built[0], RankingRow::Player { rank: 1 }, "150 cops involved is the first single-pursuit row");
    assert_eq!(player_index(&built), 0);
}

#[test]
fn an_unranked_player_is_the_last_row_with_rank_sixteen() {
    let built = rows(None, &Stable::empty(), &PursuitHistory::default(), 9, true);
    assert_eq!(built.len(), 16);
    assert_eq!(built[15], RankingRow::Player { rank: UNRANKED });
    assert_eq!(player_index(&built), 15);
}

#[test]
fn the_list_opens_with_the_players_row_in_view() {
    assert_eq!(opening_top(0, 15), 0);
    assert_eq!(opening_top(9, 15), 4, "rank 10");
    assert_eq!(opening_top(15, 16), 6, "rank 16 is the last row of the last page");
}

#[test]
fn the_highlight_marks_the_players_row_wherever_the_list_is() {
    assert_eq!(highlight_message(0, 0), fe_hash_upper("POS1"));
    assert_eq!(highlight_message(12, 3), fe_hash_upper("POS10"));
    assert_eq!(highlight_message(13, 3), NO_ROW, "below the window");
    assert_eq!(highlight_message(2, 3), NO_ROW, "above the window");
}

#[test]
fn the_tenth_row_has_its_own_cells() {
    for (cells, name) in [(RANK, "RANK"), (PLAYER_NAME, "PLAYER_NAME"), (VEHICLE, "VEHICLE"), (TIME, "TIME")] {
        for n in 1..=10 {
            assert_eq!(cell(cells, n), fe_hash_upper(&format!("{name}_{n}")));
        }
    }
}
