//! Installed pace probe. An external, asset-free player trace controls catch-up and world residency.
use super::installed_tests::loaded_world_for;
use crate::frontend::custom_race::{Mode, settings::Settings};
use crate::input::ActionState;
use crate::scenes::world::race::RaceOptions;
use crate::scenes::world::{drive::STEP, road::Spawn, space};
use crate::settings::{DEFAULT_COP_SHARE, TrafficSettings};
use crate::viewer::Scene;
use glam::Vec3;

mod recorded;
mod roads;

#[derive(serde::Deserialize)]
struct Trace {
    event: String,
    #[serde(default)]
    player_profile: Option<recorded::CapturedCar>,
    #[serde(default)]
    driver: Option<recorded::Commands>,
    #[serde(default)]
    drag_characters: Vec<String>,
    #[serde(default)]
    trace_drag_motion: bool,
    #[serde(default)]
    body_poses: bool,
    #[serde(default)]
    breaker_presses: Vec<f32>,
    #[serde(default)]
    wall_clock: Vec<(f32, f32)>,
    #[serde(default)]
    career: bool,
    #[serde(default)]
    adaptive: i16,
    #[serde(default)]
    pc_gate_count: Option<usize>,
    /// Race times at each checkpoint and lap finish, by driver ID.
    #[serde(default)]
    pc_stamps: std::collections::BTreeMap<usize, Vec<f32>>,
    #[serde(default)]
    traffic: Option<i32>,
    #[serde(default)]
    difficulty: Option<i32>,
    #[serde(default)]
    laps: Option<u32>,
    #[serde(default)]
    catch_up: Option<bool>,
    #[serde(default)]
    finish_time: Option<f32>,
    #[serde(default)]
    grid: Vec<RecordedRacer>,
    #[serde(default)]
    physics_rate_hz: Option<u32>,
    // Race seconds, physics position, physics forward, speed in m/s.
    samples: Vec<(f32, [f32; 3], [f32; 3], f32)>,
}

#[derive(serde::Deserialize)]
struct RecordedRacer {
    id: usize,
    model: String,
    position: [f32; 3],
    forward: [f32; 3],
}

fn spawn(position: [f32; 3], forward: [f32; 3]) -> Spawn {
    Spawn { position: space::to_render(position), heading: (-forward[0]).atan2(forward[2]) }
}

#[test]
#[ignore = "needs installed world and NFSMW_RACER_TRACE player trajectory JSON"]
fn installed_stock_racer_pace_against_a_recorded_player() {
    let paths = std::env::var_os("NFSMW_RACER_TRACE").expect("NFSMW_RACER_TRACE");
    let paths: Vec<_> = std::env::split_paths(&paths).collect();
    assert!(!paths.is_empty());
    for path in paths {
        eprintln!("PACE_TRACE {}", path.display());
        run_trace(&path);
    }
}

fn run_trace(path: &std::path::Path) {
    let trace: Trace = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(trace.samples.len() > 100);
    assert!(trace.samples.windows(2).all(|pair| pair[1].0 > pair[0].0));
    let player_model = trace.grid.iter().find(|r| r.id == 0).map_or("CARRERAGT", |r| r.model.as_str());
    let (mut scene, mut renderer) = loaded_world_for(player_model);
    if trace.career {
        use crate::career::{Career, CareerData, CareerHandle};
        let profile = CareerHandle::default();
        let data = CareerData::cached(&scene.dir).unwrap();
        let mut career = Career::new("Pace", data, &Default::default()).unwrap();
        career.settings.adaptive_bonus = trace.adaptive;
        career.settings.stage = trace.event.split('.').next().unwrap().parse().unwrap();
        profile.set(career);
        profile.begin_play();
        scene.set_career(profile, None);
    }
    if let Some(profile) = &trace.player_profile {
        recorded::configure(&mut scene, profile, player_model);
    }
    if let Some(rate) = trace.physics_rate_hz {
        assert!(matches!(rate, 60 | 144));
        scene.tuning.physics_rate_hz = rate;
    }
    eprintln!("PACE_CADENCE physics_hz={}", scene.tuning.physics_rate_hz);
    scene.set_session_rules(crate::scenes::world::session_rules::SessionRules {
        // Scripted camera slowdowns must not rescale an already clocked trajectory.
        time_scale_allowed: trace.driver.is_some() || !trace.breaker_presses.is_empty(),
        seed: Some(0x6E66_736D_7721),
        ..Default::default()
    });
    let settings = Settings {
        opponents: 6,
        difficulty: 2,
        traffic: 0,
        heat: 0,
        catch_up: trace.catch_up.unwrap_or(true),
        ..Default::default()
    };
    crate::i18n::start(&scene.dir, "en".parse().ok());
    let race = scene
        .gameplay
        .as_ref()
        .unwrap()
        .races
        .iter()
        .find(|race| {
            let event = crate::career::race_event_id(race);
            if event == trace.event {
                return true;
            }
            let label = blackbox_text::label_hash(&format!("TRACKNAME_{}", event.replace('.', "_")));
            race.race_type == Some(nfsmw_data::gameplay::RaceType::Sprint)
                && crate::i18n::game(label).is_some_and(|label| label.eq_ignore_ascii_case(&trace.event))
        })
        .expect("recorded track title");
    let event = crate::career::race_event_id(race);
    let label = blackbox_text::label_hash(&format!("TRACKNAME_{}", event.replace('.', "_")));
    eprintln!(
        "PACE_EVENT {event} name={:?} length={} label={:?}",
        race.name,
        race.params.route_length,
        crate::ui::Text::Game(label).resolve()
    );
    let name = race.name.clone();
    let mut options = match trace.career {
        true => RaceOptions { career: true, ..Default::default() },
        false => settings.race_options(race.race_type.and_then(Mode::of).expect("custom race mode")),
    };
    if !trace.career && trace.laps.is_some() {
        options.laps = trace.laps;
    }
    if trace.traffic.is_some() {
        options.traffic = trace.traffic;
    }
    if trace.difficulty.is_some() {
        options.difficulty = trace.difficulty;
    }
    if !trace.career && !trace.grid.is_empty() {
        options.opponents = Some(trace.grid.len() - 1);
    }
    let start = race.start.unwrap().position;
    let dist = start.distance(Vec3::from(trace.samples[0].1));
    eprintln!(
        "PACE_START authored={start:?} delta={dist:.2} gates={} traffic={}",
        race.checkpoints.len(),
        race.params.traffic_level
    );
    if trace.career {
        scene.prepare_career_car(&mut renderer, &name).unwrap();
        // A bare scene has no police share: the patrols that join a race's chase would never come.
        let traffic = TrafficSettings { cop_share: DEFAULT_COP_SHARE, ..scene.traffic_setting };
        scene.apply_traffic_setting(traffic);
    }
    scene.start_race(&name, options).unwrap();
    if !trace.drag_characters.is_empty() {
        scene.traffic.as_mut().unwrap().replay_drag_characters(&trace.drag_characters);
    }
    // Use the physical grid for the identity check. A high marker above
    // the course can be well outside the car's ground placement range.
    let anchor = scene.race.as_ref().unwrap().plan[0].spawn.position;
    let grid_gap = anchor.distance(space::to_render(trace.samples[0].1));
    assert!(grid_gap < 80.0, "wrong event grid, {grid_gap} m from recording");
    let opponents = scene.race.as_ref().unwrap().plan.len() - 1;
    assert!((1..=6).contains(&opponents));
    if !trace.grid.is_empty() {
        let session = scene.race.as_mut().unwrap();
        assert_eq!(session.plan.len(), trace.grid.len());
        for recorded in &trace.grid {
            if let Some(slot) = session.plan.iter().find(|r| r.grid_slot == recorded.id) {
                let delta = slot.spawn.position - space::to_render(recorded.position);
                eprintln!("PACE_SLOT id={} xy_gap={}", recorded.id, delta.x.hypot(delta.y));
            }
        }
        for recorded in &trace.grid {
            let plan = &mut session.plan[recorded.id];
            plan.spawn = spawn(recorded.position, recorded.forward);
            if recorded.id == 0 {
                assert_eq!(recorded.model, player_model);
                continue;
            }
            plan.model = Some(recorded.model.clone());
            plan.tried.clear();
            scene.traffic.as_mut().unwrap().request_racer_model(&recorded.model);
        }
        scene.players.lead_mut().unwrap().place_exactly(session.plan[0].spawn, 0.0);
    }
    let input = ActionState::default();
    let mut started = false;
    for _ in 0..20_000 {
        if let Some(driver) = &trace.driver {
            driver.stage(&mut scene);
        }
        scene.update(&mut renderer, &input, STEP);
        if scene
            .race
            .as_ref()
            .and_then(|r| r.engine.as_ref())
            .is_some_and(|r| r.phase() == blackbox_race::Phase::Racing)
        {
            started = true;
            break;
        }
    }
    assert!(started);
    let engine = scene.race.as_ref().unwrap().engine.as_ref().unwrap();
    assert_eq!(engine.racers().len(), opponents + 1);
    eprintln!("PACE_PERCENT {:?}", engine.racers().iter().map(|racer| racer.percent).collect::<Vec<_>>());
    if let Some(count) = trace.pc_gate_count {
        let course = engine.course();
        assert_eq!(course.checkpoints.len() + usize::from(course.finish.is_some()), count);
    }
    let player = scene.players.lead().unwrap().ai_body().position;
    assert!(player.distance(Vec3::from(trace.samples[0].1)) < 50.0, "trace must start on this course");
    eprintln!("PACE_COURSE {:?}", engine.course().checkpoints);
    roads::log(&scene);
    eprintln!("PACE_GRID {:?}", scene.race.as_ref().unwrap().plan);
    eprintln!("PACE_PLAYER_RATING {}", scene.race.as_ref().unwrap().player_top_speed_rating);
    for id in 1..=opponents {
        let racer = scene.traffic.as_mut().unwrap().racer_mut(id).unwrap();
        eprintln!(
            "PACE_LIMITS id={id} own={:?} player={:?} limits={:?} nos_timer={}",
            racer.performance, racer.player, racer.limits, racer.nitrous_timer.seconds
        );
    }
    if trace.trace_drag_motion {
        recorded::lanes(&scene, &trace.samples);
    }
    if let Some(driver) = &trace.driver {
        driver.drive(&mut scene, &mut renderer);
        return;
    }
    let mut cursor = 0;
    let mut paused_updates = 0;
    let mut pending_placements = 0;
    let mut advanced_updates = 0_usize;
    let mut severe_losses = vec![0_u32; opponents];
    let mut previous_speeds = vec![0.0_f32; opponents];
    let mut physics_frames = vec![0_u32; opponents];
    let mut stand_in_frames = vec![0_u32; opponents];
    let mut last_logged = -1;
    let mut key = 0;
    let mut seen_drag = std::collections::BTreeSet::new();
    let end = match trace.finish_time {
        Some(_) => trace.samples.last().unwrap().0,
        None => trace.samples.last().unwrap().0.min(120.0),
    };
    for _ in 0..30_000 {
        let before = scene.race.as_ref().unwrap().engine.as_ref().unwrap().elapsed();
        let time = before;
        if time >= end || scene.race.as_ref().unwrap().engine.as_ref().unwrap().racers()[0].done() {
            break;
        }
        while cursor + 2 < trace.samples.len() && trace.samples[cursor + 1].0 < time {
            cursor += 1;
        }
        let (a, b) = (&trace.samples[cursor], &trace.samples[cursor + 1]);
        let fraction = ((time - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        let position = Vec3::from(a.1).lerp(Vec3::from(b.1), fraction);
        let forward = Vec3::from(a.2).lerp(Vec3::from(b.2), fraction);
        let player = scene.players.lead_mut().unwrap();
        let speed = a.3 + (b.3 - a.3) * fraction;
        if trace.body_poses {
            // The samples describe the body, not a road marker. Ground placement can change its height
            // and interrupt the Speedbreaker meter during a collision replay.
            let sim = player.sim_mut().unwrap();
            sim.place_kinematic(position - Vec3::Y * sim.ride_lift(), forward, speed);
            let pressed = trace.breaker_presses.get(key).is_some_and(|&t| time >= t);
            key += usize::from(pressed);
            player.set_remote_input(Some(crate::scenes::world::drive::DriveInput {
                speedbreaker: pressed,
                ..Default::default()
            }));
        } else {
            player.place_exactly(spawn(position.to_array(), forward.to_array()), speed);
        }
        // The run is faster than the clock: without this the rivals outrun the disk and drive as stand-ins.
        let limit = std::time::Duration::from_secs(5);
        crate::scenes::world::net::host::settle_streaming(&mut scene, &mut renderer, limit);
        scene.update(&mut renderer, &input, STEP);
        let engine = scene.race.as_ref().unwrap().engine.as_ref().unwrap();
        if (time * 6.0).fract() < 0.103 {
            let race = scene.race.as_ref().unwrap();
            eprintln!(
                "PCT t={time:.4} length={:?} pct={:?}",
                race.route.as_ref().map(|r| r.length),
                engine.racers().iter().map(|r| r.percent).collect::<Vec<_>>()
            );
        }
        paused_updates += usize::from(engine.elapsed() == before);
        advanced_updates += usize::from(engine.elapsed() > before);
        pending_placements += usize::from(scene.players.lead().unwrap().waiting_for_road().is_some());
        for car in &scene.traffic.as_ref().unwrap().cars {
            if car.is_drag_traffic() && seen_drag.insert(car.key()) {
                eprintln!(
                    "DRAG_ENTRY {} {} {:?} {:?} {}",
                    engine.elapsed(),
                    car.name,
                    car.physics_position(),
                    car.physics_forward(),
                    car.speed()
                );
            }
            if trace.trace_drag_motion && car.is_drag_traffic() && advanced_updates.is_multiple_of(6) {
                if let Some(trailer) = car.trailer() {
                    eprintln!(
                        "DRAG_TRAILER {} {} {:?} {}",
                        engine.elapsed(),
                        car.key(),
                        trailer.physics_position(),
                        trailer.is_hitched()
                    );
                }
                eprintln!(
                    "DRAG_BODY {} {} {} {:?} {:?} {}",
                    engine.elapsed(),
                    car.key(),
                    car.name,
                    car.physics_position(),
                    car.physics_forward(),
                    car.speed()
                );
            }
            let Some(id) = car.racer_id() else { continue };
            let speed = car.race_speed();
            severe_losses[id - 1] +=
                u32::from(previous_speeds[id - 1] > 15.0 && previous_speeds[id - 1] - speed > 10.0);
            if previous_speeds[id - 1] - speed > 2.0 {
                let at = car.physics_position();
                let near: Vec<_> = scene
                    .traffic
                    .as_ref()
                    .unwrap()
                    .cars
                    .iter()
                    .filter(|other| other.key() != car.key() && other.physics_position().distance(at) < 12.0)
                    .map(|other| (other.name.clone(), other.is_police(), other.physics_position() - at, other.speed()))
                    .collect();
                eprintln!(
                    "PACE_HIT t={time:.2} id={id} at={at:.1} speed={:.1}->{speed:.1} near={near:.1?}",
                    previous_speeds[id - 1]
                );
            }
            previous_speeds[id - 1] = speed;
            match car.race_uses_physics() {
                true => physics_frames[id - 1] += 1,
                false => stand_in_frames[id - 1] += 1,
            }
        }
        let fine = time < 3.0 || (7.5..13.0).contains(&time);
        let slot = if fine { (time * 10.0) as i32 } else { time as i32 * 10 };
        if slot == last_logged {
            continue;
        }
        last_logged = slot;
        let traffic = scene.traffic.as_ref().unwrap();
        let (waiting, next) = (traffic.cop_requests_waiting(), traffic.next_cop_diagnostic(position));
        eprintln!("PACE_NEXT t={time:.2} waiting={waiting} {next}");
        let engine = scene.race.as_ref().unwrap().engine.as_ref().unwrap();
        for car in &scene.traffic.as_ref().unwrap().cars {
            let Some(id) = car.racer_id() else { continue };
            eprintln!("PACE t={time:.2} id={id} progress={} {}", engine.racers()[id].percent, car.race_diagnostic());
            eprintln!("PACE_POWER t={time:.2} id={id} {}", car.race_power_diagnostic());
        }
        let traffic = scene.traffic.as_ref().unwrap();
        let cops: Vec<_> = traffic
            .cars
            .iter()
            .filter(|car| car.is_police())
            .map(|car| (car.physics_position(), car.speed(), car.is_cop(), car.is_fleeing()))
            .collect();
        eprintln!(
            "PACE_COPS t={time:.2} chase={} heat={:.2} {cops:.1?} waiting={}",
            traffic.is_pursuing(),
            traffic.heat_value(),
            traffic.cop_requests_waiting()
        );
        for id in 1..=opponents {
            // A wrecked racer leaves the world after a while.
            let Some(state) = scene.traffic.as_mut().unwrap().racer_mut(id) else { continue };
            eprintln!(
                "PACE_GLUE t={time:.2} id={id} base={} glue={} cheat={}",
                state.base_skill,
                state.glue,
                state.cheat()
            );
        }
    }
    let engine = scene.race.as_ref().unwrap().engine.as_ref().unwrap();
    let wall_time = advanced_updates as f32 * STEP;
    let external = if trace.wall_clock.is_empty() {
        wall_time
    } else {
        let stamps = &trace.wall_clock;
        let next = stamps.partition_point(|s| s.0 <= wall_time).clamp(1, stamps.len() - 1);
        let (a, b) = (stamps[next - 1], stamps[next]);
        a.1 + (wall_time - a.0) * (b.1 - a.1) / (b.0 - a.0)
    };
    eprintln!(
        "PACE_CLOCK external={external} elapsed={} paused_updates={paused_updates} pending_placements={pending_placements}",
        engine.elapsed()
    );
    eprintln!("PACE_FINAL {:?}", engine.racers());
    eprintln!(
        "PACE_RESULT {}",
        serde_json::json!({
            "event":event, "career": trace.career, "catch_up":scene.race.as_ref().unwrap().catch_up,
            "elapsed": engine.elapsed(), "native_human_finish": trace.finish_time,
            "human_finished": engine.racers()[0].finished_at.is_some(),
            "human_totalled": engine.racers()[0].totalled,
            "severe_speed_losses": severe_losses, "physics_frames": physics_frames, "stand_in_frames": stand_in_frames,
            "racers": engine.racers().iter().enumerate().map(|(id, racer)| serde_json::json!({
                "id": id, "percent": racer.percent, "finished_at": racer.finished_at,
                "checkpoints": racer.checkpoint_times,
                "projected": (racer.percent > 0.0).then(|| engine.elapsed() * 100.0 / racer.percent)
            })).collect::<Vec<_>>()
        })
    );
    assert!((engine.elapsed() - external).abs() < 0.1, "trace must follow the simulated race clock");
    if let Some(stamps) = trace.pc_stamps.get(&0) {
        let count = trace.pc_gate_count.expect("checkpoint times require a gate count");
        assert!(count > 0);
        // Lap finishes have separate clocks. The player supplies the same
        // sampled path, so every intermediate crossing should agree within
        // sampling and physics-step rounding, regardless of the AI's finish.
        let expected: Vec<_> =
            stamps.iter().enumerate().filter(|(index, _)| (index + 1) % count != 0).map(|(_, time)| *time).collect();
        let actual = &engine.racers()[0].checkpoint_times;
        assert_eq!(actual.len(), expected.len());
        for (index, (&time, native)) in actual.iter().zip(expected).enumerate() {
            assert!((time - native).abs() <= 2.0 * STEP, "{event} player gate {index}: {time} vs {native}");
        }
    }
    if let Some(finish_time) = trace.finish_time {
        assert!(engine.racers()[0].done(), "the recorded player must cross the actual finish gate");
        assert!((engine.elapsed() - finish_time).abs() < 0.5, "finish continuation must stay bounded");
    }
}

#[test]
#[ignore = "needs installed career event grid, opponents, road network and world collision"]
fn installed_circuit_grid_stages_above_the_road() {
    // A race start near a section boundary used to strand the player while
    // switching from free roam to the standing grid.
    for career in [true, false] {
        let (mut scene, mut renderer) = loaded_world_for("CARRERAGT");
        let event = "6.1.1";
        let options = RaceOptions { career, ..Default::default() };
        scene.start_race(event, options).expect("circuit");
        let input = ActionState::default();
        for _ in 0..20_000 {
            scene.update(&mut renderer, &input, STEP);
            if scene
                .race
                .as_ref()
                .and_then(|s| s.engine.as_ref())
                .is_some_and(|e| e.phase() == blackbox_race::Phase::Racing)
            {
                break;
            }
        }
        let session = scene.race.as_ref().expect("the circuit should still be active");
        let player = scene.players.lead().unwrap();
        let start = session.plan[0].spawn;
        eprintln!(
            "event={event} career={career} start={start:?} player={:?} pending={:?}",
            player.position(),
            player.waiting_for_road()
        );
        assert!(player.waiting_for_road().is_none(), "start marker did not resolve");
        let engine = session.engine.as_ref().expect("grid should load");
        assert_eq!(engine.phase(), blackbox_race::Phase::Racing);
        assert!(engine.racers().len() > 1);
    }
}
