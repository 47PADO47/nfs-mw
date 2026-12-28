//! Engine controller clock and output levels across render rates.
use super::*;

fn replay(rate: u32, fps: u32, car: &str, synth_only: bool) -> (capture::Levels, u64) {
    let mut audio = Audio::replay(install(), rate);
    audio.set_volumes(crate::audio::Volumes { sfx: 0.0, music: 0.0, ..Default::default() });
    if synth_only {
        let mut player = audio.start_car(car, SoundUpgrades::default()).unwrap();
        player.aems = None;
        player.sample_available = false;
        audio.car = Some(player);
    }
    let mut recorded = Vec::new();
    let mut physics_tick = 0;
    let mut latest = CarInput::default();
    for frame in 0..fps * 6 {
        let until = ((u64::from(frame + 1) * 60) / u64::from(fps)) as u32;
        let mut ticks = Vec::new();
        while physics_tick < until {
            let time = physics_tick as f32 / 60.0;
            latest = CarInput {
                rpm_pct: if time < 2.0 {
                    time / 2.0 * 0.8
                } else if time < 4.0 {
                    1.0
                } else {
                    0.4
                },
                throttle: if time < 4.0 { 1.0 } else { 0.0 },
                speed: 70.0,
                gear: 5,
                ..Default::default()
            };
            ticks.push(CarSoundTick {
                sim_dt: blackbox_vehicle::FIXED_STEP,
                telemetry: CarAudioTelemetry::default(),
                input: latest,
                contacts: vec![],
                surface: 0,
            });
            physics_tick += 1;
        }
        audio.drive_car(Some(&state(car, latest, ticks)), 1.0 / fps as f32);
        let from = (u64::from(frame) * u64::from(rate) / u64::from(fps)) as usize;
        let to = (u64::from(frame + 1) * u64::from(rate) / u64::from(fps)) as usize;
        recorded.extend_from_slice(audio.render_replay(to - from));
    }
    let revision = audio.car.as_ref().unwrap().engine.output().tick_revision;
    let levels = capture::levels(&recorded);
    if let Some(dir) = std::env::var_os("NFSMW_AUDIO_CAPTURE_DIR") {
        let suffix = match synth_only {
            true => "-synth",
            false => "",
        };
        capture::write_float(
            &std::path::PathBuf::from(dir).join(format!("{car}-{rate}-{fps}{suffix}.wav")),
            &recorded,
            rate,
            2,
        );
    }
    (levels, revision)
}

#[test]
#[ignore = "requires installed audio banks; set NFSMW_GAME_DIR"]
fn installed_engine_playback_remains_audible_and_controls_keep_time_across_frame_rates() {
    for rate in [44_100, 48_000] {
        let mut reference = None;
        for fps in [5, 30, 60, 120, 144, 240, 360] {
            let (levels, revision) = replay(rate, fps, "BMWM3GTR", false);
            eprintln!("{rate} Hz {fps} FPS: {levels:?}, controller ticks {revision}");
            assert_eq!(revision, 360, "controller time must not be lost");
            assert!(levels.rms > 0.005, "complete engine must remain audible");
            assert_eq!(levels.over_full_scale, 0, "engine playback must retain headroom");
            let baseline = *reference.get_or_insert(levels.rms);
            let change = 20.0 * (levels.rms / baseline).log10();
            // The complete mix includes independently phased sample loops.
            assert!(change.abs() < 0.5, "engine level changed by {change} dB at {fps} FPS");
        }
    }
    for car in ["COBALTSS", "TT", "CORVETTE", "LANCEREVO8", "911TURBO"] {
        let (levels, revision) = replay(48_000, 144, car, false);
        eprintln!("{car} engine output: {levels:?}");
        assert_eq!(revision, 360);
        assert!(levels.rms > 0.005);
        assert_eq!(levels.over_full_scale, 0);
    }
}

#[test]
#[ignore = "requires installed audio banks; set NFSMW_GAME_DIR"]
fn installed_synthesized_engine_sweep_is_stable_across_frame_rates() {
    // The sample layer is disabled before its first tick so this checks the synthesizer alone.
    for rate in [44_100, 48_000] {
        let mut reference = None;
        for fps in [5, 30, 60, 120, 144, 240, 360] {
            let (levels, revision) = replay(rate, fps, "BMWM3GTR", true);
            eprintln!("{rate} Hz {fps} FPS synth: {levels:?}");
            assert_eq!(revision, 360);
            assert!(levels.rms > 0.005);
            assert_eq!(levels.over_full_scale, 0);
            let baseline = *reference.get_or_insert(levels.rms);
            assert!((levels.rms / baseline - 1.0).abs() < 0.005, "synthesizer at {rate} Hz, {fps} FPS: {levels:?}");
        }
    }
}
