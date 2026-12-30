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
        stage: 8,
        balance: 20000,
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
    let mut s = RoadState { dt: 0.1, wrong_level: 1, career: 1, stage: 8, balance: 20000, ..Default::default() };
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
    let s = RoadState { career: 1, stage: 8, balance: 20000, ..Default::default() };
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
    let mut s = RoadState { career: 1, stage: 8, balance: 20000, heat: 2., gap: 12., dt: 0.1, ..Default::default() };
    let mut hot = game.choose(Some("Val".into()), s).unwrap();
    let prompt = hot.cruise(s, false);
    assert!(prompt.line.text().unwrap().contains("+1 heat"));
    assert!(prompt.line.text().unwrap().contains("Win $12800 / Lose $5600"));
    s.accepted = 1;
    assert_eq!(hot.cruise(s, false).action, order::START);
    s.crossed = 1;
    let win = hot.race(s);
    assert_eq!((win.action, win.cash, win.heat), (order::FINISH, 12800, 1.));
    s.crossed = 2;
    let loss = hot.race(s);
    assert_eq!((loss.action, loss.cash, loss.heat), (order::FINISH, 0, 1.));
    assert_eq!(loss.stake, 5600);
    s.heat = 4.5;
    assert!(game.choose(Some("Val".into()), s).is_none());
}

#[test]
fn prompt_stays_while_close_even_after_a_late_approach_and_pacing_timeout() {
    let mut s = RoadState { gap: 65., speed: 29., dt: 1., ..Default::default() };
    let mut a = game().choose(Some("Rae".into()), s).unwrap();
    for _ in 0..64 {
        assert_eq!(a.cruise(s, false).title.text(), Some(""));
    }
    s.gap = 20.;
    let first = a.cruise(s, false);
    assert!(first.title.text().unwrap().contains("Rae"));
    for _ in 0..65 {
        let c = a.cruise(s, false);
        assert_eq!(c.action, order::CRUISE);
        assert_eq!(c.title.text(), first.title.text());
        assert_eq!(c.line.text(), first.line.text());
    }
    assert_eq!(a.cruise(s, true).action, order::START);
}

#[test]
fn following_restores_the_same_offer_and_enter_starts_a_rolling_race() {
    let mut s = RoadState { gap: 40., speed: 30., dt: 0.5, ..Default::default() };
    let mut a = game().choose(Some("Kit".into()), s).unwrap();
    let first = a.cruise(s, false);
    s.gap = 72.;
    assert_eq!(a.cruise(s, false).title.text(), first.title.text());
    s.gap = 100.;
    s.ahead = 95.;
    for _ in 0..38 {
        let hidden = a.cruise(s, true);
        assert_eq!(hidden.action, order::CRUISE);
        assert_eq!(hidden.title.text(), Some(""));
        assert!(hidden.speed < s.speed);
    }
    s.gap = 55.;
    assert_eq!(a.cruise(s, false).title.text(), Some(""));
    s.gap = 44.;
    s.ahead = 42.;
    let again = a.cruise(s, false);
    assert_eq!(again.title.text(), first.title.text());
    assert_eq!(again.line.text(), first.line.text());
    assert_eq!(again.lights, 0);
    s.accepted = 1;
    assert_eq!(a.cruise(s, false).action, order::START);
    assert_eq!(a.offer.windows, 2);
}

#[test]
fn only_sustained_separation_ends_the_offer_and_restarts_the_normal_wait() {
    let mut game = game();
    let mut s = RoadState { gap: 20., dt: 1., ..Default::default() };
    let mut a = game.choose(Some("Rae".into()), s).unwrap();
    assert_eq!(a.cruise(s, false).action, order::CRUISE);
    s.gap = 410.;
    s.ahead = -400.;
    assert_eq!(a.cruise(s, false).action, order::CRUISE);
    s.gap = 30.;
    assert!(a.cruise(s, false).title.text().unwrap().contains("Rae"));
    s.gap = 190.;
    for _ in 0..4 {
        assert_eq!(a.cruise(s, false).action, order::CRUISE);
    }
    let cancel = a.cruise(s, false);
    assert_eq!((cancel.action, cancel.cash, cancel.heat), (order::CLEAR, 0, 0.));
    game.active = Some(a);
    game.elapsed = 500.;
    game.retire();
    assert!(game.active.is_none() && game.cooldown >= 1. && game.elapsed == 0.);
}

#[test]
fn a_missed_offer_expires_after_thirty_seconds_out_of_reach() {
    let mut s = RoadState { gap: 12., dt: 1., ..Default::default() };
    let mut a = game().choose(Some("Kit".into()), s).unwrap();
    a.cruise(s, false);
    s.gap = 90.;
    for _ in 0..29 {
        assert_eq!(a.cruise(s, false).action, order::CRUISE);
    }
    assert_eq!(a.cruise(s, false).action, order::CLEAR);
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
#[test]
fn stakes_follow_the_blacklist_wallet_and_car_tier() {
    let mut game = game();
    for (stage, regular, hot, heat) in [(15, 1500, 2400, 0.5), (8, 8000, 12800, 1.), (1, 25000, 40000, 1.5)] {
        let s = RoadState { career: 1, stage, balance: 50000, heat: 1., ..Default::default() };
        let kit = game.choose(Some("Kit".into()), s).unwrap();
        let wes = game.choose(Some("Wes".into()), s).unwrap();
        assert_eq!((kit.driver.cash, kit.driver.stake, kit.driver.heat), (regular, regular * 3 / 10, 0.));
        assert_eq!((wes.driver.cash, wes.driver.stake, wes.driver.heat), (hot, regular * 7 / 10, heat));
        if stage == 15 {
            assert!(kit.driver.skill < 0.8 && kit.driver.base_boost == 0.);
        }
    }
    let mut s = RoadState { career: 1, stage: 15, balance: 105, heat: 1., ..Default::default() };
    let mut val = game.choose(Some("Val".into()), s).unwrap();
    assert_eq!((val.driver.cash, val.driver.stake), (240, 105));
    s.countdown = 3.;
    s.progress = [0., 1000.];
    assert_eq!(val.race(s).action, order::DISPLAY);
    assert_eq!(val.time, 0.);
    s.balance = 0;
    assert!(game.choose(Some("Kit".into()), s).is_none());
    s.career = 0;
    let practice = game.choose(Some("Val".into()), s).unwrap();
    assert_eq!((practice.driver.cash, practice.driver.stake, practice.driver.heat), (0, 0, 0.));
}
