use super::*;

fn game() -> Challengers {
    let roster: Roster = toml::from_str(include_str!("../presets/racers.toml")).unwrap();
    Challengers {
        roster: roster.driver,
        console: Rc::default(),
        seed: 8,
        active: None,
        blip: None,
        elapsed: 0.,
        cooldown: 1.,
        last: None,
        rematch: None,
    }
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
    assert!(prompt.line.text().unwrap().contains("$3600"));
    s.accepted = 1;
    assert_eq!(hot.cruise(s, false).action, order::START);
    s.crossed = 1;
    let win = hot.race(s);
    assert_eq!((win.action, win.cash, win.heat), (order::FINISH, 3600, 1.));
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
    s.gap = 54.;
    let cancel = a.cruise(s, false);
    assert_eq!((cancel.action, cancel.cash, cancel.heat), (order::CLEAR, 0, 0.));
}

#[test]
fn a_flash_alternates_and_returns_control_to_the_lamp_sensor() {
    let d = game().choose(Some("Kit".into()), RoadState::default()).unwrap().driver;
    assert_eq!([0.1, 0.3, 0.5, 0.7, 1.3].map(|t| d.lights(t)), [1, 2, 1, 2, 0]);
}
