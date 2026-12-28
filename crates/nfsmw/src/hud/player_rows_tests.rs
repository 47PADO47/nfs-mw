use nfsmw_data::gameplay::RaceType;

use super::super::leaders::{LeaderRow, Leaders};
use super::super::race::RaceHud;
use super::super::state::RaceInfo;
use super::*;
use crate::settings::Partial;

fn racing(clock: f32, percent: [f32; 2]) -> HudState {
    let row = |percent| LeaderRow { name: String::new(), percent, points: 0.0, out: false, busted: false };
    HudState {
        race: Some(RaceHud { place: 2, racers: 2, lap: None, clock, progress: 0.2, count: None }),
        race_info: Some(RaceInfo {
            kind: RaceType::Sprint,
            next_gate: None,
            gate: None,
            gates: 4,
            remaining_m: None,
            rival_gap: None,
        }),
        leaders: Some(Leaders {
            rows: percent.map(row).to_vec(),
            racers: 2,
            player: Some(1),
            player_percent: percent[1],
            length: 1000.0,
            speed_trap: false,
        }),
        ..HudState::default()
    }
}

/// Drives a race in which the player passes the first point a second and a half after the leader.
fn split_race(option: SplitTime, other_line: Option<Message>) -> (Splits, HudState) {
    let mut splits = Splits::default();
    splits.advance(&mut racing(10.0, [25.0, 24.0]), option, 0.1);
    let mut state = HudState { message: other_line, ..racing(11.5, [26.0, 25.0]) };
    splits.advance(&mut state, option, 0.1);
    (splits, state)
}

#[test]
fn the_split_line_shows_for_its_script_and_leaves() {
    let (mut splits, state) = split_race(SplitTime::On, None);
    let line = state.message.unwrap();
    assert_eq!(line.kind, MessageKind::Split { ahead: false });
    assert!(line.text.ends_with("\n- 1.50"), "{}", line.text);
    let mut later = racing(13.0, [28.0, 27.0]);
    splits.advance(&mut later, SplitTime::On, 1.5);
    assert_eq!(later.message, Some(line), "the same line, not started again");
    let mut gone = racing(15.0, [30.0, 29.0]);
    splits.advance(&mut gone, SplitTime::On, 2.0);
    assert_eq!(gone.message, None);
}

#[test]
fn off_shows_no_line_and_the_other_values_do() {
    assert_eq!(split_race(SplitTime::Off, None).1.message, None);
    assert!(split_race(SplitTime::BestLap, None).1.message.is_some());
}

#[test]
fn a_race_line_goes_first_and_the_gap_waits() {
    let other = Message::new(4, "CHECKPOINT");
    let (mut splits, state) = split_race(SplitTime::On, Some(other.clone()));
    assert_eq!(state.message, Some(other));
    let mut next = racing(13.0, [28.0, 27.0]);
    splits.advance(&mut next, SplitTime::On, 0.1);
    assert!(next.message.unwrap().text.ends_with("\n- 1.50"));
}

#[test]
fn a_countdown_starts_the_points_over() {
    let (mut splits, _) = split_race(SplitTime::On, None);
    let mut state = racing(0.0, [0.0, 0.0]);
    state.race.as_mut().unwrap().count = Some(Count::Three);
    splits.advance(&mut state, SplitTime::On, 0.1);
    assert_eq!(state.message, None);
    assert_eq!(splits.timer, SplitTimer::default());
}

#[test]
fn each_switch_hides_its_own_part() {
    let full = || {
        let mut state = racing(1.0, [2.0, 1.0]);
        state.context.race_points = Some(200.0);
        state
    };
    let shown = PlayerRows::default();
    let after = |rows| {
        let mut state = full();
        hide(&mut state, rows);
        state
    };
    assert_eq!(after(shown), full());
    let gauges = after(PlayerRows { gauges: false, ..shown });
    assert!(hides(&gauges, ElementId::Tachometer) && !hides(&gauges, ElementId::RaceStatus));
    let race = after(PlayerRows { race_information: false, ..shown });
    assert!(hides(&race, ElementId::RaceStatus) && !hides(&race, ElementId::Minimap));
    assert_eq!(after(PlayerRows { score: false, ..shown }).context.race_points, None);
    assert!(after(PlayerRows { score: false, ..shown }).score_hidden);
    // The drag strip's speedometer goes with the race readout; its other gauges stay.
    let drag = |rows| HudState { drag: true, ..after(rows) };
    let strip = drag(PlayerRows { race_information: false, ..shown });
    assert!(hides(&strip, ElementId::Speedometer) && !hides(&strip, ElementId::Tachometer));
    let strip = drag(PlayerRows { gauges: false, ..shown });
    assert!(hides(&strip, ElementId::DragInstruments), "the shift lights are gauges");
    assert!(!hides(&strip, ElementId::Speedometer) && hides(&strip, ElementId::Tachometer));
    assert_eq!(after(PlayerRows { leaderboard: false, ..shown }).leaders, None);
}

#[test]
fn the_advanced_strip_with_the_gap_makes_the_line_needless() {
    let mut state = racing(11.5, [26.0, 25.0]);
    let mut settings = Settings { ui_style: UiStyle::Custom, ..Settings::from(Partial::default()) };
    assert!(!gap_is_on_strip(&settings, &state), "no rival is close enough for a gap");
    state.race_info.as_mut().unwrap().rival_gap =
        Some(crate::hud::RivalGap { name: "Valdez".into(), ahead: true, seconds: 1.4 });
    assert!(!gap_is_on_strip(&settings, &state), "the strip keeps to what the original shows");
    settings.hud_options.preset = crate::settings::hud::HudPreset::Advanced;
    assert!(gap_is_on_strip(&settings, &state));
    settings.player_rows.race_information = false;
    assert!(!gap_is_on_strip(&settings, &state), "the player hid the strip");
    let original = Settings { ui_style: UiStyle::Original, ..settings };
    assert!(!gap_is_on_strip(&original, &state));
}

#[test]
fn time_trial_gap_uses_its_own_clock_and_optional_direction_words() {
    let mut splits = Splits::default();
    let mut state = racing(15., [25., 25.]);
    state.trial = Some(crate::hud::TrialTarget::PersonalBest(63.));
    let line = Message::of(17, "vs. Personal Best\n-2.02", MessageKind::Split { ahead: true });
    state.message = Some(line.clone());
    splits.advance(&mut state, SplitTime::On, 5.);
    assert_eq!(state.message, Some(line));
    assert_eq!(splits.timer, SplitTimer::default());
    describe_gap(&mut state);
    let text = &state.message.as_ref().unwrap().text;
    assert!(text.contains("-2.02") && text.contains("ahead"), "{text}");
}
