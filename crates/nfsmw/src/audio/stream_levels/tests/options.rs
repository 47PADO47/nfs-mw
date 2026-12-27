//! Isolate slider transfer from recording level, event timing and output layout.
use super::*;
use crate::audio::{Volumes, volume::Options};

#[test]
#[ignore = "requires the stock PC mixer map, no audio device"]
fn installed_option_sweep_matches_pc_outputs() {
    let mut mixer = mixer();
    mixer.speaker = 2;
    let fe = ObjectRef { state: 0, instance: 0, object: 7 };
    mixer.mixer.attach(fe, true);
    let mut sums = [0_u64; 6];
    for master in 0..=100 {
        for category in 0..=100 {
            let c = category as f32 / 100.;
            let volumes = Volumes { master: master as f32 / 100., music: c, sfx: c, engine: c, ..Default::default() };
            let options = Options::new(volumes, [c; 2], c);
            let view = AudioView { options, ..Default::default() };
            let levels = mixer.update(&Signals { view, ..Default::default() }, DT).unwrap();
            let row = [
                (levels.menu_song * 100.).round() as u16,
                (levels.game_song * 100.).round() as u16,
                (levels.pursuit * 100.).round() as u16,
                (levels.speech * 127.).round() as u16,
                mixer.mixer.raw_slot(fe, 1).unwrap(),
                mixer.mixer.raw_slot(fe, 2).unwrap(),
            ];
            assert_eq!(i32::from(row[4]), blackbox_mixmap::q15_from_db(-1422 + options.effects_db()));
            if master == 0 || category == 0 {
                assert_eq!(row, [0; 6]);
            }
            if [50, 100].contains(&master) && [50, 80, 100].contains(&category) {
                eprintln!("master {master} category {category} => {row:?}");
            }
            // One rolling checksum per column of the PC 1.3 replay. See
            // docs/provenance/stream-levels.md and the readable examples in §4.
            for (sum, value) in sums.iter_mut().zip(row) {
                *sum = sum.wrapping_mul(65599).wrapping_add(u64::from(value));
            }
        }
    }
    assert_eq!(
        sums,
        [
            0x1a2c2d49bf308351,
            0x820d69d3fe3b6ee6,
            0x70612e4b625556ef,
            0xa1a9b0058979231e,
            0x45efd652dcc602e1,
            0x16e21401e837c617
        ]
    );
}

#[test]
#[ignore = "requires the stock PC mixer map, no audio device"]
fn installed_option_categories_are_independent() {
    let mut audio = installed();
    let mut car = crate::audio::mixer::CarMixer::load(&audio.dir, true).unwrap();
    let frame = crate::audio::mixer::Frame {
        input: &blackbox_carsound::CarInput { speed: 20., throttle: 0.5, ..Default::default() },
        engine: &Default::default(),
        effects: Default::default(),
        master_volume: 32_000,
        sparks: false,
    };
    let mut drive = |master, engine, sfx| {
        audio.set_volumes(Volumes { master, engine, sfx, ..Default::default() });
        audio.music_options = [0.8, 0.5];
        audio.set_speech_volume(0.5);
        audio.update_stream_levels(false, AudioView::default(), DT);
        car.set_view(audio.mix_view(AudioView::default()));
        let mut levels = car.update(DT, &frame);
        for _ in 0..60 {
            levels = car.update(DT, &frame);
        }
        let streams = audio.stream_levels.levels().unwrap();
        if master == 1.0 {
            assert_eq!([streams.menu_song, streams.game_song, streams.pursuit], [0.18, 0.14, 0.25]);
            assert!((db(streams.radio_static) + 8.02).abs() < 0.03);
        }
        // Road output 13 takes the effects control alone. Wind also reads
        // engine-scaled state 2 control 14, even at constant speed.
        (levels.engine_volume, car.ambient().road_transition[1] as f32)
    };
    let (engine, road) = drive(1., 1., 1.);
    assert!(engine > 0. && road > 0.);
    assert_eq!(drive(1., 0., 1.), (0., road));
    assert_eq!(drive(1., 1., 0.), (engine, 0.));
    assert_eq!(drive(0., 1., 1.), (0., 0.));
    for (master, category, expected) in [(1., 0.5, -6.01), (0.5, 1., -9.05), (0.5, 0.5, -15.06)] {
        let (motor, surface) = drive(master, category, category);
        eprintln!("master {master} category {category} engine {} road {}", db(motor / engine), db(surface / road));
        assert!((db(motor / engine) - expected).abs() < 0.05);
        assert!((db(surface / road) - expected).abs() < 0.05);
    }
}
