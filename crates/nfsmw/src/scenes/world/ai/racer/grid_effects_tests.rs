//! Exercise real car contact and the race's own trigger set on a loaded grid.

use super::installed_tests::loaded_world_for;
use crate::input::ActionState;
use crate::scenes::world::drive::DriveInput;
use crate::scenes::world::{drive::STEP, race::RaceOptions};
use crate::viewer::Scene;
use blackbox_race::Phase;

#[test]
#[ignore = "needs installed race, car and intro data"]
fn loaded_drag_grid_revving_spins_the_driven_tyres_and_stays_on_the_line() {
    let (mut scene, mut renderer) = loaded_world_for("BMWM3GTRE46");
    scene.start_race("1.7.3", RaceOptions::default()).unwrap();
    let mut peak = 0.0_f32;
    let mut intro_peak = 0.0_f32;
    let mut intro_roll = 0.0_f32;
    let mut intro_frames = 0;
    let mut wheels = [0.0_f32; 4];
    let mut start = None;
    let mut idle = 0.0_f32;
    let mut turn = [0.0_f32; 2];
    let mut held_ticks = 0;
    for _ in 0..20000 {
        scene.update(&mut renderer, &ActionState::default(), STEP);
        if let Some((motion, time)) = scene.nis.car_motion(crate::scenes::world::nis::Target::Player) {
            let tilt = motion.rotation(time, 2.7, 1.6);
            intro_roll = intro_roll.max(tilt.x.abs());
            intro_frames += 1;
            if let Some(rev) = scene.audio_state().and_then(|state| state.input.scripted_rpm) {
                intro_peak = intro_peak.max(rev);
            }
        }
        let Some(engine) = scene.race.as_ref().and_then(|s| s.engine.as_ref()) else { continue };
        match engine.phase() {
            Phase::Countdown { left } => {
                let drive = scene.players.lead_mut().unwrap();
                let throttle = f32::from(u8::from(left < 2.5));
                drive.set_remote_input(Some(DriveInput { throttle, ..Default::default() }));
                let tilt = drive.body_tilt();
                let roll = 2.0 * tilt.x.atan2(tilt.w).to_degrees();
                if left >= 2.5 {
                    idle = idle.max(roll.abs());
                }
                if left < 2.0 {
                    held_ticks += 1;
                    turn[0] = turn[0].min(roll);
                    turn[1] = turn[1].max(roll);
                }
                let sim = drive.sim().unwrap();
                let at = drive.position().truncate();
                let origin = start.get_or_insert(at);
                assert!(at.distance(*origin) < 0.5);
                peak = peak.max(sim.player_power_sample()[0]);
                for (i, c) in sim.tire_contacts(scene.residency.collision()).into_iter().enumerate() {
                    if let Some(c) = c {
                        wheels[i] = wheels[i].max(c.smoke);
                    }
                }
            }
            Phase::Racing => break,
            _ => {}
        }
    }
    eprintln!("peak {peak} contacts {wheels:?} {}", scene.players.lead().unwrap().effects.status());
    eprintln!("intro frames {intro_frames}, peak {intro_peak}, roll {intro_roll}");
    assert!(intro_frames > 0 && intro_peak > 1500.0 && intro_roll > 0.0);
    eprintln!("countdown idle {idle} held {turn:?} ticks {held_ticks}");
    assert!(idle < 0.01 && held_ticks > 50);
    assert!(turn[0] < -0.02 && turn[1] > 0.02, "body must respond during the countdown");
    assert!(peak > 4000.0);
    assert!(wheels[2] > 0.0 && wheels[3] > 0.0);
    assert_eq!(&wheels[..2], &[0.0, 0.0]);
}

#[test]
#[ignore = "needs installed race, car and route data"]
fn loaded_speedtrap_grid_has_course_cameras_and_no_race_entrances() {
    let (mut scene, mut renderer) = loaded_world_for("BMWM3GTRE46");
    scene.start_race("1.5.2", RaceOptions::default()).unwrap();
    for _ in 0..20000 {
        scene.update(&mut renderer, &ActionState::default(), STEP);
        if scene.race_cameras().next().is_some() {
            break;
        }
    }
    let cameras: Vec<_> = scene.race_cameras().collect();
    eprintln!("course cameras {cameras:?}");
    assert_eq!(cameras.len(), 10);
    let mut blips = Vec::new();
    scene.race_blips(&mut blips);
    assert_eq!(blips.iter().filter(|b| b.style == crate::hud::RACE_CAMERA).count(), cameras.len());
    assert!(!blips.iter().any(|b| b.style == crate::hud::RACE_SPEEDTRAP
        || b.style == crate::hud::SPEED_CAMERA
        || b.style == crate::hud::CHECKPOINT));
}

#[test]
#[ignore = "needs installed sprint, heat tables, police and road data"]
fn loaded_police_race_resets_on_pause_and_results_retries() {
    use crate::scenes::world::race::Stage;
    use crate::viewer::RaceAnswer;

    let (mut scene, mut renderer) = loaded_world_for("BMWM3GTRE46");
    scene.start_race("15.2.1", RaceOptions { heat: Some(1), ..Default::default() }).unwrap();
    for post in [false, true] {
        for _ in 0..20000 {
            scene.update(&mut renderer, &ActionState::default(), STEP);
            if scene.traffic.as_ref().unwrap().is_pursuing() {
                break;
            }
        }
        let traffic = scene.traffic.as_ref().unwrap();
        assert!(traffic.is_pursuing(), "the selected heat still starts a fresh chase");
        let hud = scene.hud_frame().unwrap();
        assert!(hud.race_board() && hud.pursuit.is_some() && hud.pursuit_board().is_none());
        if post {
            scene.race.as_mut().unwrap().stage = Stage::PostRace { left: 1.0 };
            assert!(scene.answer_race(RaceAnswer::Restart));
        } else {
            assert!(scene.restart_race_now());
        }
        let traffic = scene.traffic.as_ref().unwrap();
        assert!(!traffic.is_pursuing());
        assert_eq!(traffic.cooldown_bar(), 0.0);
        assert!(traffic.cop_lockout_left() > 0.0);
    }
    scene.close(&mut renderer);
}

#[test]
#[ignore = "needs installed sprint, heat tables, police and road data"]
fn loaded_race_start_resets_the_car_and_the_ambient_police() {
    use nfsmw_data::gameplay::RaceType;

    let (mut scene, mut renderer) = loaded_world_for("BMWM3GTRE46");
    let data = scene.gameplay.clone().unwrap();
    let sprint = |race: &&nfsmw_data::gameplay::Race| {
        race.params.cops_in_race && !race.params.pursuit_race && race.race_type == Some(RaceType::Sprint)
    };
    let race = data.races.iter().find(sprint).expect("a sprint with ambient police").name.clone();
    for (from_menu, lockout) in [(false, 120.0), (true, 60.0)] {
        // Free roam: burn nitrous, spend the Speedbreaker, and get chased.
        let spend = DriveInput { throttle: 1.0, nos: true, speedbreaker: true, ..Default::default() };
        scene.players.lead_mut().unwrap().set_remote_input(Some(spend));
        for _ in 0..400 {
            scene.update(&mut renderer, &ActionState::default(), STEP);
        }
        scene.players.lead_mut().unwrap().set_remote_input(None);
        let hud = scene.hud_frame().unwrap();
        eprintln!("{race}: before the start nitrous {:.2}, speedbreaker {:.2}", hud.nos, hud.speedbreaker);
        assert!(hud.nos < 0.95, "the tank was used");
        crate::scenes::world::ai::start_event_pursuit(&mut scene, &mut renderer, 2).unwrap();
        assert!(scene.traffic.as_ref().unwrap().is_pursuing());
        scene.start_race(&race, RaceOptions { from_menu, ..Default::default() }).unwrap();
        let traffic = scene.traffic.as_ref().unwrap();
        assert!(!traffic.is_pursuing(), "the chase does not come into the race");
        assert_eq!(traffic.cop_lockout_left(), lockout, "from a menu: {from_menu}");
        scene.update(&mut renderer, &ActionState::default(), STEP);
        let hud = scene.hud_frame().unwrap();
        assert_eq!((hud.nos, hud.speedbreaker), (1.0, 1.0), "a full tank and a full meter on the grid");
        assert!(scene.abandon_race());
        assert_eq!(scene.traffic.as_ref().unwrap().cop_lockout_left(), 120.0, "the end of the race locks the cops out");
    }
    scene.close(&mut renderer);
}

/// A custom race with a Heat Level runs by the career's rules: nobody at the grid, patrols once the lockout is over, and no
/// chase of a player who gives them no reason. `None` keeps every cop out.
#[test]
#[ignore = "needs installed sprint, heat tables, police and road data"]
fn loaded_custom_race_police_stay_out_at_the_start_and_chase_only_who_they_notice() {
    use crate::parity::race_run::Autopilot;
    use crate::settings::{DEFAULT_COP_SHARE, TrafficSettings};
    use nfsmw_data::gameplay::RaceType;

    let (mut scene, mut renderer) = loaded_world_for("BMWM3GTRE46");
    // A bare scene has no police share, so no cop would ever come.
    let shared = TrafficSettings { cop_share: DEFAULT_COP_SHARE, ..scene.traffic_setting };
    scene.apply_traffic_setting(shared);
    let data = scene.gameplay.clone().unwrap();
    // A track whose own data has no police: the level alone lets them in.
    let sprint = |race: &&nfsmw_data::gameplay::Race| {
        !race.params.cops_in_race && !race.params.pursuit_race && race.race_type == Some(RaceType::Sprint)
    };
    let race = data.races.iter().filter(sprint).max_by_key(|race| race.checkpoints.len());
    let race = race.expect("a sprint without ambient police").name.clone();
    for (level, heat, driven) in [(1, 1, false), (3, 5, true), (0, 0, true)] {
        let options = RaceOptions { opponents: Some(0), heat: Some(level), from_menu: true, ..Default::default() };
        scene.start_race(&race, options).unwrap();
        scene.unattended.lend_car(driven.then_some(Autopilot { after_secs: 0.0, skill: 0.75 }));
        let police = level > 0;
        assert_eq!(scene.race.as_ref().unwrap().has_police(), police);
        let (mut patrolled, mut chased) = (None, None);
        let mut after = 0;
        for _ in 0..30_000 {
            scene.update(&mut renderer, &ActionState::default(), STEP);
            let traffic = scene.traffic.as_ref().unwrap();
            let running = traffic.police.pursuit_context().race_heat_active;
            let cops = traffic.cars.iter().any(|car| car.is_police());
            if traffic.cop_lockout_left() > 0.0 || !police {
                assert!(!cops, "level {level}: a cop is out during the lockout");
            }
            after += usize::from(running && (traffic.cop_lockout_left() <= 0.0 || !police));
            if cops && patrolled.is_none() {
                patrolled = Some(after);
            }
            if traffic.is_pursuing() {
                assert!(driven, "level {level}: a chase of a parked car");
                assert!(patrolled.is_some(), "level {level}: a chase before any cop was out");
                chased = Some(after);
                break;
            }
            if after > 6_000 {
                break;
            }
        }
        let at = scene.players.lead().unwrap().position();
        let traffic = scene.traffic.as_ref().unwrap();
        let state = traffic.next_cop_diagnostic(at);
        eprintln!(
            "{race} level {level}: ticks past the lockout {after}, patrol {patrolled:?}, chase {chased:?}; {state}"
        );
        assert!(after > 0, "level {level}: the race ran past the lockout");
        assert_eq!(patrolled.is_some(), police, "level {level}: {state}");
        if police && chased.is_none() {
            assert_eq!(traffic.police.patrol_heat(), heat, "level {level}");
            assert_eq!(traffic.patrols_wanted(), 2, "level {level}: the race table's patrols");
        }
        assert!(scene.abandon_race());
    }
    scene.close(&mut renderer);
}

#[test]
#[ignore = "needs installed sprint, heat tables, police and road data"]
fn loaded_race_patrols_follow_the_race_table() {
    use nfsmw_data::gameplay::RaceType;
    use nfsmw_data::pursuit::PursuitTable;

    let (mut scene, mut renderer) = loaded_world_for("BMWM3GTRE46");
    let data = scene.gameplay.clone().unwrap();
    let sprint = |race: &&nfsmw_data::gameplay::Race| {
        race.params.cops_in_race && !race.params.pursuit_race && race.race_type == Some(RaceType::Sprint)
    };
    let race = data.races.iter().find(sprint).expect("a sprint with ambient police").name.clone();
    assert_eq!(scene.traffic.as_ref().unwrap().patrols_wanted(), 1, "free roam at the first heat level");
    scene.start_race(&race, RaceOptions::default()).unwrap();
    for _ in 0..20000 {
        scene.update(&mut renderer, &ActionState::default(), STEP);
        if scene.traffic.as_ref().unwrap().police.pursuit_context().table() == PursuitTable::Race {
            break;
        }
    }
    let traffic = scene.traffic.as_ref().unwrap();
    assert_eq!(traffic.police.pursuit_context().table(), PursuitTable::Race, "{race} reaches the racing play mode");
    assert_eq!(traffic.patrols_wanted(), 2, "the race table asks for two patrols at every level");
    assert!(scene.abandon_race());
    assert_eq!(scene.traffic.as_ref().unwrap().patrols_wanted(), 1, "free roam again");
    scene.close(&mut renderer);
}
