use super::*;
use crate::audio::{Group, Output, output, replay::ReplayBackend, shaped::ShapedData, spatial::Params};
use kira::{AudioManager, AudioManagerSettings, Tween, sound::static_sound::StaticSoundData};
use std::time::Instant;

fn graph(rate: u32) -> Output {
    output::tracks::<ReplayBackend>(rate, |manager| OutputManager::Replay(Box::new(manager))).unwrap()
}

fn render<'a>(out: &'a mut Output, mixer: &mut Mixer, frames: usize, channels: usize) -> &'a [f32] {
    let OutputManager::Replay(manager) = &mut out.manager else { unreachable!() };
    let backend = manager.backend_mut();
    backend.samples.resize(frames * channels, 0.);
    let renderer = backend.renderer.as_mut().unwrap();
    if channels == WIDTH {
        mixer.spatial(renderer, &mut backend.samples, mixer.wanted(), true);
    } else {
        mixer.render(renderer, &mut backend.samples, channels);
    }
    &backend.samples
}

fn tone(hz: f32, volume: f32) -> StaticSoundData {
    let frames = (0..4800)
        .map(|i| {
            let phase = i as f32 * std::f32::consts::TAU * hz / 48000.;
            Frame::from_mono(volume * phase.sin())
        })
        .collect();
    StaticSoundData { sample_rate: 48000, frames, settings: Default::default(), slice: None }.loop_region(..)
}

fn params(azimuth: u16, place: Placement) -> Params {
    Params { gain: 1., dry: 1., wet: 0., pan: crate::audio::shaped::pan(azimuth), mono: true, azimuth, place }
}

fn power(samples: &[f32], channels: usize) -> [f64; WIDTH] {
    let mut power = [0.; WIDTH];
    for (i, s) in samples.iter().enumerate() {
        assert!(s.is_finite() && s.abs() < 1.);
        power[i % channels] += f64::from(*s).powi(2);
    }
    power
}

#[test]
#[ignore = "requires the stock PC mixer map, no audio device"]
fn installed_option_gain_reaches_every_layout_once() {
    use crate::audio::{Audio, Volumes};
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    for channels in [2, 6, 8, WIDTH] {
        let mut audio = Audio::with_output(dir.clone(), Volumes::default(), Some(graph(48000)));
        let mut mixer = Mixer::default();
        let mut song = audio.output.as_mut().unwrap().songs.play(tone(440., 0.1)).unwrap();
        for (source, master, music, expected) in [
            ("menu", 1., 0.8, 0.18),
            ("driving", 1., 0.8, 0.34),
            ("driving", 0.5, 1., 0.07),
            ("menu", 0.5, 0.5, 0.01),
            ("menu", 1., 0., 0.),
            ("menu", 0., 1., 0.),
            ("driving", 1., 1., 0.50),
            ("pursuit", 1., 0.8, 0.61),
        ] {
            audio.set_volumes(Volumes { master, music, ..Default::default() });
            audio.update_stream_levels(source == "menu", Default::default(), 1. / 60.);
            let output = audio.output.as_mut().unwrap();
            if source == "pursuit" {
                song.stop(Tween::default());
                output.pursuit_music.play(tone(440., 0.1)).unwrap();
            }
            render(output, &mut mixer, 4800, channels);
            let p = power(render(output, &mut mixer, 4800, channels), channels);
            let gain = (p.iter().sum::<f64>() / 48.).sqrt();
            eprintln!("{channels}ch {source} {master}/{music} measured {:.5} dB", 20. * gain.log10());
            assert!((gain - expected).abs() < 0.0001, "{channels}ch: {gain} vs {expected}");
        }
    }
}

#[test]
fn every_bearing_has_unit_energy_in_native_channel_order() {
    for channels in [6, 8] {
        let mut last = pan::weights(channels, u16::MAX, Placement::Point);
        for azimuth in 0..=u16::MAX {
            let g = pan::weights(channels, azimuth, Placement::Point);
            assert!((g.iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 1e-6);
            assert_eq!(g[3], 0.);
            assert!(g[channels..].iter().all(|v| *v == 0.));
            assert!(g.iter().zip(last).all(|(a, b)| (a - b).abs() < 0.0004));
            last = g;
        }
        let rear = pan::weights(channels, 32768, Placement::Point);
        assert!(rear[4] > 0.707 && rear[5] > 0.707);
        assert_eq!(pan::weights(channels, 0, Placement::Point)[2], 1.);
        assert!(pan::weights(channels, 16384, Placement::Point)[channels - 1] > 0.92);
    }
}

#[test]
fn stereo_is_bit_identical_to_unwrapped_kira() {
    for rate in [44100, 48000, 96000] {
        let mut reference =
            AudioManager::<ReplayBackend>::new(AudioManagerSettings { backend_settings: rate, ..Default::default() })
                .unwrap();
        let mut original = reference.add_sub_track(TrackBuilder::new()).unwrap();
        let mut output = graph(rate);
        let mut mixer = Mixer::default();
        for angle in [0, 16384, 32768, 53189] {
            let params = params(angle, Placement::Vehicle);
            let data = tone(230., 0.06);
            let [l, r, _] = params.gains();
            let mut plain = data.clone();
            plain.frames = data.frames.iter().map(|f| Frame::new(f.left * l, f.right * r)).collect();
            // The pan takes place after resampling. Use the same plain static
            // signal below at native rate and exercise resampling on music.
            plain.sample_rate = rate;
            let mut data = data;
            data.sample_rate = rate;
            original.play(plain).unwrap();
            output.world.play(ShapedData { data, wet: output.wet.sender(Group::World), params }).unwrap();
        }
        let song = tone(370., 0.07);
        reference
            .add_sub_track(TrackBuilder::new().persist_until_sounds_finish(true))
            .unwrap()
            .play(song.clone())
            .unwrap();
        output.songs.play(song).unwrap();
        for (i, n) in [17, 128, 480, 777, 1024, 201, 15, 777].into_iter().enumerate() {
            if i == 2 {
                for track in [&mut original, &mut output.world] {
                    track.set_volume(kira::Decibels(-6.), Tween::default());
                }
            }
            if i == 4 {
                for track in [&mut original, &mut output.world] {
                    track.pause(Tween::default());
                }
            }
            let expected = reference.backend_mut().render(n);
            let got = render(&mut output, &mut mixer, n, 2);
            assert_eq!(
                got.iter().zip(expected).position(|(a, b)| a.to_bits() != b.to_bits()),
                None,
                "rate={rate}, block={i}"
            );
        }
    }
}

#[test]
fn speech_world_and_music_follow_their_own_faders_once() {
    for channels in [6, 8] {
        let mut mixer = Mixer::default();
        let mut output = graph(48000);
        output
            .world
            .play(ShapedData {
                data: tone(310., 0.1),
                wet: output.wet.sender(Group::World),
                params: params(32768, Placement::Point),
            })
            .unwrap();
        output.radio.play(tone(320., 0.05)).unwrap();
        output.music.play(tone(330., 0.05)).unwrap();
        let p = power(render(&mut output, &mut mixer, 4800, channels), channels);
        assert!((p[0] - 6.).abs() < 0.01 && (p[1] - 6.).abs() < 0.01, "{p:?}");
        assert!((p[2] - 12.).abs() < 0.01 && (p[4] - 12.).abs() < 0.01 && (p[5] - 12.).abs() < 0.01, "{p:?}");
        assert_eq!(p[3] + p[6] + p[7], 0.);
        output.world.pause(Tween::default());
        output.manager.volume(kira::Decibels(-6.0206), Tween::default());
        render(&mut output, &mut mixer, 4800, channels);
        let p = power(render(&mut output, &mut mixer, 4800, channels), channels);
        assert_eq!(p[4] + p[5], 0.);
        assert!((p[2] - 3.).abs() < 0.01);
    }
}

#[test]
fn moving_chase_in_memory() {
    for channels in [2, 6, 8, WIDTH] {
        let mut output = graph(48000);
        let mut mixer = Mixer::default();
        let mut voices = Vec::new();
        for i in 0..64 {
            let place = match i {
                0 => Placement::Rotor(1.),
                1 => Placement::Rain(true),
                2 => Placement::Player,
                3..=10 => Placement::Siren,
                _ => Placement::Vehicle,
            };
            let data = tone(170. + i as f32 * 10., 0.004);
            let handle = output
                .world
                .play(ShapedData { data, wet: output.wet.sender(Group::World), params: params(i * 1000, place) })
                .unwrap();
            voices.push(handle);
        }
        let mut peak = 0f32;
        let mut previous = [0.; WIDTH];
        let mut delta = 0f32;
        let mut totals = [0.; WIDTH];
        let mut times = Vec::new();
        for block in 0..300u32 {
            for (i, handle) in voices.iter().enumerate() {
                let angle = ((i as u32 * 1000) + block * 220) as u16;
                handle.spatial.set(|p| {
                    p.azimuth = angle;
                    p.pan = crate::audio::shaped::pan(angle);
                });
            }
            let start = Instant::now();
            let samples = render(&mut output, &mut mixer, 480, channels);
            times.push(start.elapsed().as_micros());
            for (j, s) in samples.iter().enumerate() {
                peak = peak.max(s.abs());
                delta = delta.max((s - previous[j % channels]).abs());
                previous[j % channels] = *s;
            }
            for (t, p) in totals.iter_mut().zip(power(samples, channels)) {
                *t += p;
            }
        }
        times.sort_unstable();
        let late = times.iter().filter(|v| **v >= 10000).count();
        let energy = totals.iter().sum::<f64>();
        println!(
            "chase {channels}ch energy {energy:.3} {totals:.3?} peak {peak:.5} delta {delta:.5} us p50 {} p99 {} max {} late {late}/300",
            times[150], times[297], times[299]
        );
        assert!(energy > 60. && energy < 90.);
    }
}

#[test]
fn scene_preserves_discrete_centre_lfe_and_surrounds_across_a_device_change() {
    let mut output = graph(48000);
    let pcm = ea_audio::Pcm {
        channels: 6,
        sample_rate: 48000,
        samples: [100, 200, 300, 400, 500, 600].repeat(4800),
        loop_range: None,
    };
    output.sfx.play(scene::Clip::new(&pcm)).unwrap();
    let mut mixer = Mixer::default();
    for (channels, wanted) in [(6, vec![100, 300, 200, 600, 400, 500]), (8, vec![100, 300, 200, 600, 0, 0, 400, 500])] {
        let data = render(&mut output, &mut mixer, 256, channels);
        assert_eq!(data[data.len() - channels..].iter().map(|s| (s * 32768.) as i32).collect::<Vec<_>>(), wanted);
    }
    let folded = crate::audio::pcm::stream(&pcm).frames[0];
    assert_eq!(&render(&mut output, &mut mixer, 256, 2)[..2], &[folded.left, folded.right]);
}

#[test]
#[ignore = "installed chase banks and FXEDIT tunnel, rendered to memory"]
fn installed_surround_chase_and_tunnel() {
    use crate::audio::{Audio, AudioView, HeliFrame, SirenFrame, SirenSource, Volumes, traffic::*};
    use blackbox_pursuit::siren::State;
    use glam::Vec3;
    let path = std::env::var_os("NFSMW_GAME_DIR").unwrap();
    let dir = game_install::GameDir::open(path).unwrap();
    let mut reference = None;
    for channels in [2, 6, 8, WIDTH] {
        let mut audio =
            Audio::with_output(dir.clone(), Volumes { master: 0.35, ..Default::default() }, Some(graph(48000)));
        let mut mixer = Mixer::default();
        audio.update_wet(Some(5));
        render(audio.output.as_mut().unwrap(), &mut mixer, 800, channels);
        assert!(audio.update_wet(Some(5)));
        let mut params = params(0, Placement::Player);
        params.dry = 0.;
        params.wet = 0.7;
        let mut sound = tone(360., 0.1);
        sound.settings.loop_region = None;
        audio.play_shaped(Group::Engine, sound, params).unwrap();
        let data = render(audio.output.as_mut().unwrap(), &mut mixer, 24000, channels);
        let wet = power(data, channels);
        println!("tunnel {channels}ch {wet:.6?}");
        assert!(wet[0] > 0. && wet[1] > 0.);
        if channels > 2 {
            assert!(wet[4] > 0. && wet[5] > 0.);
        }
        let mut totals = [0.; WIDTH];
        let mut peak = 0f32;
        let mut times = Vec::new();
        audit::start();
        let dt = 1. / 60.;
        let view = AudioView::default();
        for tick in 0..360 {
            let t = tick as f32 * dt;
            let position =
                |i: u32| Vec3::new(t * 12. - 36. + i as f32 * 2., if i.is_multiple_of(2) { 4. } else { -4. }, 0.);
            let sources = (0..4)
                .map(|id| SirenSource {
                    id: id + 1,
                    state: State::Wail,
                    position: position(id),
                    velocity: Vec3::X * 12.,
                })
                .collect();
            audio.update_sirens(Some(SirenFrame { dt, sources }), view);
            audio.update_heli(
                Some(HeliFrame {
                    dt,
                    position: position(0) + Vec3::Z * 28.,
                    forward: Vec3::X,
                    velocity: Vec3::X * 12.,
                }),
                view,
            );
            let racers = ["carreragt", "cts", "gti", "supra"]
                .into_iter()
                .enumerate()
                .map(|(i, car)| RacerEmitter {
                    id: 100 + i as u32,
                    body: 100 + i as u64,
                    car: car.into(),
                    position: position(i as u32 + 2),
                    forward: Vec3::X,
                    velocity: Vec3::X * 30.,
                    rpm_pct: 0.4 + t * 0.08,
                    throttle: 1.,
                    wheels_on_ground: 4,
                })
                .collect();
            let emitters = (0..8)
                .map(|i| TrafficEmitter {
                    id: 200 + i,
                    body: u64::from(200 + i),
                    profile: TrafficProfile { horn: Some(11), engine: Some(2), whoosh: Some(9) },
                    position: position(i),
                    forward: Vec3::X,
                    velocity: Vec3::X * 20.,
                })
                .collect();
            audio.update_traffic(
                vec![TrafficSound::Frame(TrafficFrame {
                    dt,
                    listener_position: Vec3::ZERO,
                    listener_forward: Vec3::X,
                    listener_velocity: Vec3::X * 18.,
                    emitters,
                    racers,
                })],
                view,
            );
            let start = Instant::now();
            let samples = render(audio.output.as_mut().unwrap(), &mut mixer, 800, channels);
            times.push(start.elapsed().as_micros());
            for (dst, energy) in totals.iter_mut().zip(power(samples, channels)) {
                *dst += energy;
            }
            peak = samples.iter().fold(peak, |m, v| m.max(v.abs()));
        }
        times.sort_unstable();
        let isolated = audit::finish();
        let delta = 10. * (isolated / *reference.get_or_insert(isolated)).log10();
        println!("isolated dry voices {channels}ch before summing {isolated:.6}, delta {delta:.5} dB");
        assert!(delta.abs() < 0.1);
        let late = times.iter().filter(|v| **v >= 16667).count();
        println!(
            "installed {channels}ch {totals:.4?} total {:.3} peak {peak:.4} us p50 {} p99 {} max {} late {late}/360",
            totals.iter().sum::<f64>(),
            times[180],
            times[356],
            times[359]
        );
        assert!(totals[0] > 0. && totals[1] > 0.);
        if channels > 2 {
            assert!(totals[4] + totals[5] > 0.);
        }
    }
}

#[test]
fn passing_car_moves_from_rear_to_side_to_front_and_releases() {
    for channels in [6, 8] {
        let mut output = graph(48000);
        let mut mixer = Mixer::default();
        let mut voice = output
            .world
            .play(ShapedData {
                data: tone(440., 0.125),
                wet: output.wet.sender(Group::World),
                params: params(32768, Placement::Vehicle),
            })
            .unwrap();
        let mut previous = [0.; WIDTH];
        let mut delta = 0f32;
        let mut total = 0.;
        for tick in 0..106 {
            let angle = (32768 - (tick.min(100) * 32768) / 100) as u16;
            voice.spatial.set(|p| p.azimuth = angle);
            if tick == 101 {
                voice.voice.stop(Tween::default());
            }
            let samples = render(&mut output, &mut mixer, 480, channels);
            let p = power(samples, channels);
            total += p.iter().sum::<f64>();
            if matches!(tick, 0 | 50 | 100 | 105) {
                println!("pass {channels}ch tick {tick}: {p:.4?}");
            }
            match tick {
                0 => assert!(p[4] > 1. && p[5] > 1.),
                50 => assert!(p[channels - 1] > 2.5),
                100 => assert!(p[2] > 3.),
                105 => assert_eq!(p, [0.; WIDTH]),
                _ => {}
            }
            for (i, s) in samples.iter().enumerate() {
                delta = delta.max((s - previous[i % channels]).abs());
                previous[i % channels] = *s;
            }
        }
        println!("pass {channels}ch total {total:.4}, max step {delta:.5}");
        assert!(delta < 0.01);
    }
}

#[test]
fn overhead_movement_and_slot_loss_keep_every_sample() {
    let mut output = graph(48000);
    let mut mixer = Mixer::default();
    let voice = output
        .world
        .play(ShapedData {
            data: tone(400., 0.125),
            wet: output.wet.sender(Group::World),
            params: params(16384, Placement::Rotor(1.)),
        })
        .unwrap();
    let OutputManager::Replay(manager) = &mut output.manager else { unreachable!() };
    let renderer = manager.backend_mut().renderer.as_mut().unwrap();
    let mut data = vec![0.; 480 * WIDTH];
    for (tick, available) in [0, 1, 1, 0, 1].into_iter().enumerate() {
        if tick == 2 {
            voice.spatial.set(|p| p.place = Placement::Rotor(0.6));
        }
        let positions = mixer.spatial(renderer, &mut data, available, true);
        let levels = power(&data, WIDTH);
        println!(
            "rotor update {tick}, slots {available}, position {:?}, bed {:.5}, object {:.5}",
            positions[0], levels[7], levels[DYNAMIC]
        );
        assert!((levels.iter().sum::<f64>() - 3.75).abs() < 0.001);
        assert!(levels[if available == 0 { 7 } else { DYNAMIC }] > 3.74);
        if tick == 1 {
            assert_eq!(positions[0][1], 1.);
        }
        if tick == 2 {
            assert!((positions[0][0] - 0.8).abs() < 1e-6);
            fold_object(&mut data, 0, positions[0]);
            let folded = power(&data, WIDTH);
            assert!(folded[7] > 3.74 && folded[DYNAMIC] == 0.);
        }
    }
}

#[test]
fn rain_and_tunnel_height_preserve_energy() {
    for height in [true, false] {
        let mut frame = [0.; WIDTH];
        pan::diffuse(&mut frame, 8, Frame::new(0.5, -0.25), height);
        assert!((frame.iter().map(|x| x * x).sum::<f32>() - 0.3125).abs() < 1e-6);
        assert_eq!(frame[objects::HEIGHT] != 0., height);
        assert!(frame[DYNAMIC..].iter().all(|v| *v == 0.));
    }
}

#[test]
fn reconnect_and_rate_changes_preserve_the_same_playhead_and_group_controls() {
    let mut output = graph(48000);
    let mut mixer = Mixer::default();
    let voice = output
        .world
        .play(ShapedData {
            data: tone(330., 0.125),
            wet: output.wet.sender(Group::World),
            params: params(16384, Placement::Vehicle),
        })
        .unwrap();
    let mut last = 0.;
    for (rate, channels) in [(48000, 8), (44100, 6), (44100, 2), (96000, 8), (48000, 6)] {
        let OutputManager::Replay(manager) = &mut output.manager else { unreachable!() };
        manager.backend_mut().renderer.as_mut().unwrap().on_change_sample_rate(rate);
        let data = render(&mut output, &mut mixer, rate as usize / 100, channels);
        let p = power(data, channels);
        assert!(p[channels - 1] > 1.);
        assert!(p[0] < 0.001);
        let position = voice.voice.position();
        assert!((position - last).abs() < 0.011);
        last = position;
    }
    assert!(last > 0.039);
    output.world.set_volume(kira::Decibels::SILENCE, Tween::default());
    render(&mut output, &mut mixer, 960, 8);
    assert!(render(&mut output, &mut mixer, 256, 8).iter().all(|v| *v == 0.));
}
