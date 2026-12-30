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
            mods.frame_start(STEP);
            scene.update(&mut renderer, &ActionState::default(), STEP);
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
                    offered += 1;
                    if reference.is_empty() || state.ahead >= 6.8 || offered >= 420 {
                        mods.run_command("challenger", &["go"]).unwrap();
                    }
                }
                phase::RUNNING => {
                    ticks += 1;
                    let current = scene.guide.course_map().expect("fixed course");
                    assert_eq!(&current, course.get_or_insert_with(|| current.clone()));
                    let finish = scene.route_blip().unwrap().position;
                    assert_eq!(finish, *destination.get_or_insert(finish));
                    let mut marks = vec![];
                    scene.race_blips(&mut marks);
                    let arrow = marks.iter().find(|m| m.style == crate::hud::RACER).unwrap();
                    let nose = scene.traffic.as_ref().unwrap().racer_heading(1).unwrap();
                    assert_eq!(arrow.heading, Some(nose));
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
