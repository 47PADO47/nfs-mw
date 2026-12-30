//! Run the installed mod on the real road/vehicle simulation with a null renderer.
use super::{FRAME_FOR_LOADERS, loaded_world_for};
use crate::input::ActionState;
use crate::modding::{road_feed, road_trial_mods};
use crate::parity::race_run::Autopilot;
use crate::scenes::world::{drive::STEP, session_rules::SessionRules};
use crate::viewer::Scene;
use nfsmw_data::car::physics::PerformanceCatalog;
use nfsmw_modding::abi::road::phase;

#[test]
#[ignore = "requires installed data and NFSMW_ROAD_TRIAL_MODS pointing to the built street challenger mod root"]
fn installed_road_run_autopilot() {
    road_trials(false);
}

#[test]
#[ignore = "requires installed data and NFSMW_ROAD_TRIAL_MODS pointing to the built street challenger mod root"]
fn installed_road_run_reset() {
    road_trials(true);
}

#[test]
#[ignore = "requires installed Rockport roads"]
fn installed_road_run_reset_routes() {
    use blackbox_roads::Goal;
    use glam::Vec3;
    use nfsmw_modding::abi::road::{RoadOrder, order};

    let (mut scene, mut renderer) = loaded_world_for("CARRERAGT");
    if let Some(path) = std::env::var_os("NFSMW_ROAD_TRIAL_DETOUR") {
        scene.check_road_detour(&std::fs::read_to_string(path).unwrap());
    }
    let start = Goal { position: Vec3::new(295.91, 114.15, 2616.), forward: Vec3::NEG_X };
    for (meters, trap) in [(11400., 4268), (11100., 3665)] {
        let mut request = RoadOrder::new(order::START);
        request.meters = meters;
        // Recreate the alternatives which led into the service road and the detour.
        request.avoid = [[790., -875., 170.], [1866., -611., 90.]];
        let original = scene.trial_route(&request, start).unwrap();
        let hits_trap = |route: &blackbox_roads::Route| route.steps.iter().any(|s| s.segment == trap);
        println!("route {trap} original {} enters={}", original.length, hits_trap(&original));
        request.blocked = [[4268, 1], [3665, 3], [1228, 3]];
        for areas in [request.avoid, [[4800., 930., 200.], [2755., 2195., 150.]]] {
            request.avoid = areas;
            let route = scene.trial_route(&request, start).unwrap();
            println!("route {trap} filtered {} legs={}", route.length, route.legs.len());
            assert!(route.steps.iter().all(|s| !matches!((s.segment, s.node_ind), (4268, 0) | (3665 | 1228, _))));
            assert!((route.length - meters).abs() <= meters * 0.1);
        }
        assert!(hits_trap(&original));
    }
    scene.close(&mut renderer);
}

/// Exercise both the HUD's fade and the keyboard binding in a live world.
/// After the first offer put a reference driver behind the same opponent,
/// then close the gap at 15 m/s without teleporting or respawning the racer.
#[test]
#[ignore = "requires installed data and NFSMW_ROAD_TRIAL_MODS pointing to the built street challenger mod root"]
fn installed_road_run_offer_return() {
    use bevy_input::keyboard::KeyCode;
    use glam::Vec3;
    road_feed::reset();
    let root = std::env::var_os("NFSMW_ROAD_TRIAL_MODS").unwrap();
    let mut mods = road_trial_mods(root.into());
    let (mut scene, mut renderer) = loaded_world_for("ELISE");
    scene.set_session_rules(SessionRules { lockstep_streaming: true, ..Default::default() });
    scene.extra.testing.police_off = true;
    scene.tuning.rear_view_mirror = false;
    scene.traffic_manual = Some(0);
    scene.players.lead_mut().unwrap().respawn_near([2617., -296.], None);
    let mut requested = false;
    let mut following = None;
    let mut hidden = false;
    let mut pressed = false;
    let mut station = 0.;
    for frame in 0..4000 {
        let mut input = ActionState::default();
        if let Some(gap) = following {
            let t = scene.traffic.as_ref().unwrap();
            let (_, car, speed) = t.racers().find(|r| r.0 == 1).unwrap();
            let [x, y] = t.racer_heading(1).unwrap();
            let heading = Vec3::new(-y, 0., x).normalize();
            let closing = if gap > 24. { 15. } else { 0. };
            scene.players.lead_mut().unwrap().place_reference(car - heading * gap, heading, speed + closing);
            following = Some(gap - closing * STEP);
            let popup = &scene.entry.popup;
            if !hidden && !popup.visible() {
                println!("offer hidden at {gap:.1} m");
                hidden = true;
            }
            if hidden && !pressed && popup.is_up() && popup.drawn().is_some_and(|p| p.title.starts_with("Kit")) {
                let bindings = crate::input::Bindings::default();
                input.update_for_test(&bindings, &[], &[], false);
                input.update_for_test(&bindings, &[KeyCode::Enter], &[], false);
                println!("offer returned at {gap:.1} m, driver {speed:.1} m/s, player {:.1} m/s", speed + closing);
                assert!(speed > 1. && gap <= 45.);
                pressed = true;
            }
        }
        mods.frame_start(STEP);
        scene.update(&mut renderer, &input, STEP);
        let state = road_feed::state("street.challengers");
        assert_eq!(mods.scene_tick(STEP, 1., false).faults, 0);
        if state.phase == phase::READY && !requested && frame > 90 {
            mods.run_command("challenger", &["Kit"]).unwrap();
            requested = true;
        }
        if state.phase == phase::RUNNING && state.countdown > 0. {
            assert!(pressed && scene.guide.course_map().is_some());
            following = None;
            // Keep driving after Enter, now on the actual GPS line.
            station += 16.67 * STEP;
            let (at, direction) = scene.trial_point(station).unwrap();
            scene.players.lead_mut().unwrap().place_reference(at, direction, 16.67);
            if frame % 60 == 0 {
                let t = scene.traffic.as_ref().unwrap();
                let rival = t.racers().find(|r| r.0 == 1).unwrap();
                let ai = t.racers_driving().find(|r| r.0 == 1).unwrap().1;
                println!(
                    "count {:.2} gap {:.1} player {:.1} ahead {:.1} rival {:.1}/{:.1} gear {:?} at {:?}, contact {:?}",
                    state.countdown,
                    state.gap,
                    state.speed,
                    state.ahead,
                    rival.2,
                    ai.target_speed,
                    ai.gear,
                    rival.1,
                    t.race_step(1).and_then(|m| m.hit)
                );
            }
            continue;
        }
        if state.phase == phase::RUNNING {
            assert!(pressed && state.speed > 1. && state.length > 0.);
            assert_eq!(state.progress, [0.; 2]);
            println!("second offer accepted, {:.0} m sprint, gap {:.1} m", state.length, state.gap);
            scene.close(&mut renderer);
            return;
        }
        if following.is_some() {
            assert_eq!(state.phase, phase::CRUISING);
            continue;
        }
        let popup = &scene.entry.popup;
        if state.phase == phase::CRUISING && popup.is_up() && popup.drawn().is_some_and(|p| p.title.starts_with("Kit"))
        {
            println!("first offer at {:.1} m", state.gap);
            following = Some(105.);
        }
        std::thread::sleep(FRAME_FOR_LOADERS);
    }
    panic!("offer did not return or start the race");
}

#[test]
#[ignore = "requires installed Rockport roads"]
fn installed_road_run_turn_survey() {
    let (mut scene, mut renderer) = loaded_world_for("SUPRA");
    scene.survey_road_turns();
    scene.close(&mut renderer);
}

fn road_trials(reset: bool) {
    let root = std::env::var_os("NFSMW_ROAD_TRIAL_MODS").expect("folder containing street.challengers");
    let detail = std::env::var_os("NFSMW_ROAD_TRIAL_DETAIL").is_some();
    let list = std::env::var("NFSMW_ROAD_TRIAL_DRIVERS").unwrap_or("Kit,Val,Ace".into());
    let car = std::env::var("NFSMW_ROAD_TRIAL_CAR").unwrap_or("CARRERAGT".into());
    for name in list.split(',') {
        road_feed::reset();
        let mut mods = road_trial_mods(root.clone().into());
        assert!(mods.has_command("challenger"), "mod missing: {:?}", mods.rejected());
        let (mut scene, mut renderer) = loaded_world_for(&car);
        scene.set_session_rules(SessionRules { lockstep_streaming: true, ..Default::default() });
        scene.extra.testing.police_off = true;
        scene.tuning.rear_view_mirror = false;
        scene.traffic_manual =
            Some(std::env::var("NFSMW_ROAD_TRIAL_TRAFFIC").ok().and_then(|v| v.parse().ok()).unwrap_or(4));
        equip(&mut scene, &car);
        let reference = reference_run();
        let start = std::env::var("NFSMW_ROAD_TRIAL_START").ok().map(|spec| {
            let v: Vec<f32> = spec.split(',').map(|x| x.parse().unwrap()).collect();
            let net = scene.traffic.as_ref().unwrap().road_graph().0;
            let curve = blackbox_roads::centre_line(net, v[0] as u16, 1);
            let dir = curve.tangent(v[1]).normalize() * v[2];
            let at = crate::scenes::world::space::to_render(curve.position(v[1]).to_array());
            crate::scenes::world::road::Spawn { position: at, heading: (-dir.x).atan2(dir.z) }
        });
        let drive = scene.players.lead_mut().unwrap();
        let package = drive.performance;
        match start {
            Some(at) => drive.respawn_at(at),
            None => drive.respawn_near([2617., -296.], None),
        }
        let mut course = None;
        let mut destination = None;
        let mut requested = false;
        let mut offered = 0;
        let mut ticks = 0u32;
        let mut finished = false;
        let mut tail_ticks = 0;
        let mut latest = [0.; 2];
        let mut stopped = [0u32; 2];
        let mut reset_from = None;
        let mut rejoined = false;
        let mut recovered = false;
        for frame in 0u32..30000 {
            if ticks > 0 && !finished && !reference.is_empty() {
                let (d, speed) = sample_at(&reference, ticks as f32 * STEP);
                if let Some((mut point, fwd)) = scene.trial_point(d) {
                    // The road graph can lie below the collision surface, especially at
                    // a divided highway. Use a through lane for streaming the reference.
                    let lane = point + 3.5 * blackbox_roads::right_of(fwd);
                    if let Some(hit) = crate::scenes::world::drive::drivable_ground_below(
                        scene.residency.collision(),
                        lane.x,
                        lane.z,
                        lane.y + 4.,
                        lane.y - 5.,
                    ) {
                        point = lane;
                        point.y = hit.point[1];
                    }
                    scene.players.lead_mut().unwrap().place_reference(point, fwd, speed);
                }
            }
            let mut input = ActionState::default();
            if reset && ticks == 598 {
                scene.unattended.lend_car(None);
            }
            if reset && ticks == 600 {
                let bindings = crate::input::Bindings::default();
                input.update_for_test(&bindings, &[], &[], false);
                input.update_for_test(&bindings, &[bevy_input::keyboard::KeyCode::KeyR], &[], false);
            }
            mods.frame_start(STEP);
            scene.update(&mut renderer, &input, STEP);
            let state = road_feed::state("street.challengers");
            let report = mods.scene_tick(STEP, 1., false);
            assert_eq!(report.faults, 0);
            match state.phase {
                phase::READY if !requested && frame > 90 => {
                    println!(
                        "trial {name} {car} levels={:?} at {:?}",
                        package.levels,
                        scene.players.lead().unwrap().position()
                    );
                    mods.run_command("challenger", &[name]).unwrap();
                    requested = true;
                }
                phase::CRUISING if state.gap <= 30. => {
                    let mut marks = vec![];
                    scene.race_blips(&mut marks);
                    assert!(marks.iter().any(|b| b.style == crate::hud::CHALLENGER));
                    offered += 1;
                    if reference.is_empty() || state.ahead >= 6.8 || offered >= 420 {
                        mods.run_command("challenger", &["go"]).unwrap();
                    }
                }
                phase::RUNNING if state.countdown > 0. => {
                    assert!(scene.guide.course_map().is_some());
                    assert_eq!(state.progress, [0.; 2]);
                }
                phase::RUNNING => {
                    ticks += 1;
                    let drive = scene.players.lead().unwrap();
                    if reset && ticks == 601 {
                        assert!(drive.pending_reset().is_some(), "R did not schedule a reset");
                        reset_from = Some(state.progress);
                    }
                    if drive.waiting_for_road().is_none()
                        && let Some(before) = reset_from.take()
                    {
                        assert!(drive.sim().unwrap().reset_collision_active());
                        assert_eq!(state.crossed, 0);
                        assert!(state.progress[0] <= before[0] && state.progress[0] >= before[0] - 18.);
                        assert!(state.deviation[0] < 25.);
                        println!("reset {name} {before:?} -> {:?}", state.progress);
                        scene.unattended.lend_car(Some(Autopilot { after_secs: 0., skill: 1. }));
                        rejoined = true;
                    }
                    let current = scene.guide.course_map().expect("fixed course");
                    assert_eq!(&current, course.get_or_insert_with(|| current.clone()));
                    let finish = scene.route_blip().unwrap().position;
                    assert_eq!(finish, *destination.get_or_insert(finish));
                    let mut marks = vec![];
                    scene.race_blips(&mut marks);
                    let arrow = marks.iter().find(|m| m.style == crate::hud::RACER).unwrap();
                    assert!(!marks.iter().any(|b| b.style == crate::hud::CHALLENGER));
                    let nose = scene.traffic.as_ref().unwrap().racer_heading(1).unwrap();
                    assert_eq!(arrow.heading, Some(nose));
                    // Hold a rival at zero cruise speed to exercise the hidden
                    // fallback without depending on a random traffic collision.
                    if reset && ticks > 210 && !recovered {
                        if latest[1] - state.progress[1] > 15. {
                            assert!(state.gap >= 110. && state.crossed == 0);
                            println!("recovered {name} {:?} -> {:?} at gap {}", latest, state.progress, state.gap);
                            recovered = true;
                        }
                        if !recovered {
                            let driver = scene.traffic.as_mut().unwrap().racer_mut(1).unwrap();
                            driver.set_goal(None);
                            driver.set_cruise_speed(0.);
                        }
                    }
                    latest = state.progress;
                    let ai_speed = scene.traffic.as_ref().unwrap().racers().next().unwrap().2;
                    if detail {
                        if ticks.is_multiple_of(60) {
                            let cars = &scene.traffic.as_ref().unwrap().cars;
                            let car = cars.iter().find(|c| c.racer_id() == Some(1)).unwrap();
                            println!("vehicle,{name},{ticks},{} {}", car.race_diagnostic(), car.telemetry_debug());
                        }
                        let me = scene.players.lead().unwrap().sim().unwrap();
                        let (_, ai) = scene.traffic.as_ref().unwrap().racers_driving().next().unwrap();
                        println!(
                            "pace,{name},{ticks},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                            latest[0],
                            latest[1],
                            state.speed,
                            ai_speed,
                            me.gas_pedal(),
                            ai.throttle,
                            me.brake_pedal(),
                            ai.brake,
                            me.steering_input(),
                            ai.steering,
                            me.telemetry().nos_burning,
                            ai.nitrous,
                            ai.skill,
                            ai.catch_up_force,
                            ai.stand_in,
                            ai.target_speed,
                            state.deviation[0],
                            state.deviation[1],
                            ai.gear,
                            ai.wheels_on_ground
                        );
                    }
                    for (i, speed) in [state.speed, ai_speed].into_iter().enumerate() {
                        if ticks > 300 && speed < 4. {
                            stopped[i] += 1;
                        }
                    }
                    if ticks == 1 || ticks.is_multiple_of(900) || state.crossed != 0 {
                        println!(
                            "trial {name} t={:.2} distance={:.0} player={:.0} rival={:.0} lead={:.0} deviation={:.0}/{:.0} crossed={}",
                            ticks as f32 * STEP,
                            state.length,
                            latest[0],
                            latest[1],
                            latest[0] - latest[1],
                            state.deviation[0],
                            state.deviation[1],
                            state.crossed
                        );
                    }
                }
                phase::SAVED => {
                    println!(
                        "trial {name} finish={:.2} lead={:.0} stopped_ticks={stopped:?} {}",
                        ticks as f32 * STEP,
                        latest[0] - latest[1],
                        mods.run_command("challenger", &["status"]).unwrap()
                    );
                    finished = true;
                }
                phase::DEPARTING if finished => {
                    assert!(scene.traffic.as_ref().unwrap().racer_car_index(1).is_some(), "lost driver");
                }
                phase::READY if finished => {
                    println!("trial {name} departed");
                    break;
                }
                phase::BLOCKED if ticks > 0 && !finished => panic!(
                    "trial {name} lost scene at {ticks} {latest:?} request={:?}",
                    scene.players.lead().unwrap().waiting_for_road().is_some()
                ),
                phase::FAILED => panic!("trial {name} could not place the driver or route"),
                _ => {}
            }
            if ticks == 0 {
                assert!(frame < 3500, "trial {name} no start: {:?}", state);
                std::thread::sleep(FRAME_FOR_LOADERS);
            }
            if finished {
                tail_ticks += 1;
                if tail_ticks > 1260 {
                    break;
                }
            }
        }
        assert!(finished && ticks > 0);
        assert!(!reset || (rejoined && recovered));
        scene.close(&mut renderer);
    }
}

/// Drive the reference car at the logged distance over time. Give it collision
/// grace so a guessed lateral position cannot punt the real opponent.
fn reference_run() -> Vec<(f32, f32)> {
    let Some(path) = std::env::var_os("NFSMW_ROAD_TRIAL_REFERENCE") else { return Vec::new() };
    let mut samples = Vec::new();
    for line in std::fs::read_to_string(path).unwrap().lines().skip(1) {
        let row: serde_json::Value = serde_json::from_str(line).unwrap();
        if row.get("result").is_some() {
            continue;
        }
        samples.push((row["seconds"].as_f64().unwrap() as f32, row["player_m"].as_f64().unwrap() as f32));
        if !row["player_finish"].is_null() {
            break;
        }
    }
    assert!(samples.len() >= 2);
    samples
}

fn sample_at(samples: &[(f32, f32)], time: f32) -> (f32, f32) {
    let i = samples.partition_point(|(t, _)| *t < time).clamp(1, samples.len() - 1);
    let (a, x) = samples[i - 1];
    let (b, y) = samples[i];
    let speed = (y - x) / (b - a);
    (x + (time - a) * speed, speed)
}

fn equip(scene: &mut crate::scenes::world::WorldScene, car: &str) {
    if let Some(path) = std::env::var_os("NFSMW_ROAD_TRIAL_SETUP") {
        scene.discover_garage_parts(car).unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        let saved = crate::garage::presets::restore(&text, &scene.garage).unwrap().selection;
        assert_eq!(saved.car, car);
        let physics = scene.physics.car_with_customization(car, saved.performance, &saved.parts).unwrap();
        let driver = scene.players.lead_mut().unwrap();
        driver.set_performance(physics, saved.performance);
        driver.set_tuning(saved.tuning, saved.tuning.normalized().unwrap());
        println!("trial {car} {:?} {:?}", saved.performance, saved.tuning);
    } else {
        let mut package = PerformanceCatalog::read(scene.physics.database(), car).unwrap().maximum();
        if std::env::var_os("NFSMW_ROAD_TRIAL_MID").is_some() {
            for level in &mut package.levels {
                *level = level.div_ceil(2);
            }
        }
        let physics = scene.physics.car_with_performance(car, package).unwrap();
        scene.players.lead_mut().unwrap().set_performance(physics, package);
    }
    scene.unattended.lend_car(Some(Autopilot { after_secs: 0., skill: 1. }));
}

/// Compare a preset on named solo sprints using the same controller as the rolling test.
#[test]
#[ignore = "requires installed data and NFSMW_ROAD_TRIAL_EVENTS, optional NFSMW_ROAD_TRIAL_SETUP preset"]
fn installed_road_run_baseline() {
    let events = std::env::var("NFSMW_ROAD_TRIAL_EVENTS").unwrap();
    let car = std::env::var("NFSMW_ROAD_TRIAL_CAR").unwrap_or("CARRERAGT".into());
    for event in events.split(',') {
        let (mut scene, mut renderer) = loaded_world_for(&car);
        equip(&mut scene, &car);
        scene.queue_race(
            event.to_owned(),
            super::RaceOptions {
                opponents: Some(0),
                traffic: Some(0),
                heat: Some(0),
                catch_up: Some(false),
                ..Default::default()
            },
        );
        let mut finish = None;
        for frame in 0..30000 {
            scene.update(&mut renderer, &ActionState::default(), STEP);
            let Some(engine) = scene.race.as_ref().and_then(|r| r.engine.as_ref()) else {
                assert!(frame < 5000, "{event} failed to load");
                std::thread::sleep(FRAME_FOR_LOADERS);
                continue;
            };
            let me = &engine.racers()[0];
            if frame % 1800 == 0 {
                println!("baseline {event} t={} gate={}", engine.elapsed(), me.progress.reached);
            }
            if me.finished_at.is_some() {
                finish = me.finished_at;
                break;
            }
        }
        println!("baseline {event} {car} finish={finish:?}");
        scene.close(&mut renderer);
        assert!(finish.is_some());
    }
}
