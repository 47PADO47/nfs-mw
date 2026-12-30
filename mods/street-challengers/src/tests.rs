use super::*;

#[test]
fn outrun_frees_both_drivers_and_sprint_respects_independent_controls() {
    let mut game = game();
    let mut d = game.choose(Some("Wes".into()), RoadState::default()).unwrap().driver;
    assert_eq!(d.assistance(0., 0.), [1.; 2]);
    assert_eq!(d.assistance(30., 0.), [0.5; 2]);
    assert_eq!(d.assistance(60., 0.), [0.; 2]);
    for lead in [-200., 200.] {
        assert_eq!(d.assistance(1., lead), [0.; 2]);
    }
    d.outrun_gap = 0;
    d.ease_off = 0.;
    assert_eq!(d.assistance(140., -600.), [1., 0.]);
    d.catch_up = 1.1;
    assert!(!d.valid());
}

fn game() -> Challengers {
    let roster: Roster = toml::from_str(include_str!("../presets/racers.toml")).unwrap();
    Challengers {
        roster: roster.drivers().unwrap(),
        console: Rc::default(),
        seed: 8,
        active: None,
        elapsed: 0.,
        cooldown: 1.,
        last: None,
        rematch: None,
    }
}

#[test]
fn a_leading_player_on_another_road_does_not_hand_val_the_win() {
    let mut s = RoadState {
        dt: 0.1,
        length: 10888.,
        progress: [8560., 5512.],
        speed: 88.,
        deviation: [225., 0.],
        career: 1,
        ..Default::default()
    };
    let mut race = game().choose(Some("Val".into()), s).unwrap();
    for _ in 0..100 {
        assert_eq!(race.race(s).action, order::DISPLAY);
    }
    assert!(race.race(s).line.text().unwrap().contains("Rejoin"));
    assert!(race.result.is_none());
    s.deviation[0] = 0.;
    assert_eq!(race.race(s).action, order::DISPLAY);
    s.crossed = 1;
    assert_eq!(race.race(s).action, order::FINISH);
    assert_eq!(race.result, Some(ResultLine::Win));
}

#[test]
fn wrong_level_warns_but_never_awards_the_other_driver_a_win() {
    let mut s = RoadState { dt: 0.1, wrong_level: 1, career: 1, ..Default::default() };
    let mut race = game().choose(Some("Val".into()), s).unwrap();
    for _ in 0..30 {
        race.race(s);
    }
    assert!(race.race(s).line.text().unwrap().contains("Wrong level"));
    s.dt = 1.;
    for _ in 0..56 {
        assert_eq!(race.race(s).action, order::DISPLAY);
    }
    let result = race.race(s);
    assert_eq!((result.action, result.cash, result.heat), (order::FINISH, 0, 0.));
    assert_eq!(race.result, Some(ResultLine::Draw));
}

#[test]
fn start_sends_only_the_configured_road_exclusions() {
    let s = RoadState { accepted: 1, gap: 12., ..Default::default() };
    let mut driver = game().choose(Some("Kit".into()), s).unwrap();
    assert_eq!(driver.cruise(s, false).blocked, [[4268, 1], [3665, 3], [1228, 3]]);
    let mut roster: Roster = toml::from_str(include_str!("../presets/racers.toml")).unwrap();
    roster.blocked[1][1] = 4;
    assert!(roster.drivers().is_none());
}

#[test]
fn roster_difficulty_is_fixed_at_load_and_caps_skill() {
    let mut r: Roster = toml::from_str(include_str!("../presets/racers.toml")).unwrap();
    r.difficulty = 1.5;
    r.driver[0].base_boost = 0.2;
    r.driver[1].base_boost = 1.;
    let drivers = r.drivers().unwrap();
    assert!(drivers.iter().all(|d| d.skill == 1.));
    assert_eq!(drivers[0].base_boost, 0.3);
    assert_eq!(drivers[1].base_boost, 1.);
}

#[test]
fn rematch_waits_for_another_driver_and_raises_both_stake_and_skill() {
    let mut game = game();
    let s = RoadState::default();
    let first = game.choose(Some("Kit".into()), s).unwrap();
    game.rematch = Some(first.index);
    let next = game.choose(None, s).unwrap();
    assert_ne!(first.index, next.index);
    let repeat = game.choose(None, s).unwrap();
    assert_eq!(repeat.index, first.index);
    assert_eq!(repeat.driver.style, first.driver.style);
    assert!(repeat.rematch && repeat.driver.skill > first.driver.skill);
    assert_eq!(repeat.driver.cash, first.driver.cash * 3 / 2);
    assert!(game.rematch.is_none());
}

#[test]
fn stake_matches_the_win_and_loss_orders_and_capped_heat_hides_hot_offers() {
    let mut game = game();
    let mut s = RoadState { career: 1, heat: 2., gap: 12., dt: 0.1, ..Default::default() };
    let mut hot = game.choose(Some("Val".into()), s).unwrap();
    let prompt = hot.cruise(s, false);
    assert!(prompt.line.text().unwrap().contains("+1 heat"));
    assert!(prompt.line.text().unwrap().contains("$9900"));
    s.accepted = 1;
    assert_eq!(hot.cruise(s, false).action, order::START);
    s.crossed = 1;
    let win = hot.race(s);
    assert_eq!((win.action, win.cash, win.heat), (order::FINISH, 9900, 1.));
    s.crossed = 2;
    let loss = hot.race(s);
    assert_eq!((loss.action, loss.cash, loss.heat), (order::FINISH, 0, 1.));
    s.heat = 4.5;
    assert!(game.choose(Some("Val".into()), s).is_none());
}

#[test]
fn drive_past_dismisses_without_settlement() {
    let mut s = RoadState { gap: 20., dt: 0.1, ..Default::default() };
    let mut a = game().choose(Some("Rae".into()), s).unwrap();
    assert_eq!(a.cruise(s, false).action, order::CRUISE);
    s.gap = 90.;
    let cancel = a.cruise(s, false);
    assert_eq!((cancel.action, cancel.cash, cancel.heat), (order::CLEAR, 0, 0.));
}

#[test]
fn a_flash_alternates_and_returns_control_to_the_lamp_sensor() {
    let d = game().choose(Some("Kit".into()), RoadState::default()).unwrap().driver;
    assert_eq!([0.1, 0.3, 0.5, 0.7, 1.3].map(|t| d.lights(t)), [1, 2, 1, 2, 0]);
}
#[test]
fn closing_speed_changes_sign_to_hold_position() {
    let d = game().choose(Some("Kit".into()), RoadState::default()).unwrap().driver;
    assert!(d.pace(35., -50., 2.) > 35.);
    assert!(d.pace(35., 20., 2.) < 35.);
    assert_eq!(d.pace(35., -11., 2.), 35.);
    assert_eq!(d.pace(35., 2., 8.), 35.);
}
