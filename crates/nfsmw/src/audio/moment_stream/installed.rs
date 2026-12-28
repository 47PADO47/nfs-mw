//! The shared moment stream against the installed data: ranks, breaker markers, and what the original capture saw.
use super::super::{Audio, AudioView, CarEvent, WorldEffectAudio};
use super::{Owner, UNPAUSE};
use blackbox_attrib::vlt_hash;
use glam::Vec3;
use nfsmw_data::sound::CollisionZone;
use nfsmw_data::world::moment::QUEUED_MOMENTS;

const DT: f32 = 1.0 / 60.0;

fn installed() -> Audio {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    Audio::replay(dir, 48_000)
}

/// Every queued moment exists, and the installed priorities order the moments the way the capture saw the original
/// arbitrate them.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_moment_ranks_match_the_captured_arbitration() {
    let mut audio = installed();
    let mut rank = |name: &str| audio.moment_rank(vlt_hash(name)).unwrap_or_else(|| panic!("{name} missing"));
    for (_, name) in QUEUED_MOMENTS {
        let found = rank(name);
        eprintln!("{name}: {found:?}");
    }
    let sting = rank("purs_break_start_fx");
    let car2car = rank("car2car");
    let logs = rank("logs_drop");
    let gate = rank("gate");
    let booth = rank("tollbooth");
    eprintln!("sting {sting:?} car2car {car2car:?} logs {logs:?} gate {gate:?} booth {booth:?}");
    assert!(sting.priority > car2car.priority, "the sting refused the car crashes after it");
    assert!(logs.priority >= sting.priority, "the log pile replaced the sting");
    assert!(gate.can_interrupt && gate.priority >= booth.priority, "the queued gate replaced a playing booth crash");
}

/// Coming near an installed gate marker queues the gate recording without playing it; the gate breaker's
/// `unpause` releases it at the marker; driving off afterwards does not queue it again while it plays.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_gate_marker_queues_its_moment_and_unpause_releases_it() {
    let mut audio = installed();
    let gate_key = vlt_hash("gate");
    audio.load_moment_markers();
    let markers = audio.moments.arbiter.markers().to_vec();
    assert!(markers.len() >= 10, "installed breaker markers: {}", markers.len());
    let gate = markers.iter().find(|(_, key)| *key == gate_key).expect("an installed gate marker").0;
    let near = gate + Vec3::new(15.0, -8.0, 0.0);
    let view = AudioView { car_position: near, camera_position: near + Vec3::Z * 2.0, ..AudioView::default() };
    let far = AudioView { car_position: gate + Vec3::new(60.0, 60.0, 0.0), ..view };
    audio.update_moment_stream(far, DT);
    assert_eq!(audio.moments.arbiter.current(), None, "nothing queued far from every marker");
    audio.update_moment_stream(view, DT);
    assert_eq!(audio.moments.arbiter.current(), Some(gate_key));
    assert!(audio.moments.arbiter.is_held());
    assert!(!audio.world_effects.sweetener.is_playing(), "a queued moment is silent");
    let unpause = WorldEffectAudio {
        effect: 0,
        zone: CollisionZone::Default,
        position: gate + Vec3::new(6.0, 4.0, 1.5),
        magnitude: 1.0,
        moment: Some(UNPAUSE),
    };
    audio.update_world_effect_audio(vec![unpause], view, DT);
    assert_eq!(audio.world_effects.sweetener.playing(), Some(gate_key));
    assert_eq!(audio.moments.arbiter.owner(), Some(Owner::World));
    assert_eq!(audio.moments.arbiter.point(), Some(gate), "the released moment plays at its marker");
    audio.update_moment_stream(view, DT);
    assert_eq!(audio.moments.arbiter.current(), Some(gate_key), "it plays on");
    assert!(!audio.moments.arbiter.is_held());
    let energy: f64 =
        (0..30).map(|_| audio.render_replay(800).iter().map(|s| f64::from(*s).powi(2)).sum::<f64>()).sum();
    assert!(energy > 0.0, "the released gate recording reaches replay PCM");
    audio.stop_world_effect_audio();
    audio.stop_moment_stream();
    assert_eq!(audio.moments.arbiter.current(), None);
}

/// One stream: the breaker sting refuses a car crash sweetener, a gas-station blast of higher or equal priority
/// replaces a car crash, and nothing else is left playing beside it.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_moments_share_one_stream() {
    let mut audio = installed();
    let car2car = vlt_hash("car2car");
    let db = audio.database().unwrap();
    let impacts = nfsmw_data::sound::all_impacts(&db);
    drop(db);
    let crash = impacts
        .iter()
        .find(|s| s.has("TWO_CAR") && s.sweeteners.iter().any(|w| w.moment == car2car && w.threshold <= 115))
        .expect("an installed car-to-car impact with a sweetener");
    let view = AudioView::default();
    let point = Vec3::X * 6.0;
    audio.prepare_breaker_moments();
    audio.update_speedbreaker(true, DT);
    assert!(audio.breaker_moment_playing(), "the breaker sting plays");
    assert_eq!(audio.moments.arbiter.owner(), Some(Owner::Breaker));
    audio.play_impact_sweetener(crash, &CarEvent::test_hit(point, 0.9), view);
    assert!(!audio.world_effects.sweetener.is_playing(), "the sting refuses the car crash");
    assert!(audio.breaker_moment_playing());
    audio.update_speedbreaker(false, DT);
    assert_eq!(audio.moments.arbiter.current(), None, "the breaker's end frees the stream");
    audio.play_impact_sweetener(crash, &CarEvent::test_hit(point, 0.9), view);
    assert_eq!(audio.world_effects.sweetener.playing(), Some(car2car));
    let blast = audio.moment_rank(vlt_hash("expl_gas_station")).unwrap();
    let crash_rank = audio.moment_rank(car2car).unwrap();
    audio.play_explosion(point, view);
    match blast.priority >= crash_rank.priority {
        true => {
            assert!(audio.explosion_playing(), "the blast takes the stream");
            assert!(!audio.world_effects.sweetener.is_playing(), "the crash it replaced stops");
        }
        false => assert!(!audio.explosion_playing(), "a lower blast waits"),
    }
    let playing =
        [audio.explosion_playing(), audio.world_effects.sweetener.is_playing(), audio.breaker_moment_playing()];
    assert_eq!(playing.iter().filter(|p| **p).count(), 1, "one moment at a time: {playing:?}");
}

/// At 60 m/s the contact point is outside the 120 m range after two seconds. A car that
/// continues alongside the listener must keep the crash audible beyond that point.
#[test]
#[ignore = "needs installed car impact definitions, sound banks and mixer map"]
fn installed_finale_audio_crash_follows_the_other_body_until_it_leaves_range() {
    use crate::audio::ContactVehicle;
    use crate::audio::traffic::{TrafficEmitter, TrafficFrame, TrafficSound};

    let mut audio = installed();
    let impacts = nfsmw_data::sound::all_impacts(&audio.database().unwrap());
    let key = vlt_hash("car2car");
    let crash = impacts
        .iter()
        .find(|s| {
            s.has("TWO_CAR") && !s.has("EVENT") && s.sweeteners.iter().any(|w| w.moment == key && w.threshold <= 115)
        })
        .expect("an installed car-to-car impact");
    let start = Vec3::new(900.0, 400.0, 20.0);
    let listener = |car| AudioView {
        car_identity: Some(11),
        car_position: car,
        camera_position: car - Vec3::X * 5.0,
        ..Default::default()
    };
    let mut hit = CarEvent::test_hit(start, 0.9);
    hit.vehicle = Some(ContactVehicle { identity: 77, profile: 1 });
    hit.other_body = Some(12);
    audio.play_impact_sweetener(crash, &hit, listener(start));
    assert!(!audio.world_effects.sweetener.is_playing(), "a crash between two other cars");
    hit.other_body = Some(11);
    audio.play_impact_sweetener(crash, &hit, listener(start));
    let mut tail = 0.0;
    for frame in 0..150 {
        let car = start + Vec3::X * frame as f32;
        let view = listener(car);
        let other = car + 2.0 * Vec3::Y;
        let emitter = TrafficEmitter {
            id: 4,
            body: 77,
            profile: Default::default(),
            position: other,
            forward: Vec3::X,
            velocity: Vec3::X * 60.0,
        };
        let tick = TrafficFrame {
            dt: DT,
            listener_position: car,
            listener_forward: Vec3::X,
            listener_velocity: emitter.velocity,
            emitters: vec![emitter],
            racers: Vec::new(),
        };
        audio.update_traffic(vec![TrafficSound::Frame(tick)], view);
        audio.update_moment_stream(view, DT);
        audio.update_world_effect_audio(Vec::new(), view, DT);
        let pcm = audio.render_replay(800);
        if frame > 125 {
            tail += pcm.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
        }
    }
    eprintln!("crash energy after 125 metres: {tail:.5}");
    assert!(tail > 0.001, "the crash should still be audible after leaving the impact point");
    assert_eq!(audio.moments.arbiter.point(), Some(start + Vec3::new(149.0, 2.0, 0.0)));
    audio.update_moment_stream(listener(start), DT);
    assert!(!audio.world_effects.sweetener.is_playing(), "moving beyond 120 m from the other car");
}

/// The game moment shots' sounds (`docs/specs/game-moment-camera.md` section 2) are installed moments that play at the
/// car through the world effects. The pursuit shot's recording opens with about 1.4 s of silence.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_game_moment_shot_sounds_play_at_the_car() {
    for name in ["spot_cop_camera", "jump_cam", "crash_cam"] {
        let mut audio = installed();
        let key = vlt_hash(name);
        let rank = audio.moment_rank(key);
        eprintln!("{name}: {rank:?}");
        assert!(rank.is_some(), "{name} is an installed moment");
        let car = Vec3::new(10.0, 0.0, 0.0);
        let view = AudioView { car_position: car, camera_position: car + Vec3::Z * 2.0, ..AudioView::default() };
        let sound = WorldEffectAudio {
            effect: 0,
            zone: CollisionZone::Default,
            position: car,
            magnitude: 1.0,
            moment: Some(key),
        };
        audio.update_world_effect_audio(vec![sound], view, DT);
        assert_eq!(audio.world_effects.sweetener.playing(), Some(key), "{name} plays");
        let blocks: Vec<f64> =
            (0..180).map(|_| audio.render_replay(800).iter().map(|s| f64::from(*s).powi(2)).sum::<f64>()).collect();
        let first = blocks.iter().position(|e| *e > 0.0);
        eprintln!("{name}: first sound after {:?} blocks of 1/60 s", first);
        assert!(first.is_some(), "{name} reaches the output");
    }
}

/// The camera shots, the engine's moments and the totalled one are installed, and a moment without a place stays with
/// the car: it is as loud after the car has driven half a kilometre as it is where it began. The same recording pinned
/// to a place is stopped once the car is 120 m away.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_moments_without_a_place_follow_the_car() {
    let names = [
        "engine_breakdown",
        "blownengine",
        "totalled",
        "spot_cop_camera",
        "jump_cam",
        "crash_cam",
        "game_camera",
        "fly_in_camera",
    ];
    for name in names {
        let key = vlt_hash(name);
        let run = |place: Option<Vec3>, metres_per_frame: f32| {
            let mut audio = installed();
            let mut car = Vec3::new(900.0, 400.0, 20.0);
            let view =
                |car| AudioView { car_position: car, camera_position: car + Vec3::Z * 5.0, ..AudioView::default() };
            let sound = WorldEffectAudio {
                effect: 0,
                zone: CollisionZone::Default,
                position: place.unwrap_or(Vec3::ZERO),
                magnitude: 1.0,
                moment: Some(key),
            };
            audio.update_moment_stream(view(car), DT);
            audio.update_world_effect_audio(vec![sound], view(car), DT);
            assert_eq!(audio.world_effects.sweetener.playing(), Some(key), "{name} plays");
            let (mut energy, mut last) = (0.0, 0);
            for frame in 0..600 {
                car += Vec3::X * metres_per_frame;
                audio.update_moment_stream(view(car), DT);
                audio.update_world_effect_audio(Vec::new(), view(car), DT);
                let block = audio.render_replay(800).iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
                energy += block;
                if block > 1e-6 {
                    last = frame;
                }
            }
            (energy, last as f32 * DT)
        };
        let (still, still_secs) = run(None, 0.0);
        let (driven, driven_secs) = run(None, 1.0);
        let (pinned, pinned_secs) = run(Some(Vec3::new(900.0, 400.0, 20.0)), 1.0);
        let rank = installed().moment_rank(key);
        eprintln!(
            "{name}: {rank:?} still {still:.4} {still_secs:.2} s, driven {driven:.4} {driven_secs:.2} s, pinned {pinned:.4} {pinned_secs:.2} s"
        );
        assert!(still > 0.0, "{name} reaches the output");
        assert!((driven / still - 1.0).abs() < 0.02, "{name} fades as the car drives on");
        assert!((driven_secs - still_secs).abs() < 0.05, "{name} is cut off");
        assert!(pinned < still, "{name}: a place is left behind");
    }
}

/// Compare the actual decoded tail through the in-game mixer after the photo freezes the world.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_photo_preserves_its_transition_over_the_world_mute() {
    let run = |name: &str, photo: bool, movie| {
        let mut audio = installed();
        let car = Vec3::X * 500.0;
        let view = AudioView { car_position: car, camera_position: car + Vec3::Z * 4.0, ..Default::default() };
        let request = WorldEffectAudio {
            effect: 0,
            zone: CollisionZone::Default,
            position: Vec3::ZERO,
            magnitude: 1.0,
            moment: Some(vlt_hash(name)),
        };
        audio.update_world_effect_audio(vec![request], view, DT);
        let mut tail = 0.0;
        for frame in 0..180 {
            if frame == 90 {
                audio.set_presentation_mix(photo.then_some(true), movie);
            }
            audio.update_world_effect_audio(Vec::new(), view, DT);
            let block = audio.render_replay(800);
            if frame >= 96 {
                tail += block.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
            }
        }
        tail
    };
    for name in ["game_camera", "spot_cop_camera"] {
        let reference = run(name, false, false);
        let photo = run(name, true, false);
        let movie = run(name, false, true);
        eprintln!("{name}: tail energy {reference:.5}, photo {photo:.5}, movie {movie:.5}");
        assert!(reference > 0.0);
        assert!(movie < 0.001 * reference);
        match name {
            "game_camera" => assert!((photo / reference - 1.0).abs() < 0.01),
            _ => assert!(photo < 0.001 * reference),
        }
    }
}
