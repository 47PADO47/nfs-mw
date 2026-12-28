//! The pause menu's view of a race in the installed world: when a race counts as in progress, and what a restart does.
//! Spec: `docs/specs/race-restart.md`.

use blackbox_race::Phase;
use game_install::GameDir;

use super::drive::STEP;
use super::race::{RaceOptions, Stage};
use super::{DriveOptions, Options, WorldScene};
use crate::app::test_backend::NullBackend;
use crate::input::ActionState;
use crate::viewer::Scene;

fn pump(scene: &mut WorldScene, renderer: &mut NullBackend, until: impl Fn(&WorldScene) -> bool) {
    let input = ActionState::default();
    for _ in 0..6000 {
        scene.update(renderer, &input, STEP);
        if until(scene) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the world did not get there in time");
}

fn running(scene: &WorldScene) -> bool {
    scene.race.as_ref().is_some_and(|s| s.stage == Stage::Running && s.engine.is_some())
}

#[test]
#[ignore = "needs the installed game, car physics, the road network and world collision; set NFSMW_GAME_DIR"]
fn a_restart_runs_the_race_in_progress_again_from_its_grid() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR")).unwrap();
    let mut scene = WorldScene::open(
        &dir,
        Options {
            at: Some([2151.0, 1399.0]),
            height: 40.0,
            heading: 45.0,
            pitch: -20.0,
            fog_distance: 1500.0,
            wait_for_load: true,
            drive: Some(DriveOptions { car: "ELISE".into(), script: None }),
        },
    )
    .unwrap();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    scene.init(&mut renderer).unwrap();
    pump(&mut scene, &mut renderer, |s| s.ready());
    assert!(!scene.race_in_progress(), "free roam: no race");
    assert!(!scene.restart_race_now(), "nothing to restart in free roam");

    // A sprint of the install with no opponents and no traffic, as a quick race could ask for it.
    let data = scene.gameplay.clone().expect("the install's race data");
    let sprint = data
        .races
        .iter()
        .find(|r| {
            let p = &r.params;
            r.race_type == Some(nfsmw_data::gameplay::RaceType::Sprint)
                && r.start.is_some()
                && r.finish.is_some()
                && p.do_countdown
                && !p.rolling_start
        })
        .expect("a sprint with a start, a finish and a countdown");
    let options = RaceOptions { opponents: Some(0), traffic: Some(0), ..Default::default() };
    scene.queue_race(sprint.name.clone(), options);
    assert!(scene.race_in_progress(), "a race that is asked for is staged");
    pump(&mut scene, &mut renderer, running);
    assert!(scene.race_in_progress(), "on the grid, counting down");

    // Let the race run: the countdown ends and the clock moves.
    pump(&mut scene, &mut renderer, |s| {
        s.race.as_ref().and_then(|r| r.engine.as_ref()).is_some_and(|e| e.phase() == Phase::Racing && e.elapsed() > 1.0)
    });
    let before = scene.race.as_ref().unwrap().engine.as_ref().unwrap().elapsed();
    assert!(before > 1.0);

    // Restart: the same race and options, a fresh session at the staging step, the clock back at the beginning.
    assert!(scene.restart_race_now());
    assert!(scene.race_in_progress());
    let session = scene.race.as_ref().expect("the race was started again");
    assert_eq!(session.name, sprint.name);
    assert_eq!(session.options, options);
    assert!(matches!(session.stage, Stage::Loading { .. }), "back at the loading stage until the grid is ready");
    assert!(session.engine.is_none() && session.result.is_none() && session.report.is_none());
    pump(&mut scene, &mut renderer, running);
    let engine = scene.race.as_ref().unwrap().engine.as_ref().unwrap();
    assert!(engine.elapsed() < before, "the clock restarted");
    assert!(matches!(engine.phase(), Phase::Countdown { .. }), "the countdown runs again");
    assert_eq!(engine.racers()[0].progress.reached, 0, "no checkpoint is kept");

    // Ending the race (the console's `race stop`) leaves nothing to ask about.
    assert!(scene.abandon_race());
    assert!(!scene.race_in_progress());
    assert!(!scene.restart_race_now());
}

#[test]
#[ignore = "needs installed race data and the road network; set NFSMW_GAME_DIR"]
fn career_weather_uses_the_event_and_preserves_the_dday_override_on_exit() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let mut scene = WorldScene::open(
        &dir,
        Options {
            at: Some([2151.0, 1399.0]),
            height: 40.0,
            heading: 45.0,
            pitch: -20.0,
            fog_distance: 1500.0,
            wait_for_load: true,
            drive: Some(DriveOptions { car: "BMWM3GTR".into(), script: None }),
        },
    )
    .unwrap();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    scene.init(&mut renderer).unwrap();
    pump(&mut scene, &mut renderer, |s| s.ready());

    let career = RaceOptions { career: true, ..Default::default() };
    scene.start_race("16.1.0", career).unwrap();
    assert!(scene.environment_state().sun_phase > 0.9, "D-Day requests the end of the day");
    assert_eq!(scene.rain.story_override(), -1.0);
    assert!(scene.abandon_race());
    assert_eq!(scene.rain.story_override(), -1.0, "D-Day keeps the event's dry override");

    let previous_phase = scene.environment_state().sun_phase;
    scene.start_race("16.8.1", career).unwrap();
    assert_eq!(scene.environment_state().sun_phase, previous_phase, "inherited negative TOD keeps the phase");
    assert_eq!(scene.rain.story_override(), 0.0, "the meeting uses regional weather");
    assert!(scene.abandon_race());

    scene.start_race("16.1.1", career).unwrap();
    assert!((scene.environment_state().sun_phase - 0.5).abs() < 1e-5, "Rog requests midday");
    assert_eq!(scene.rain.story_override(), -1.0);
    assert!(scene.abandon_race());
    assert_eq!(scene.rain.story_override(), -1.0, "Rog is also marked as D-Day in the install");

    let data = scene.gameplay.clone().expect("the install's race data");
    let ordinary = data
        .races
        .iter()
        .find(|race| {
            race.race_type == Some(nfsmw_data::gameplay::RaceType::Sprint)
                && race.start.is_some()
                && race.finish.is_some()
                && !race.story.dday
        })
        .expect("a non-D-Day sprint");
    scene.start_race(&ordinary.name, career).unwrap();
    scene.rain.set_story_override(-1.0);
    assert!(scene.abandon_race());
    assert_eq!(scene.rain.story_override(), 0.0, "ordinary race exit restores regional weather");
}

#[test]
#[ignore = "needs installed race data, NIS scenes and the road network; set NFSMW_GAME_DIR"]
fn a_watched_or_skipped_dday_intro_starts_the_race_under_the_events_light() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let options = Options {
        at: Some([2151.0, 1399.0]),
        height: 40.0,
        heading: 45.0,
        pitch: -20.0,
        fog_distance: 1500.0,
        wait_for_load: true,
        drive: Some(DriveOptions { car: "BMWM3GTRE46:M3GTRCAREERSTART".into(), script: None }),
    };
    let mut scene = WorldScene::open(&dir, options).unwrap();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    scene.init(&mut renderer).unwrap();
    pump(&mut scene, &mut renderer, |s| s.ready());
    for skip in [false, true] {
        scene.start_race("16.1.0", RaceOptions { career: true, ..Default::default() }).unwrap();
        let mut input = ActionState::default();
        let mut lowest = f32::MAX;
        let mut frames = 0;
        while !running(&scene) {
            let keys: &[_] = if skip && frames % 8 == 0 { &[bevy_input::keyboard::KeyCode::Enter] } else { &[] };
            input.update_for_test(&crate::input::Bindings::default(), keys, &[], false);
            scene.update(&mut renderer, &input, STEP);
            lowest = lowest.min(scene.environment_state().sun_phase);
            frames += 1;
            assert!(frames < 60_000, "skip {skip}: the race never started: {}", scene.nis.status());
        }
        let sample = scene.story_environment_sample();
        eprintln!("skip {skip}: frames {frames}, lowest phase in the intro {lowest:.3}, at the start {sample}");
        assert!(scene.environment_state().sun_phase > 0.9, "skip {skip}: the event requests the end of the day");
        assert!(sample["overcast"].is_null(), "skip {skip}: no scene cloud cover is left");
        assert!(scene.abandon_race());
    }
}

#[test]
#[ignore = "needs installed race data and the road network; set NFSMW_GAME_DIR"]
fn a_race_keeps_its_own_time_and_weather_through_a_restart_and_gives_the_worlds_back() {
    use crate::settings::{DayTime, WeatherMode};
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let options = Options {
        at: Some([2151.0, 1399.0]),
        height: 40.0,
        heading: 45.0,
        pitch: -20.0,
        fog_distance: 1500.0,
        wait_for_load: true,
        drive: Some(DriveOptions { car: "ELISE".into(), script: None }),
    };
    let mut scene = WorldScene::open(&dir, options).unwrap();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    scene.init(&mut renderer).unwrap();
    // The player has fog, with the clouds, the road and the rain held by hand, and no nights.
    scene.tuning.weather.mode = WeatherMode::Fog;
    scene.set_rain(true, 0.5);
    let held = crate::viewer::Environment {
        cloud_override: Some(0.25),
        road_wetness_override: Some(0.75),
        ..scene.environment_state()
    };
    scene.set_environment(held);
    pump(&mut scene, &mut renderer, |s| s.ready());
    let own = |scene: &WorldScene| {
        let now = scene.environment_state();
        (now.cloud_override, now.road_wetness_override, scene.rain.setting(), scene.weather(), now.hour)
    };
    let before = own(&scene);
    let race = "10_2_1_sprint";

    scene.start_race(race, RaceOptions::default()).unwrap();
    assert_eq!(own(&scene), before, "Default leaves the time and the weather as they are");
    assert!(scene.abandon_race());

    let chosen =
        RaceOptions { time: Some(DayTime::Night), weather: Some(WeatherMode::Storm), ..RaceOptions::default() };
    scene.start_race(race, chosen).unwrap();
    for restart in [false, true] {
        if restart {
            assert!(scene.restart_race_now());
        }
        let now = scene.environment_state();
        assert!((now.hour - 22.0).abs() < 0.01, "restart {restart}: {}", now.hour);
        assert_eq!((now.cloud_override, now.road_wetness_override), (None, None));
        assert_eq!((now.cloud_intensity, now.rain_intensity), (1.0, 1.0), "restart {restart}: at once");
        pump(&mut scene, &mut renderer, running);
        for _ in 0..600 {
            scene.update(&mut renderer, &ActionState::default(), STEP);
        }
        let now = scene.environment_state();
        assert!(now.hour > 22.0 && now.hour < 22.5, "restart {restart}: the clock runs on: {}", now.hour);
        assert_eq!((now.cloud_intensity, now.rain_intensity), (1.0, 1.0), "restart {restart}: the storm stays");
        assert!(scene.sun.cycle().is_some_and(|cycle| cycle.night > 0.9), "restart {restart}: a real night");
        assert_eq!(scene.tuning.weather.mode, WeatherMode::Fog, "the player's setting is not touched");
    }

    assert!(scene.abandon_race());
    let after = own(&scene);
    assert_eq!((after.0, after.1, after.2, after.3), (before.0, before.1, before.2, before.3));
    assert!((after.4 - before.4).abs() < 0.01, "the clock is back: {} and {}", after.4, before.4);
    scene.update(&mut renderer, &ActionState::default(), STEP);
    assert!(scene.sun.cycle().is_none(), "and the nights are gone");
    scene.close(&mut renderer);
}
