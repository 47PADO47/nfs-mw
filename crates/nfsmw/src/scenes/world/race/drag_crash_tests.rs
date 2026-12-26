//! A real drag grid and car pair with a controlled rear impact, independent of traffic spawning.

use super::*;
use crate::app::test_backend::NullBackend;
use crate::input::ActionState;
use crate::scenes::world::drive::{CarSim, DriveInput, STEP};
use crate::scenes::world::race::{RaceOptions, Stage};
use crate::scenes::world::{DriveOptions, Options};
use crate::viewer::{RaceAnswer, Scene};

fn drag_grid(dir: &game_install::GameDir) -> (WorldScene, NullBackend) {
    let options = Options {
        at: Some([2151.0, 1399.0]),
        height: 40.0,
        heading: 45.0,
        pitch: -20.0,
        fog_distance: 1500.0,
        wait_for_load: true,
        drive: Some(DriveOptions { car: "911TURBO".into(), script: None }),
    };
    let mut scene = WorldScene::open(dir, options).unwrap();
    scene.set_session_rules(crate::scenes::world::session_rules::SessionRules {
        seed: Some(0x6E66_736D_7721),
        blocking_models: true,
        ..Default::default()
    });
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    scene.init(&mut renderer).unwrap();
    let input = ActionState::default();
    // Give the streaming workers time to populate the grid before advancing the race clock.
    let start = std::time::Instant::now();
    while !scene.ready() {
        scene.update(&mut renderer, &input, 0.0);
        assert!(start.elapsed().as_secs() < 90, "initial drag world streaming timed out");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    scene.start_race("1.7.3", RaceOptions { opponents: Some(1), ..Default::default() }).unwrap();
    (scene, renderer)
}

fn launch(scene: &mut WorldScene, renderer: &mut NullBackend) {
    let input = ActionState::default();
    for _ in 0..20_000 {
        scene.update(renderer, &input, STEP);
        if !scene.ready() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let Some(session) = scene.race.as_ref() else { continue };
        if session.engine.as_ref().is_some_and(|race| race.phase() == Phase::Racing) {
            assert_eq!(session.kind, RaceType::Drag);
            assert_eq!(session.engine.as_ref().unwrap().racers().len(), 2);
            return;
        }
    }
    panic!("drag grid did not reach GO");
}

fn rear_impact(scene: &mut WorldScene, taxi: &mut CarSim) -> Vec3 {
    let drive = scene.players.lead_mut().expect("player car");
    let position = drive.position();
    let car = drive.sim_mut().expect("physical player");
    car.end_reset_collision_grace();
    let at = car.body().position;
    car.place_kinematic(at, Vec3::Z, 75.0);
    // Stop at the first response of the installed shapes, independent of whether the wreck rule passed.
    for step in 0..100 {
        taxi.place_kinematic(at + Vec3::Z * (6.0 - step as f32 * 0.05), Vec3::Z, 10.0);
        if car.collide_with(taxi).is_some() {
            assert!(car.drag_crash(), "post-contact velocity {:?}", car.body().linear_velocity);
            return position;
        }
    }
    panic!("player and taxi failed to make contact");
}

#[test]
#[ignore = "requires installed drag grid, cars and collision data"]
fn installed_drag_crash_ends_a_run_once_and_restart_allows_another_loss() {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR")).unwrap();
    let physics = nfsmw_data::car::physics::PhysicsData::load(&dir).unwrap();
    let mut taxi = CarSim::new(physics.car("traftaxi").unwrap(), [0.3; 4]);
    taxi.configure_ai();
    let (mut scene, mut renderer) = drag_grid(&dir);
    let input = ActionState::default();
    let cue = blackbox_attrib::vlt_hash("totalled");
    let posts = |scene: &mut WorldScene| {
        scene.take_world_effect_audio().into_iter().filter(|sound| sound.moment == Some(cue)).collect::<Vec<_>>()
    };
    for answer in [RaceAnswer::Restart, RaceAnswer::Exit] {
        launch(&mut scene, &mut renderer);
        assert!(posts(&mut scene).is_empty());
        assert!(!scene.players.lead().unwrap().sim().unwrap().hud_condition().disabled);
        let at = rear_impact(&mut scene, &mut taxi);
        let mut sprint = Race::new(Course::new(Vec3::ZERO, Vec::new(), None, 1), Default::default(), &[(true, at)]);
        sprint.start_now();
        let mut events = Vec::new();
        scene.drag_impacts(RaceType::Sprint, &mut sprint, &mut events);
        assert!(events.is_empty() && posts(&mut scene).is_empty(), "the same hit in a sprint");
        assert!(sprint.racers()[0].racing());
        scene.race_tick_with_delta(STEP);
        let sounds = posts(&mut scene);
        assert_eq!(sounds.len(), 1);
        assert_eq!(sounds[0].position, at);
        let session = scene.race.as_ref().unwrap();
        assert!(matches!(session.stage, Stage::Results { .. }));
        assert_eq!(session.result.unwrap().time, None);
        assert!(scene.players.lead().unwrap().sim().unwrap().hud_condition().disabled);
        scene.race_tick_with_delta(STEP);
        assert!(posts(&mut scene).is_empty(), "the same contact cannot post twice");
        for frame in 0..194 {
            scene.step_moment_cams(STEP);
            scene.update_race(&mut renderer, &input, STEP);
            if frame < 119 {
                assert!(scene.moment_shots.cams.hides_hud());
                assert!(scene.hud_state().is_some_and(|hud| !hud.visible), "no idle instruments over the cut");
                assert!(scene.race_message().is_none());
            }
            if frame > 121 {
                assert!(!scene.moment_shots.cams.hides_hud());
                assert!(scene.hud_state().is_some_and(|hud| hud.visible), "the driving HUD returns");
                let message = scene.race_message().expect("the driving camera is back");
                assert_eq!(message.kind, crate::hud::MessageKind::DragLoss);
                let text = message.text;
                assert_eq!(text, crate::hud::game_word(0x4BA0_D22F, "Totaled!"));
            }
            assert!(scene.race.as_ref().unwrap().report.is_none(), "early results at frame {frame}");
        }
        assert!(posts(&mut scene).is_empty());
        scene.update_race(&mut renderer, &input, 2.0 * STEP);
        let report = scene.take_race_report().expect("loss standings");
        assert!(report.racers[0].totalled);
        assert_eq!(report.racers[0].place, 2);
        assert!(report.photo.is_none());
        assert!(scene.answer_race(answer));
        assert_eq!(scene.moment_shots.cams.sim_speed(), 1.0);
    }
    scene.close(&mut renderer);
}

#[test]
#[ignore = "requires installed drag grid, cars and collision data"]
fn installed_drag_manual_shifts_and_overrev_survive_restart() {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR")).unwrap();
    let (mut scene, mut renderer) = drag_grid(&dir);
    let input = ActionState::default();
    let blown = blackbox_attrib::vlt_hash("blownengine");
    launch(&mut scene, &mut renderer);
    let mut cues = 0;
    for _ in 0..600 {
        let drive = scene.players.lead_mut().unwrap();
        drive.set_remote_input(Some(DriveInput { throttle: 1.0, ..Default::default() }));
        scene.update(&mut renderer, &input, STEP);
        for cue in scene.take_world_effect_audio().iter().filter(|s| s.moment == Some(blown)) {
            assert_eq!(cue.position, glam::Vec3::ZERO, "engine failure follows the player");
            cues += 1;
        }
        if matches!(scene.race.as_ref().unwrap().stage, Stage::Results { .. }) {
            break;
        }
    }
    let player = scene.players.lead_mut().unwrap();
    let sim = player.sim().unwrap();
    assert!(sim.drag_blown(), "holding first under full throttle, {}", sim.drag_diagnostics());
    assert_eq!(cues, 1);
    assert!(sim.hud_condition().disabled);
    player.set_remote_input(None);
    assert!(!scene.moment_shots.cams.hides_hud());
    assert_eq!(scene.race_message().unwrap().text, crate::hud::game_word(0x7449_D26D, "Blown Engine!"));
    scene.update_race(&mut renderer, &input, 4.0);
    assert!(scene.take_race_report().unwrap().racers[0].totalled);
    assert!(scene.answer_race(RaceAnswer::Restart));

    launch(&mut scene, &mut renderer);
    let sim = scene.players.lead().unwrap().sim().unwrap();
    assert_eq!(sim.drag_shifts(), Some((false, 0)));
    assert!(!sim.drag_blown());
    assert!(!sim.hud_condition().disabled);
    let mut shifted_from = None;
    for tick in 0..360 {
        let drive = scene.players.lead_mut().unwrap();
        let sim = drive.sim().unwrap();
        let car = sim.telemetry();
        let [rpm, ..] = sim.player_power_sample();
        let shift_up = shifted_from != Some(car.gear)
            && sim.hud_telemetry().shift_up_rpm.is_some_and(|point| rpm >= point.min(car.red_line - 100.0));
        if shift_up {
            eprintln!("shift at {tick} from {} speed={} {}", car.gear, car.speed_mps, sim.drag_diagnostics());
            shifted_from = Some(car.gear);
        }
        drive.set_remote_input(Some(DriveInput { throttle: 1.0, shift_up, ..Default::default() }));
        scene.update(&mut renderer, &input, STEP);
    }
    let sim = scene.players.lead().unwrap().sim().unwrap();
    let car = sim.telemetry();
    eprintln!("drag at 6s speed={} gear={} {}", car.speed_mps, car.gear, sim.drag_diagnostics());
    assert!(sim.drag_shifts().unwrap().1 >= 2);
    assert!(car.speed_mps > 35.0, "follow the first bend with no steering");
    assert!(!sim.drag_blown());

    // A short tap must keep steering to the new lane after the driver centres the stick.
    let road_offset = |world: &WorldScene| {
        let session = world.race.as_ref().unwrap();
        let route = session.route.as_ref().unwrap();
        let engine = session.engine.as_ref().unwrap();
        let leg = super::super::route::leg_of(engine.course(), &engine.racers()[0].progress).unwrap();
        let roads = world.traffic.as_ref().unwrap().road_graph().0;
        let car = world.players.lead().unwrap().sim().unwrap().driver_view().position;
        let hit = route.locate(roads, car, leg..leg + 1).unwrap();
        (car - hit.position).dot(right_of(hit.forward))
    };
    let before = road_offset(&scene);
    let first = scene.race.as_ref().unwrap().lane.offset.unwrap();
    for tick in 0..36 {
        let steer = if tick < 5 { 1.0 } else { 0.0 };
        scene.players.lead_mut().unwrap().set_remote_input(Some(DriveInput {
            throttle: 1.0,
            steer,
            ..Default::default()
        }));
        scene.update(&mut renderer, &input, STEP);
    }
    let lane = scene.race.as_ref().unwrap().lane.offset.unwrap();
    let after = road_offset(&scene);
    let moved = after - before;
    eprintln!("drag tap target {first} to {lane}, lateral distance {before} to {after} at 0.6 s {moved}");
    assert!((3.5..4.5).contains(&(lane - first)));
    assert!(moved > 1.5 && moved < 4.5, "a tap must make progress across a single lane");
    scene.close(&mut renderer);
}
