use super::*;

fn sprint(clock: f32, percent: &[f32], player: usize) -> Moment<'_> {
    Moment { kind: RaceType::Sprint, laps: 1, clock, percent, player }
}

#[test]
fn a_player_behind_reads_their_gap_when_they_pass_the_point() {
    let mut timer = SplitTimer::default();
    assert_eq!(timer.step(sprint(10.0, &[24.9, 24.0], 1)), None);
    assert_eq!(timer.step(sprint(10.5, &[25.1, 24.5], 1)), None, "the leader's own passage shows nothing");
    let split = timer.step(sprint(12.0, &[26.0, 25.0], 1)).unwrap();
    assert_eq!(split, Split { ahead: false, seconds: 1.5 });
    assert_eq!(split.text("SPLIT TIME"), "SPLIT TIME\n- 1.50");
    assert_eq!(timer.step(sprint(12.1, &[26.0, 25.2], 1)), None, "a point counts once");
}

#[test]
fn a_leading_player_reads_the_second_cars_gap() {
    let mut timer = SplitTimer::default();
    assert_eq!(timer.step(sprint(10.0, &[50.0, 49.0, 48.0], 0)), None);
    let split = timer.step(sprint(10.25, &[51.0, 50.0, 49.0], 0)).unwrap();
    assert_eq!(split.text("SPLIT TIME"), "SPLIT TIME\n+0.25");
    assert_eq!(timer.step(sprint(10.5, &[52.0, 51.0, 50.0], 0)), None, "the third car is not measured");
}

#[test]
fn a_lapped_race_has_two_points_in_each_lap() {
    let mut timer = SplitTimer::default();
    let mut lap = |clock, percent: [f32; 2]| {
        timer.step(Moment { kind: RaceType::Circuit, laps: 2, clock, percent: &percent, player: 1 })
    };
    assert_eq!(lap(5.0, [12.6, 12.5]), None, "a quarter of a lap");
    assert!(lap(10.0, [25.1, 25.0]).is_some(), "half of the first lap");
    assert!(lap(20.0, [50.1, 50.0]).is_some(), "the first lap");
    assert!(lap(40.0, [100.0, 100.0]).is_none(), "the finish");
}

#[test]
fn other_races_have_no_split_points() {
    for kind in [RaceType::Drag, RaceType::SpeedTrap, RaceType::Challenge] {
        let now = Moment { kind, laps: 1, clock: 9.0, percent: &[50.0, 50.0], player: 1 };
        assert_eq!(SplitTimer::default().step(now), None);
    }
}

#[test]
fn a_clock_that_runs_down_gives_a_positive_gap() {
    let mut timer = SplitTimer::default();
    let at = |clock, percent| Moment { kind: RaceType::Tollbooth, laps: 1, clock, percent, player: 1 };
    timer.step(at(60.0, &[25.0, 24.0]));
    assert_eq!(timer.step(at(58.0, &[26.0, 25.0])).unwrap().seconds, 2.0);
}

#[test]
fn times_are_written_as_the_original_writes_them() {
    assert_eq!([0.25, 1.5, 12.75, 62.5].map(time), ["0.25", " 1.50", "12.75", " 1:02.50"]);
}
