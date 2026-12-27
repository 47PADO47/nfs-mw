use super::*;
use crate::audio::speech::Request;
use crate::audio::{AudioView, capture, pcm};
use blackbox_attrib::vlt_hash;
use ea_audio::Pcm;
use game_install::GameDir;

mod options;

const DT: f32 = 1.0 / 60.0;

fn installed() -> Audio {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    Audio::replay(dir, 48_000)
}

fn mixer() -> StreamMixer {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    StreamMixer::new(crate::audio::mixer::mix_map(&dir).unwrap())
}

fn run(mixer: &mut StreamMixer, signals: Signals, seconds: f32) -> Levels {
    (0..(seconds * 60.0) as usize).map(|_| mixer.update(&signals, DT).unwrap()).last().unwrap()
}

fn db(gain: f32) -> f32 {
    20.0 * gain.log10()
}

#[test]
fn each_kind_of_stream_rounds_its_level_the_way_the_game_does() {
    assert_eq!(percent_gain(0.5017), 0.5);
    assert_eq!(percent_gain(0.0), 0.0);
    // A 7-bit level read as percent: 64 of 127 plays at 64 percent, and 100 and up at full.
    assert_eq!(moment_gain(0.5012), 81.0 / 127.0);
    assert_eq!(moment_gain(0.80), 1.0);
    assert_eq!(moment_gain(1.0), 1.0);
    assert_eq!(moment_gain(0.0), 0.0);
    assert_eq!(speech_gain(0.5147), 51.0 / 127.0);
}

#[test]
fn the_speakers_have_their_own_outputs_and_anyone_else_shares_one() {
    assert_eq!([1, 2, 3, 8].map(speech_slot), [11, 10, 3, 8]);
    assert_eq!([0, 9, 40].map(speech_slot), [14, 14, 14]);
}

#[test]
fn only_an_arrest_plays_at_the_level_of_an_arrest() {
    let levels = Levels { nis_start: 0.25, nis_busted: 0.75, ..Levels::FULL };
    let slot = Slot { levels: Some(levels), ..Slot::default() };
    assert_eq!(slot.nis("ArrestM01b"), 0.75);
    assert_eq!(slot.nis("IntroNis02"), 0.25);
    assert_eq!(Slot::default().nis("IntroNis02"), 1.0, "no map: full level");
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_levels_at_rest_are_the_authored_ones() {
    let mut mixer = mixer();
    let first = mixer.update(&Signals::default(), DT).unwrap();
    let rest = run(&mut mixer, Signals::default(), 1.0);
    eprintln!("STREAM_LEVELS rest {rest:?}");
    assert_eq!(first, rest, "the levels hold from the first frame");
    assert_eq!([rest.menu_song, rest.game_song, rest.pursuit], [0.27, 0.50, 0.88]);
    assert!((db(rest.radio_static) + 2.0).abs() < 0.1, "{rest:?}");
    assert!((db(rest.nis_start) + 3.9).abs() < 0.2 && (db(rest.nis_busted) + 3.4).abs() < 0.3, "{rest:?}");
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_lines_lower_the_music_and_let_it_back() {
    let say = |speaker, clarity, phone_call| Signals {
        line: Some(Line { speaker, clarity, phone_call, ..Line::default() }),
        ..Signals::default()
    };
    let mut mixer = mixer();
    let rest = run(&mut mixer, Signals::default(), 0.5);
    let radio = run(&mut mixer, say(3, 10, false), 2.0);
    eprintln!("STREAM_LEVELS radio line {radio:?}");
    assert!((db(radio.pursuit / rest.pursuit) + 5.55).abs() < 0.3, "{radio:?}");
    assert!((db(radio.game_song / rest.game_song) + 5.55).abs() < 0.4, "{radio:?}");
    assert_eq!(run(&mut mixer, Signals::default(), 2.0).pursuit, rest.pursuit);
    let faint = run(&mut mixer, say(3, 0, false), 2.0);
    assert_eq!(faint.pursuit, rest.pursuit, "an unclear line leaves the music alone");
    run(&mut mixer, Signals::default(), 2.0);
    let dispatch = run(&mut mixer, say(2, 10, false), 2.0);
    assert!(dispatch.speech > radio.speech * 1.4, "the dispatcher is louder than a unit");
    run(&mut mixer, Signals::default(), 2.0);
    let call = run(&mut mixer, say(0, 10, true), 3.0);
    eprintln!("STREAM_LEVELS phone call {call:?}");
    assert!((db(call.menu_song / rest.menu_song) + 8.2).abs() < 0.6, "{call:?}");
    assert!(call.nis_start < rest.nis_start * 0.6);
    let mut louder = say(0, 10, true);
    louder.line.as_mut().unwrap().double_level = true;
    let raised = run(&mut mixer, louder, 1.0);
    assert_eq!(raised.speech, 99.0 / 127.0);
    assert_eq!(run(&mut mixer, say(0, 10, true), 1.0).speech, call.speech);
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_pursuit_breaker_makes_the_music_step_back_once() {
    let mut mixer = mixer();
    let rest = run(&mut mixer, Signals::default(), 0.5);
    mixer.update(&Signals { pursuit_breaker: true, ..Signals::default() }, DT);
    let low = run(&mut mixer, Signals::default(), 0.8);
    eprintln!("STREAM_LEVELS pursuit breaker {low:?}");
    assert!(low.pursuit < rest.pursuit * 0.4, "{low:?}");
    assert_eq!(run(&mut mixer, Signals::default(), 6.0).pursuit, rest.pursuit);
}

/// While music sounds the wind and the asphalt noise step back, by the levels measured in the game.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_music_lowers_wind_and_asphalt_noise() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let level = |music| {
        let mut audio = Audio::replay(dir.clone(), 48_000);
        let mut car = crate::audio::mixer::CarMixer::load(&dir, true).unwrap();
        let input = blackbox_carsound::CarInput { speed: 20.0, throttle: 0.5, ..Default::default() };
        let frame = crate::audio::mixer::Frame {
            input: &input,
            engine: &Default::default(),
            effects: Default::default(),
            master_volume: 32_000,
            sparks: false,
        };
        (0..480)
            .map(|_| {
                audio.evaluate_stream_levels(&Signals { music, ..Signals::default() }, DT).unwrap();
                car.set_view(audio.mix_view(AudioView::default()));
                car.update(DT, &frame)
            })
            .last()
            .unwrap()
    };
    let (quiet, song, pursuit) = (level(None), level(Some(Music::Song)), level(Some(Music::Pursuit)));
    let drop = |of: fn(&crate::audio::mixer::Levels) -> f32, with| db(of(with) / of(&quiet));
    assert!((drop(|l| l.wind, &song) + 13.55).abs() < 0.2, "{}", drop(|l| l.wind, &song));
    assert!((drop(|l| l.road[5], &song) + 13.55).abs() < 0.2, "{}", drop(|l| l.road[5], &song));
    assert!((drop(|l| l.wind, &pursuit) + 20.22).abs() < 0.4, "{}", drop(|l| l.wind, &pursuit));
    assert!((drop(|l| l.road[5], &pursuit) + 13.11).abs() < 0.2, "{}", drop(|l| l.road[5], &pursuit));
    assert_eq!(song.engine_volume, quiet.engine_volume, "the engine does not step back");
}

/// The frame's PCM of a steady tone on the songs' track, in the menus and in a game.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_songs_reach_the_output_at_their_level_and_a_movie_does_not_change() {
    let tone = || {
        let wave = |n: usize| ((n as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 16_000.0) as i16;
        let samples = (0..96_000).map(wave).flat_map(|s| [s, s]).collect();
        pcm::sound(&Pcm { sample_rate: 48_000, channels: 2, samples, loop_range: Some((0, 96_000)) })
    };
    let heard = |menu: bool, movie: bool| {
        let mut audio = installed();
        audio.set_volumes(crate::audio::Volumes { music: 1.0, ..Default::default() });
        match movie {
            true => audio.play_music(tone()).unwrap(),
            false => drop(audio.output.as_mut().unwrap().songs.play(tone()).unwrap()),
        }
        for _ in 0..30 {
            audio.update_stream_levels(menu, AudioView::default(), DT);
            audio.render_replay(800);
        }
        capture::levels(audio.render_replay(9600)).rms
    };
    let movie = heard(true, true);
    let (menu, game) = (heard(true, false), heard(false, false));
    eprintln!("SONG_PCM movie {:.2} menu {:.2} game {:.2} dBFS", db(movie), db(menu), db(game));
    assert!((menu / movie - 0.27).abs() < 0.01 && (game / movie - 0.50).abs() < 0.01);
}

/// What a recorded cue measures against a song in the menus, through the whole output.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_menu_cue_stands_out_against_the_menu_song() {
    let mut audio = installed();
    audio.set_volumes(crate::audio::Volumes { music: 1.0, ..Default::default() });
    audio.update_stream_levels(true, AudioView::default(), DT);
    audio.update_radio(false, true, false);
    let mut song = Vec::new();
    // The song's feeder fills on a thread of its own.
    for frame in 0..900 {
        audio.update_radio(false, true, false);
        audio.update_stream_levels(true, AudioView::default(), DT);
        std::thread::sleep(std::time::Duration::from_millis(2));
        let block = audio.render_replay(800);
        if frame > 300 {
            song.extend_from_slice(block);
        }
    }
    let song = capture::levels(&song);
    assert!(song.rms > 0.0, "the menu song plays");
    eprintln!("MENU_SONG rms {:.2} peak {:.2} dBFS", db(song.rms), db(song.peak));
    for trigger in [0, 4, 5, 10] {
        let mut audio = installed();
        crate::audio::menu::request_trigger(trigger);
        let mut loudest = 0.0_f32;
        for _ in 0..60 {
            audio.update_menu(DT);
            loudest = loudest.max(capture::levels(audio.render_replay(800)).rms);
        }
        eprintln!("MENU_CUE {trigger} loudest frame {:.2} dBFS", db(loudest));
        assert!(db(loudest) > db(song.rms) - 12.0, "cue {trigger} is not buried under the song");
    }
}

/// A moment's recording is heard on both sides and within range at its authored level.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_moments_play_all_their_channels() {
    let mut audio = installed();
    let view = AudioView::default();
    for name in ["car2car", "collision", "tollbooth", "gate", "logs_drop", "expl_gas_station"] {
        let mut voice = std::mem::take(&mut audio.world_effects.sweetener);
        voice.play(&mut audio, vlt_hash(name), view.car_position, None, view);
        let started = voice.is_playing();
        audio.world_effects.sweetener = voice;
        let pcm: Vec<f32> = (0..60).flat_map(|_| audio.render_replay(800).to_vec()).collect();
        audio.world_effects.sweetener.stop();
        audio.stop_moment_stream();
        let side = |offset: usize| {
            let samples: Vec<f32> = pcm.iter().skip(offset).step_by(2).copied().collect();
            capture::levels(&samples)
        };
        let (left, right) = (side(0), side(1));
        eprintln!(
            "MOMENT_PCM {name} started {started} left {:.2} right {:.2} dBFS peak {:.2} over {}",
            db(left.rms),
            db(right.rms),
            db(left.peak.max(right.peak)),
            left.over_full_scale + right.over_full_scale
        );
        assert!(started && left.rms > 0.0005 && right.rms > 0.0005, "{name}");
        assert!((db(left.rms) - db(right.rms)).abs() < 8.0, "{name} is heard on both sides");
    }
}

/// The channel order of the cut-scene stream: the bass channel is the last, and the sides pair up.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_stream_channels_are_in_the_order_the_fold_expects() {
    use crate::audio::radio::feeder::FileSource;
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let index = ea_audio::speech::SpeechIndex::parse(&dir.read("SOUND/STREAMS/NISAudio.idx").unwrap()).unwrap();
    let file = FileSource::open(dir.resolve("SOUND/STREAMS/NISAudio.big").unwrap()).unwrap();
    let mut seen = std::collections::BTreeMap::new();
    for (number, bank) in index.banks().iter().enumerate() {
        let Ok(pcm) = bank.decode(&file, 0) else { continue };
        *seen.entry(pcm.channels).or_insert(0) += 1;
        if pcm.channels != 6 {
            continue;
        }
        let channel = |wanted: usize| -> Vec<f64> {
            pcm.samples.as_chunks::<6>().0.iter().map(|frame| f64::from(frame[wanted])).collect()
        };
        let power = |samples: &[f64]| samples.iter().map(|s| s * s).sum::<f64>() / samples.len().max(1) as f64;
        // The share of the power in the sample-to-sample change: small for a bass channel.
        let edge = |samples: &[f64]| {
            let change: Vec<f64> = samples.windows(2).map(|pair| pair[1] - pair[0]).collect();
            power(&change) / power(samples).max(1e-9)
        };
        let all: Vec<_> = (0..6).map(channel).collect();
        let levels: Vec<_> = all.iter().map(|c| (10.0 * power(c).max(1.0).log10()).round() as i32).collect();
        let edges: Vec<_> = all.iter().map(|c| (edge(c) * 1000.0).round() / 1000.0).collect();
        eprintln!("STREAM_CHANNELS bank {number} db {levels:?} edge {edges:?}");
        // The bass channel moves the least from sample to sample.
        assert!(edges[5] <= edges[1], "bank {number}: {edges:?}");
        let folded = pcm::stream(&pcm).frames;
        let side = |left: bool| {
            let side = |frame: &kira::Frame| f64::from(if left { frame.left } else { frame.right });
            10.0 * (folded.iter().map(|f| side(f).powi(2)).sum::<f64>() / folded.len() as f64).log10()
        };
        let alone = |c: usize| 10.0 * (power(&all[c]) / 32768f64.powi(2)).log10();
        eprintln!(
            "STREAM_FOLD bank {number} left {:.2} right {:.2} dBFS; its first two channels {:.2} and {:.2}",
            side(true),
            side(false),
            alone(0),
            alone(1)
        );
    }
    eprintln!("STREAM_CHANNELS counts {seen:?}");
    assert!(seen.contains_key(&6));
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_speech_lines_say_who_speaks_and_play_under_the_slider() {
    let mut audio = installed();
    audio.set_speech_volume(1.0);
    let speech = audio.speech().unwrap();
    let call = speech.dispatcher().find("cellcall").unwrap().id;
    let event = speech.dispatcher().find("anytimeevents_heatjump").unwrap().id;
    speech.request_as(event, Request { speaker: 2, ..Request::default() });
    assert_eq!(speech.line(), None);
    for _ in 0..120 {
        audio.update_speech(DT);
        audio.update_stream_levels(false, AudioView::default(), DT);
        audio.render_replay(800);
    }
    let line = audio.speech.loaded().unwrap().line();
    eprintln!("SPEECH_LINE {line:?} {:?}", audio.stream_levels.levels());
    let event = audio.speech.loaded().unwrap().dispatcher().event(call).unwrap();
    eprintln!("SPEECH_CALL clarity {} pan {}", event.clarity, event.pan);
    assert!(line.is_none_or(|line| line.speaker == 2 && !line.phone_call));
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_vehicle_mixers_inherit_live_speech_and_phone_envelopes() {
    use crate::audio::mixer::{CarMixer, Frame};
    use blackbox_carsound::{CarInput, EngineOutput};

    let mut audio = installed();
    let map = crate::audio::mixer::mix_map(&audio.dir).unwrap();
    audio.stream_levels.mixer = Some(StreamMixer::new(map.clone()));
    let input = CarInput { rpm_pct: 0.8, throttle: 1.0, speed: 30.0, ..Default::default() };
    let engine = EngineOutput { physics_rpm: 4000.0, accelerating: true, ..Default::default() };
    let frame =
        Frame { input: &input, engine: &engine, effects: Default::default(), master_volume: 32767, sparks: false };
    let gain = |view: AudioView| {
        let mut car = CarMixer::new(map.clone(), false);
        car.set_view(view);
        (0..60).map(|_| car.update(DT, &frame).engine_volume).last().unwrap()
    };
    let normal = gain(AudioView::default());
    assert!(normal > 0.01);
    for phone_call in [false, true] {
        let line = Line { speaker: 2, clarity: 10, phone_call, ..Line::default() };
        run(audio.stream_levels.mixer.as_mut().unwrap(), Signals { line: Some(line), ..Default::default() }, 3.0);
        let view = audio.mix_view(AudioView::default());
        let index = if phone_call { 14 } else { 1 };
        let expected = map.state(0).unwrap().events[index].swing;
        let change = db(gain(view) / normal);
        eprintln!("engine attenuation: phone {phone_call} {change:.2} dB, expected {expected} hundredths");
        assert!((change - expected as f32 * 0.01).abs() < 0.15);
        // Joining a line at an arbitrary local time must not start another attack.
        for state in [3, 4, 5, 6] {
            let mut counts = [0; 13];
            counts[0] = 1;
            counts[state] = 1;
            let mut mixer = Mixer::new(map.clone(), &counts);
            view.publish_mix(&mut mixer);
            mixer.process(DT / 4.0);
            assert_eq!(mixer.event_output(0, 0, index as u8).unwrap().level, expected);
        }
        run(audio.stream_levels.mixer.as_mut().unwrap(), Signals::default(), 3.0);
        assert_eq!(gain(audio.mix_view(AudioView::default())), normal);
    }
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_car_camera_reduces_the_music_and_releases_it_on_return() {
    let mut mixer = mixer();
    let normal = run(&mut mixer, Signals::default(), 1.0);
    let mut signals = Signals::default();
    signals.view.camera_state = 3;
    let shot = run(&mut mixer, signals, 1.0);
    eprintln!("car camera: {normal:?} -> {shot:?}");
    assert!((db(shot.game_song / normal.game_song) + 5.99).abs() < 0.4);
    assert!((db(shot.pursuit / normal.pursuit) + 5.99).abs() < 0.4);
    assert_eq!(shot.speech, normal.speech);
    assert_eq!(mixer.mixer.event_output(0, 0, 16).unwrap().level, 1666);
    signals.view.camera_state = 4;
    assert_eq!(run(&mut mixer, signals, 1.0).pursuit, normal.pursuit);
    assert_eq!(mixer.mixer.event_output(0, 0, 16).unwrap().level, 0);
}

#[test]
#[ignore = "needs installed mixer settings"]
fn installed_photo_entrance_runs_the_cinematic_fade_before_the_shutter() {
    let mut mixer = mixer();
    let normal = run(&mut mixer, Signals::default(), 0.5);
    assert_eq!(normal.world_gain, 1.0);
    let fade = Signals { photo_fade: true, ..Default::default() };
    let mid = run(&mut mixer, fade, 0.5);
    let event = mixer.mixer.event_output(0, 0, 29).unwrap();
    assert!((-5200..=-4900).contains(&event.level), "{event:?}");
    assert!((0.002..0.004).contains(&mid.world_gain), "{mid:?}");
    let faded = run(&mut mixer, fade, 0.6);
    assert_eq!(mixer.mixer.event_output(0, 0, 29).unwrap().level, -10000);
    assert!(faded.world_gain < 0.0001);
    assert_eq!([faded.game_song, faded.pursuit, faded.speech, faded.nis_start], [0.0; 4], "{faded:?}");
    assert_eq!(run(&mut mixer, Signals::default(), 0.2), normal);
}

#[test]
#[ignore = "needs installed mixer settings, renders synthetic voices offline"]
fn installed_photo_fades_retained_engines_and_world_while_leaving_the_camera_audible() {
    use crate::audio::Group;
    use kira::sound::static_sound::StaticSoundData;
    let mut audio = installed();
    let tone = || StaticSoundData {
        sample_rate: 48_000,
        frames: vec![kira::Frame::from_mono(0.1); 144_000].into(),
        settings: Default::default(),
        slice: None,
    };
    let frame = |audio: &mut Audio| {
        audio.update_stream_levels(false, AudioView::default(), DT);
        audio.render_replay(800).iter().copied().map(f32::abs).fold(0.0, f32::max)
    };
    let _engine = audio.play(Group::Engine, tone()).unwrap();
    let _world = audio.play(Group::World, tone()).unwrap();
    for _ in 0..10 {
        frame(&mut audio);
    }
    assert!(frame(&mut audio) > 0.1);
    audio.set_presentation_mix(Some(false), false);
    for _ in 0..35 {
        frame(&mut audio);
    }
    assert!(frame(&mut audio) < 0.002);
    let mut camera = audio.play(Group::Sfx, tone()).unwrap();
    assert!(frame(&mut audio) > 0.04);
    audio.set_presentation_mix(Some(true), false);
    for _ in 0..10 {
        frame(&mut audio);
    }
    assert!(frame(&mut audio) > 0.04);
    camera.stop(Tween::default());
    for _ in 0..10 {
        frame(&mut audio);
    }
    assert!(frame(&mut audio) < 0.001);
    audio.set_presentation_mix(None, false);
    for _ in 0..10 {
        frame(&mut audio);
    }
    assert!(frame(&mut audio) > 0.1);
}

/// The start of a chase quiets the world for the length of its shot. Nothing else moves those events.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_pursuit_shot_quiets_the_world_for_its_length() {
    let mut mixer = mixer();
    let busy = Signals { speedbreaker: true, pursuit_breaker: true, music: Some(Music::Pursuit), ..Signals::default() };
    let level = |mixer: &StreamMixer, event| mixer.mixer.event_output(0, 0, event).unwrap().level;
    run(&mut mixer, Signals::default(), 0.5);
    let rest = [3, 4, 30].map(|event| level(&mixer, event));
    run(&mut mixer, busy, 1.0);
    assert_eq!([3, 4, 30].map(|event| level(&mixer, event)), rest);
    run(&mut mixer, Signals::default(), 6.0);
    mixer.update(&Signals { visual_pulse: true, ..Signals::default() }, DT);
    let mut quiet = Vec::new();
    for frame in 1..300 {
        mixer.update(&Signals::default(), DT);
        if [3, 4, 30].iter().zip(rest).any(|(&event, rest)| level(&mixer, event) != rest) {
            quiet.push(frame);
        }
        if frame == 60 {
            eprintln!("STREAM_LEVELS pursuit shot {:?} from {rest:?}", [3, 4, 30].map(|event| level(&mixer, event)));
            assert!(level(&mixer, 3) < rest[0]);
        }
    }
    let seconds = quiet.len() as f32 * DT;
    assert!((2.0..4.0).contains(&seconds), "{seconds} s");
}
