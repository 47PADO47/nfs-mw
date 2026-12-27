use super::*;

#[test]
fn the_event_sequence_fires_tags_when_entering_camera_keys() {
    let mut nis = three_camera_cuts();
    assert_eq!(nis.advance(0.0), [NisEvent::CellCall(13)]);
    assert!(nis.advance(SETTLE_SECS + 0.5).is_empty());
    assert_eq!(nis.advance(0.26), [NisEvent::CellCall(11)]);
    assert!(nis.advance(0.25).is_empty(), "the camera remains on the same key");
}

#[test]
fn crossing_several_keys_selects_only_the_destination_cut() {
    let mut nis = three_camera_cuts();
    assert_eq!(nis.advance(0.0), [NisEvent::CellCall(13)]);
    assert_eq!(nis.advance(SETTLE_SECS + 1.55), [NisEvent::CellCall(13)]);
    assert!(nis.advance(0.25).is_empty(), "the skipped key does not play later");
}

#[test]
fn only_a_key_that_starts_another_shot_cuts_the_picture() {
    let mut camera = track(3.0, 0);
    let first = camera.keys[0].clone();
    let joined = Key { time: 0.25, eye: [first.eye[1]; 2], look: [first.look[1]; 2], ..first.clone() };
    let mut away = Key { time: 0.5, ..joined.clone() };
    away.eye = away.eye.map(|[x, y, z]| [x + 50.0, y, z]);
    camera.keys.extend([joined, away]);
    let mut nis = NisPlayer::default();
    nis.start(Plan { camera: Some(camera), ..plan("IntroNis05", NisKind::Intro) }).unwrap();
    nis.advance(0.1);
    assert!(nis.take_cut(), "the scene begins");
    nis.advance(1.0);
    assert!(!nis.take_cut(), "the next key goes on with the shot");
    nis.advance(0.5);
    assert!(nis.take_cut(), "the third key is another shot");
    nis.advance(0.5);
    assert!(!nis.take_cut(), "a cut is one frame");
}

fn three_camera_cuts() -> NisPlayer {
    let mut plan = plan("IntroNis05", NisKind::Intro);
    let mut camera = track(3.0, 0);
    for time in [0.25, 0.5] {
        camera.keys.push(Key { time, ..camera.keys[0].clone() });
    }
    plan.camera = Some(camera);

    let mut package = sequence();
    let action = package.actions.get_mut(&40).unwrap();
    action.tags.insert(blackbox_attrib::vlt_hash("ICECut0"), 101);
    action.tags.insert(blackbox_attrib::vlt_hash("ICECut1"), 102);
    action.tags.insert(blackbox_attrib::vlt_hash("ICECut2"), 101);
    action.times.clear();
    let mut nis = NisPlayer::default();
    nis.start_with_cars(plan, Vec::new(), Some(Arc::new(package)), Characters::default()).unwrap();
    nis.end_city_wait();

    nis
}

#[test]
#[ignore = "needs installed NIS camera tracks and event bundles; set NFSMW_GAME_DIR"]
fn installed_nis_lighting_follows_the_authored_camera_cuts() {
    use nfsmw_data::nis::{CameraLibrary, NisBundle};

    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let library = CameraLibrary::load(&dir).unwrap();
    for (name, expected, overcast) in [
        (
            "IntroNisDD",
            &[
                (0.08667, 0.184358, 1.0, 4.319767),
                (12.599, 0.254335, 1.0, 6.062197),
                (14.749, 0.254335, 1.0, 3.702657),
                (18.275, 0.231214, 1.0, 4.900579),
                (23.263, 0.184358, 1.0, 4.319767),
                (39.001, 0.184358, 1.0, 4.365774),
            ][..],
            0.096648,
        ),
        ("IntroNis10", &[(0.0, 0.022346, 0.0, 0.290406), (14.98667, 0.022346, 1.0, 3.28)][..], 0.13352),
    ] {
        let bundle = NisBundle::load(&dir, name).unwrap();
        let camera = library.track(name, 0).expect("the scene's camera");
        let origin = Anchor::facing(Vec3::ZERO, 0);
        let plan = Plan::new(name, &bundle.scene, Some(camera.clone()), origin, NisKind::Intro).unwrap();
        let end = plan.clock.duration();
        let mut nis = NisPlayer::default();
        nis.start_with_cars(plan, Vec::new(), bundle.sequence.clone(), Characters::default()).unwrap();
        nis.end_city_wait();

        let mut lighting = Vec::new();
        for _ in 0..18000 {
            let events = nis.advance(1.0 / 120.0);
            let time = nis.play.as_ref().map_or(end, |scene| scene.run.scene_time());
            lighting.extend(events.into_iter().filter_map(|event| match event {
                NisEvent::TimeOfDay(light) => Some((time, light)),
                _ => None,
            }));
            if !nis.is_playing() {
                break;
            }
        }
        assert!(!nis.is_playing(), "{name} completes");
        assert_eq!(lighting.len(), expected.len(), "{name} fired {lighting:?}");
        for ((observed, light), &(time, phase, rate, azimuth)) in lighting.into_iter().zip(expected) {
            assert!((observed - time).abs() <= 1.0 / 30.0, "{name} fired at {observed} s, expected {time} s");
            assert_eq!((light.phase, light.rate, light.azimuth, light.overcast), (phase, rate, azimuth, overcast));
        }
    }
}

#[test]
fn opening_steps_track_the_scene_clock_independently_of_render_rate() {
    for rate in [30, 60, 116, 144] {
        let mut nis = NisPlayer::default();
        nis.start(plan("IntroNisDD", NisKind::Intro)).unwrap();
        let mut count = 0;
        for _ in 0..rate {
            nis.advance(1.0 / rate as f32);
            count += nis.car_memory().unwrap().ticks.len();
        }
        nis.advance(0.001);
        count += nis.car_memory().unwrap().ticks.len();
        assert_eq!(count, 60, "{rate} fps");
        nis.advance(0.0);
        assert!(nis.car_memory().unwrap().ticks.is_empty());
    }
}

#[test]
fn a_late_detach_cannot_release_an_earlier_tick_in_the_same_frame() {
    let mut package = sequence();
    let systems = &mut package.engines[0].systems;
    let system = systems.remove(&10).unwrap();
    systems.insert(blackbox_attrib::vlt_hash("car1"), system);
    package.actions.get_mut(&40).unwrap().times = vec![(0.026, 101)];
    let id = 0x257A_10A8_u32;
    package.event_lists.insert(101, vec![Event { id, data: id.to_le_bytes().to_vec() }]);
    for frames in [vec![0.04], vec![0.01; 4], vec![0.025, 0.015]] {
        let mut nis = NisPlayer::default();
        nis.start(plan("IntroNisDD", NisKind::Intro)).unwrap();
        nis.play.as_mut().unwrap().events = NisEvents::start(Arc::new(package.clone()), "IntroNisDD");
        let mut attached = Vec::new();
        for dt in frames {
            nis.advance(dt);
            attached.extend(nis.car_memory().unwrap().ticks.iter().map(|(_, motion)| motion[0].attached));
        }
        assert_eq!(attached, [true, false]);
    }
}

#[test]
#[ignore = "needs installed opening car animation and event bundle"]
fn installed_opening_collision_samples_agree_across_render_rates() {
    use crate::scenes::world::nis::cars::read_tracks;
    use nfsmw_data::nis::{CameraLibrary, NisBundle};

    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let name = "IntroNisDD";
    let library = CameraLibrary::load(&dir).unwrap();
    let bundle = NisBundle::load(&dir, name).unwrap();
    let camera = library.track(name, 0).unwrap();
    let origin = Anchor::facing(Vec3::ZERO, 0);
    let sample = |fps: u32| {
        let plan = Plan::new(name, &bundle.scene, Some(camera.clone()), origin, NisKind::Intro).unwrap();
        let cars = read_tracks(&bundle.anim.banks);
        let links = cars.iter().map(|car| (car.slot, Target::Spawned(car.slot))).collect();
        let mut nis = NisPlayer::default();
        nis.start_with_cars(plan, cars, bundle.sequence.clone(), Characters::default()).unwrap();
        nis.set_links(links);
        nis.end_city_wait();
        let mut samples = Vec::new();
        for _ in 0..fps * 60 {
            nis.advance(1.0 / fps as f32);
            let Some(memory) = nis.car_memory() else { break };
            for tick in std::mem::take(&mut memory.ticks) {
                if !(36.0..39.5).contains(&tick.0) {
                    continue;
                }
                for (target, spot, motion) in nis.collision_sample(tick) {
                    samples.push((tick.0, target, spot, motion.attached, motion.brake_lock));
                }
            }
        }
        assert!(samples.iter().any(|(_, _, _, attached, _)| !attached));
        samples
    };
    let reference = sample(60);
    for fps in [30, 116, 144] {
        let other = sample(fps);
        assert_eq!(other.len(), reference.len());
        for (a, b) in reference.iter().zip(other) {
            assert_eq!(a, &b, "{fps} fps");
        }
    }
}
