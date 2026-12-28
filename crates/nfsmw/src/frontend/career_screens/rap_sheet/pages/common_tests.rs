use super::*;

#[test]
fn a_template_takes_the_value_at_its_first_placeholder() {
    assert_eq!(value_text(Some("BOUNTY: %$d"), "1,000"), "BOUNTY: 1,000");
    assert_eq!(value_text(Some("NAME: %s"), "Rick"), "NAME: Rick");
    assert_eq!(value_text(Some("CASE FILE: %s"), "MW-1-ABCD"), "CASE FILE: MW-1-ABCD");
}

#[test]
fn a_template_without_a_placeholder_is_returned_as_it_is() {
    assert_eq!(value_text(Some("INFRACTIONS"), "5"), "INFRACTIONS");
    assert_eq!(value_text(Some(""), "5"), "");
}

#[test]
fn without_the_template_the_value_is_shown_alone() {
    assert_eq!(value_text(None, "5"), "5");
}

#[test]
fn numbers_group_by_thousands_and_saturate() {
    assert_eq!(number(0), "0");
    assert_eq!(number(999), "999");
    assert_eq!(number(1_234_567), "1,234,567");
    assert_eq!(number(u64::MAX), "4,294,967,295");
}

#[test]
fn every_step_moves_the_window_until_its_last_full_page() {
    let walk = |from, step, times| (0..times).fold(from, |first, _| scroll_window(first, step, 15, 10));
    assert_eq!(walk(0, Step::Down, 1), 1, "the first press already scrolls");
    assert_eq!(walk(0, Step::Down, 6), 5, "15 rows: ranks 6 to 15 are the last page");
    assert_eq!(walk(5, Step::Up, 1), 4);
    assert_eq!(walk(5, Step::Up, 9), 0);
    assert_eq!(scroll_window(0, Step::Down, 1, 2), 0, "a list that fits the page");
}

#[test]
fn the_switch_label_names_the_other_ranking_view() {
    assert_eq!(view_title(true), "RAP_RANKINGS_CAREER_PURSUIT_VIEW");
    assert_eq!(switch_label(true), "RAP_RANKINGS_SINGLE_PURSUIT_VIEW_TOGGLE");
    assert_eq!(switch_label(false), "RAP_RANKINGS_CAREER_PURSUIT_VIEW_TOGGLE");
}

#[test]
fn a_car_is_written_with_its_maker_once() {
    let full = |name: &str, maker: &str| with_maker((name.to_owned(), maker.to_owned()));
    assert_eq!(full("Elise", "Lotus"), "Lotus Elise");
    assert_eq!(full("Porsche 911 Turbo", "Porsche"), "Porsche 911 Turbo");
    assert_eq!(full("VW Golf GTI", "Volkswagen"), "VW Golf GTI");
    assert_eq!(full("Elise", ""), "Elise");
}
