//! The NIS shell race of the prologue (16.8.1) in the installed world, headless: its scene `EndingNis03` drives the
//! player on `car1` and the two racers the race lists on `car2` and `car3`, and the scene's own fade to black
//! (`BLACK_FADE_OUT.fng`, `15_OUT`) leaves the screen black when it ends. Needs the game (set `NFSMW_GAME_DIR`).

use game_install::GameDir;

use super::drive::STEP;
use super::nis::NisKind;
use super::race::RaceOptions;
use super::{DriveOptions, Options, WorldScene};
use crate::app::test_backend::NullBackend;
use crate::input::ActionState;
use crate::scenes::world::effects::smoke_body::DAYLIGHT;
use crate::viewer::Scene;

#[test]
#[ignore = "needs the installed game, the road network and world collision; set NFSMW_GAME_DIR"]
fn the_nis_shell_scene_drives_its_listed_racers_and_ends_black() {
    let (mut scene, mut renderer) = prologue_world();
    let input = ActionState::default();
    let mut step = |scene: &mut WorldScene| {
        scene.update(&mut renderer, &input, STEP);
        // Scene traffic is requested after the racers link. A headless replay can outrun the asset worker.
        if !scene.nis.cop_waiting().is_empty() {
            super::ai::load_requested(scene, &mut renderer, true, true);
        }
    };
    let mut frames = 0;
    // Started directly: the queue would also build the career's car, which needs a loaded profile.
    let started = scene.start_race("16.8.1", RaceOptions { career: true, ..Default::default() });
    started.expect("the NIS shell race starts");
    let linked = loop {
        step(&mut scene);
        frames += 1;
        assert!(
            frames < 40_000,
            "EndingNis03 never linked its cars: race {:?}, queued {:?}, {}",
            scene.race.as_ref().map(|race| (&race.name, race.plan.len())),
            scene.queued_race.as_ref().map(|(query, _)| query),
            scene.nis.status()
        );
        if scene.nis.playing_name() == Some("EndingNis03") && !scene.nis.needs_links() {
            break scene.nis.car_spots();
        }
    };
    assert_eq!(scene.nis.playing_kind(), Some(NisKind::Ending));
    let traffic = scene.traffic.as_ref().expect("the road network");
    for racer in [1, 2] {
        let index = traffic.racer_car_index(racer).unwrap_or_else(|| panic!("racer {racer} is on the road"));
        assert!(
            linked.iter().any(|(target, _)| *target == super::nis::Target::Traffic(index)),
            "racer {racer} drives a channel of the scene"
        );
    }
    let mut braking = false;
    let mut first = None;
    let mut last = None;
    while scene.nis.is_playing() {
        step(&mut scene);
        frames += 1;
        assert!(frames < 80_000, "EndingNis03 never ended");
        let Some(t) = scene.nis.scene_time() else { continue };
        // Its animation slows and reverses during the release. The car crosses the junction under physics.
        if (4.4..6.1).contains(&t) {
            let traffic = scene.traffic.as_ref().unwrap();
            let wagon = scene
                .nis
                .linked_cars()
                .into_iter()
                .find(|&i| traffic.scene_model_name(i).is_some_and(|s| s.eq_ignore_ascii_case("trafstwag")))
                .expect("the released station wagon");
            let at = traffic.car_render_pose(wagon).unwrap().position;
            first.get_or_insert(at.x);
            if let Some(previous) = last {
                assert!(at.x >= previous - 0.01, "wagon reversed at {t} from {previous} to {}", at.x);
            }
            last = Some(at.x);
        }
        if !braking && (7.8..8.0).contains(&t) {
            let drive = scene.players.lead_mut().unwrap();
            assert!(drive.lamp_source().3.brake_surfaces_on(), "the BMW locks both axles");
            if drive.effects.can_emit_smoke() {
                let pose = drive.render_pose();
                assert!(!drive.effects.build(pose.position, glam::Vec3::X, &DAYLIGHT).particles.is_empty());
            }
            braking = true;
        }
    }
    assert!(braking, "the scene reached the braking shot");
    let distance = last.unwrap() - first.unwrap();
    assert!((20.0..32.0).contains(&distance), "wagon travelled {distance} m");
    assert_eq!(scene.screen_fade.alpha(), 1.0, "the scene's fade to black holds after it");
}

/// A renderer-free world with the authored prologue BMW already loaded.
fn prologue_world() -> (WorldScene, NullBackend) {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR")).unwrap();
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
    let input = ActionState::default();
    let mut step = |scene: &mut WorldScene| scene.update(&mut renderer, &input, STEP);
    // A null renderer can run thousands of frames before the asset worker gets its turn.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !scene.ready() {
        step(&mut scene);
        assert!(std::time::Instant::now() < deadline, "the world never loaded");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    (scene, renderer)
}

#[test]
#[ignore = "needs the installed prologue cars and road; reports the second Razor launch through the world race path"]
fn installed_second_razor_launch_through_world() {
    use crate::scenes::world::session_rules::SessionRules;

    let (mut scene, mut renderer) = prologue_world();
    let rules = scene.session_rules();
    scene.set_session_rules(SessionRules { race_screens: false, ..rules });
    // Route the race through the actual forced-car preparation.
    assert!(scene.queue_career_event("16.2.1"));
    let mut input = ActionState::default();
    input.update_for_test(&crate::input::Bindings::default(), &[bevy_input::keyboard::KeyCode::ArrowUp], &[], false);
    let mut green = false;
    let mut five = false;
    for _ in 0..20_000 {
        scene.update(&mut renderer, &input, STEP);
        let Some(race) = scene.race.as_ref() else { continue };
        assert_eq!(race.event, "16.2.1");
        let Some(engine) = race.engine.as_ref() else { continue };
        if engine.phase() != blackbox_race::Phase::Racing {
            continue;
        }
        let traffic = scene.traffic.as_ref().expect("race traffic world");
        let (_, _, speed) = traffic.racers().find(|(id, ..)| *id == 1).expect("Razor's car");
        let (_, driver) = traffic.racers_driving().find(|(id, _)| *id == 1).expect("Razor's controls");
        let elapsed = engine.elapsed();
        if !green {
            let player = scene.players.lead().unwrap();
            let vehicle = player.sound_car.as_deref().expect("forced story vehicle");
            let spec = &scene.physics.car(vehicle).unwrap().spec;
            let hp =
                *spec.engine.torque.last().unwrap() * spec.engine.max_rpm / 5252.0 * (1.0 + spec.induction.high_boost);
            assert!((hp - 323.78).abs() < 0.1, "the story car and the unrestricted BMW have different engines");
        }
        if !green || (!five && elapsed >= 5.0) {
            eprintln!(
                "Razor t={elapsed:.3} s speed={speed:.2} m/s rpm={:.0} gear={} gas={:.2} brake={:.2} target={:.2} torque={:.0}",
                driver.rpm, driver.gear, driver.throttle, driver.brake, driver.target_speed, driver.drive_torque
            );
        }
        green = true;
        if !five && elapsed >= 5.0 {
            // The PC launch reached 30.86 m/s at 4.92 s, requesting 31.05.
            // Leave room for staging phase, profile bonus and driver input.
            assert!((speed - 30.86).abs() < 4.0, "Razor at five seconds: {speed} m/s");
            assert!((driver.target_speed - 31.05).abs() < 3.0, "unexpected target speed: {}", driver.target_speed);
            assert!(!driver.stand_in, "Razor must still be using full physics at five seconds");
            five = true;
        }
        if five && let Some(gate1) = engine.racers()[1].checkpoint_times.first() {
            eprintln!("Razor gate 1: {gate1:.3} s");
            break;
        }
        if elapsed >= 30.0 {
            eprintln!("Razor gate 1: not reached in this straight-throttle fixture");
            break;
        }
    }
    assert!(green && five, "the production world must reach GO and five seconds of racing");
}

#[test]
#[ignore = "requires installed prologue cars and scene data"]
fn installed_opening_keeps_the_evening_sun() {
    let (mut scene, mut renderer) = prologue_world();
    scene.queue_race("16.1.0".into(), RaceOptions { career: true, traffic: Some(0), ..Default::default() });
    let input = ActionState::default();
    let mut previous = 1.0;
    for _ in 0..40_000 {
        scene.update(&mut renderer, &input, STEP);
        scene.stop_story_movie();
        if !scene.nis.cop_waiting().is_empty() {
            super::ai::load_requested(&mut scene, &mut renderer, true, true);
        }
        let Some(time) = scene.nis.scene_time() else { continue };
        let phase = scene.day.sun_phase();
        assert!((0.9..=previous).contains(&phase), "sun phase {previous} to {phase} at {time} s");
        assert!(!scene.day.has_story_overcast());
        previous = phase;
        if time >= 40.0 {
            assert!(phase < 0.93, "the race clock advances through all six lighting cues");
            return;
        }
    }
    panic!("the opening never reached the last lighting cue");
}

#[test]
#[ignore = "requires installed prologue cars and scene data"]
fn installed_released_prologue_racers_rejoin_their_channels() {
    let (mut scene, mut renderer) = prologue_world();
    scene.queue_race("16.1.0".into(), RaceOptions { career: true, traffic: Some(0), ..Default::default() });
    let mut released = [false; 2];
    let mut rejoined = [false; 2];
    let mut previous = None;
    let mut peak_roll = [0.0_f32; 2];
    let mut damage = OpeningDamage::default();
    scene.set_vehicle_effects(true, false);
    scene.scene_set_spark_style(crate::settings::SparkStyle::Enhanced);
    scene.tuning.spark_tuning.impact = 200;
    scene.tuning.spark_tuning.scrape = 200;
    let mut rolling = false;
    let mut moving_steps = 0;
    let input = ActionState::default();
    for _ in 0..40_000 {
        scene.update(&mut renderer, &input, STEP);
        // Only the opening movie precedes the in-world scene in this race.
        scene.stop_story_movie();
        if !scene.nis.cop_waiting().is_empty() {
            super::ai::load_requested(&mut scene, &mut renderer, true, true);
        }
        let Some(now) = scene.nis.capture_now() else { continue };
        if !now.name.eq_ignore_ascii_case("IntroNisDD") {
            continue;
        }
        damage.observe(
            &mut scene,
            now.scene_time,
            now.channels.iter().filter_map(|ch| {
                let super::nis::Target::Spawned(index) = ch.target? else { return None };
                Some((ch.slot, index))
            }),
        );
        if now.scene_time < 36.8 {
            continue;
        }
        for ch in &now.channels {
            let Some(target) = ch.target else { continue };
            let pose = match target {
                super::nis::Target::Player => scene.players.lead().unwrap().render_pose(),
                super::nis::Target::Traffic(i) | super::nis::Target::Spawned(i) => {
                    scene.traffic.as_ref().unwrap().car_render_pose(i).unwrap()
                }
            };
            let at = pose.position;
            assert!(at.is_finite() && pose.rotation.is_finite());
            if now.scene_time < 38.7
                && let Some(i) = [9, 13].iter().position(|&slot| slot == ch.slot)
            {
                let left = pose.rotation * glam::Vec3::Y;
                let up = pose.rotation * glam::Vec3::Z;
                let roll = left.z.atan2(up.z).to_degrees();
                peak_roll[i] = peak_roll[i].max(roll.abs());
            }
            if ch.slot == 1 && (39.5..41.0).contains(&now.scene_time) {
                let (motion, _) = scene.nis.car_motion(target).unwrap();
                assert!(motion.attached && !motion.locked(true), "stale rear lock at {}", now.scene_time);
                rolling = true;
            }
            if now.frame % 3 == 0 {
                eprintln!("release {:.5} {} {} {} {}", now.scene_time, ch.slot, at.x, at.y, at.z);
            }
            if ch.slot >= 2 {
                continue;
            }
            if ch.motion == Some("detached_physics") {
                released[ch.slot] = true;
                // The rival is already moving in this slow-motion shot. At 60 fps some
                // frames have no physics step, but the drawn car must still advance.
                if ch.slot == 1
                    && (37.86..38.04).contains(&now.scene_time)
                    && let Some(last) = previous.replace(at)
                {
                    assert!(at.distance(last) > 0.01, "held rival at {}", now.scene_time);
                    moving_steps += 1;
                }
            } else if released[ch.slot] && ch.motion == Some("attached") {
                rejoined[ch.slot] = true;
            }
        }
        if now.scene_time > 42.8 {
            break;
        }
    }
    eprintln!("peak absolute roll of cop2 and cop6 in degrees {peak_roll:?}");
    eprintln!("opening damage {damage:?}");
    assert!(damage.intersection > 0, "the first intersection must leave damage on a police car");
    assert!(damage.cruiser_before > 0, "the cruiser must carry damage into the turn");
    assert!(damage.missing_hood, "the cruiser must lose its hood before the pile-up");
    assert!(damage.sparks > 0 && damage.last_spark > 37.7, "the spark fan must outlast the first impact");
    assert!(rolling, "sampled the straight after reattachment");
    assert_eq!(released, [true; 2]);
    assert_eq!(rejoined, [true; 2]);
    assert!(moving_steps >= 10, "sampled only {moving_steps} moving steps");
}

#[derive(Debug, Default)]
struct OpeningDamage {
    sparks: usize,
    last_spark: f32,
    cruiser_before: usize,
    missing_hood: bool,
    intersection: usize,
}

impl OpeningDamage {
    fn observe(&mut self, scene: &mut WorldScene, time: f32, cars: impl Iterator<Item = (usize, usize)>) {
        let Some(traffic) = scene.traffic.as_mut() else { return };
        if !(9.5..12.4).contains(&time) && !(36.6..38.8).contains(&time) {
            return;
        }
        if (37.2..37.9).contains(&time) {
            let count = scene.impact_fx.wall.live_sparks();
            self.sparks = self.sparks.max(count);
            if count > 0 {
                self.last_spark = time;
            }
            assert_eq!(scene.impact_fx.wall.tuning.impact, 200);
        }
        for (slot, index) in cars {
            let Some(sim) = traffic.nis_sim(index) else { continue };
            let Some(events) = &sim.events else { continue };
            assert!(events.pending_hits().is_empty(), "undelivered damage on slot {slot} at {time}");
            if !sim.collision_role.cop {
                continue;
            }
            let zones = events.source_levels().iter().filter(|&&level| level > 0).count();
            if time < 12.4 {
                self.intersection = self.intersection.max(zones);
                continue;
            }
            // cop2 is the leading cruiser in the turn.
            if slot == 9 && time < 37.0 {
                self.cruiser_before = self.cruiser_before.max(zones);
                self.missing_hood |=
                    events.hidden_slots.iter().any(|&i| nfsmw_data::car::LAYOUT.slots[i].name == "DAMAGE_HOOD");
            }
        }
    }
}

#[test]
#[ignore = "requires installed career grid, time card and scene data, no renderer"]
fn installed_bull_followup_covers_the_grid_through_the_time_card() {
    let (mut scene, mut renderer) = prologue_world();
    scene.queue_race("16.1.1".into(), RaceOptions { career: true, ..Default::default() });
    let mut queued = 0;
    let mut card = 0;
    for _ in 0..20_000 {
        scene.update(&mut renderer, &ActionState::default(), STEP);
        if scene.race_staging() {
            assert!(scene.covers_world_audio());
            queued += 1;
            assert_eq!(card, 0);
            std::thread::sleep(std::time::Duration::from_millis(1));
            continue;
        }
        let hud = scene.hud_state().expect("world HUD");
        if hud.message_card {
            assert!(scene.covers_world_audio());
            assert!(!hud.visible);
            assert!(scene.fullscreen().is_some_and(|p| p.rgba == Some(vec![0, 0, 0, 255])));
            card += 1;
            continue;
        }
        assert!(scene.nis.is_playing() || scene.clip_playing(), "uncovered grid after {card} card frames");
        if scene.nis.is_loading() {
            assert!(scene.covers_world_audio());
            assert!(scene.fullscreen().is_some());
        }
        break;
    }
    assert!(queued > 0 && card > 30, "staging {queued} frames, card {card}");
    assert!(scene.nis.is_playing() || scene.clip_playing());
    scene.close(&mut renderer);
}
