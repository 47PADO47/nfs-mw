use anyhow::{Result, ensure};
use std::time::{Duration, Instant};
// Channel and playback checks use memory only.
use super::super::speaker_output::Format;
use super::*;
use nfsmw_data::xbox_movies::FILMS;

#[test]
fn surround_centre_lfe_and_surrounds_remain_discrete() {
    for channels in [6, 8] {
        let format = Format { channels, rate: 48000 };
        for source in 0..6 {
            let mut frame = [0; 6];
            frame[source] = 16384;
            let mut mix = Mix::default();
            mix.frames.extend([frame; 1200]);
            let mut out = vec![1.; channels * 960];
            assert!(mix.render(&mut out, format, 0.5, false));
            assert!((mix.cursor - 882.).abs() < 1e-6);
            let dst = if source < 4 { source } else { channels + source - 6 };
            assert!(out[dst] > 0. && out[dst] < 0.001);
            for (i, &v) in out[channels * 959..].iter().enumerate() {
                assert_eq!(v, if i == dst { 0.25 } else { 0. });
            }
        }
    }
}

#[test]
fn surround_fades_across_short_buffers_and_pauses_without_consuming_the_clip() {
    let mut mix = Mix::default();
    let format = Format { channels: 6, rate: 44100 };
    mix.frames.extend([[16384; 6]; 3000]);
    let mut out = [0.; 6 * 147];
    for _ in 0..3 {
        assert!(mix.render(&mut out, format, 1., false));
    }
    assert_eq!(mix.volume, 1.);
    for _ in 0..4 {
        assert!(mix.render(&mut out, format, 0., true));
    }
    assert_eq!(out, [0.; 6 * 147]);
    assert_eq!(mix.cursor, 882.);
    assert!(mix.render(&mut out, format, 1., false));
    assert!(out[0] > 0. && out[0] < 0.002);
    mix.frames.clear();
    assert!(!mix.render(&mut out, format, 1., false));
}

#[test]
fn surround_level_table_only_covers_the_measured_tracks() {
    assert_eq!(FILMS.iter().filter(|film| mix::level(film.stem).is_some()).count(), 26);
    assert_eq!(mix::level("ealogo"), None);
    assert_eq!(mix::level("bounty_tutorial"), None);
    assert!(mix::level("blacklist_01").unwrap() > 1.5);
    assert!(mix::level("storyfmv_saf25").unwrap() < 0.75);
}

#[test]
fn surround_failure_recovers_the_running_stereo_handle_at_its_level() {
    use crate::audio::{multichannel::Mixer, output, replay::ReplayBackend};
    let mut output = output::tracks::<ReplayBackend>(48000, |m| OutputManager::Replay(Box::new(m))).unwrap();
    let (tx, rx) = mpsc::sync_channel(2);
    tx.send(vec![[0, 0, 8192, 0, 0, 0]; 13000]).unwrap();
    drop(tx);
    let mut mix = Mix::default();
    mix.frames.reserve(44100);
    let alternate = Playback { rx, enabled: Arc::new(AtomicBool::new(true)), mix, gain: 1., blend: 0., playing: false };
    let pc = StaticSoundData {
        sample_rate: 48000,
        frames: vec![Frame::from_mono(0.125); 48000].into(),
        settings: Default::default(),
        slice: None,
    };
    output.movie.play(Movie { pc, alternate: Some(alternate) }).unwrap();
    let OutputManager::Replay(manager) = &mut output.manager else { unreachable!() };
    let renderer = manager.backend_mut().renderer.as_mut().unwrap();
    let mut mixer = Mixer::default();
    let mut samples = vec![0.; 8 * 2048];
    mixer.render(renderer, &mut samples, 8);
    assert_eq!(&samples[samples.len() - 8..], &[0., 0., 0.25, 0., 0., 0., 0., 0.]);
    output.movie.pause(Default::default());
    for _ in 0..3 {
        mixer.render(renderer, &mut samples, 8);
    }
    assert!(samples.iter().all(|v| *v == 0.));
    output.movie.resume(Default::default());
    for _ in 0..10 {
        mixer.render(renderer, &mut samples, 8);
    }
    assert_eq!(&samples[samples.len() - 8..], &[0.125, 0.125, 0., 0., 0., 0., 0., 0.]);
}

#[test]
#[ignore = "requires an English PC install and imported Xbox movies, renders into memory only"]
fn xbox_surround_render_movie_in_memory() -> Result<()> {
    use crate::movie::MoviePlayback;
    use anyhow::Context;
    use nfsmw_data::xbox_movies::MOD_ID;
    let mut dir = game_install::GameDir::open(std::env::var("NFSMW_GAME_DIR")?)?;
    dir.add_overlay(MOD_ID, std::env::var("NFSMW_XBOX_FILES")?, -100)?;
    let mut movie = MoviePlayback::open(&dir, "blacklist_01", 0.)?;
    let start = Instant::now();
    let clip = loop {
        movie.advance(0.);
        if let Some(clip) = movie.take_clip() {
            break clip;
        }
        ensure!(!movie.finished() && start.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(1));
    };
    let track = clip.surround.context("missing imported soundtrack")?;
    let gain = clip.gain * mix::level(track.stem()).unwrap();
    let format = Format { channels: 8, rate: 48000 };
    let mut mix = Mix::default();
    let mut peak = [0f32; 8];
    let mut blocks = 0;
    let mut out = vec![0.; 480 * 8];
    track.audio(|block| {
        mix.frames.extend(block);
        while mix.buffered() >= 443 {
            assert!(mix.render(&mut out, format, gain, false));
            for frame in out.as_chunks::<8>().0 {
                for (p, v) in peak.iter_mut().zip(frame) {
                    assert!(v.is_finite());
                    *p = p.max(v.abs());
                }
            }
            mix.discard_old();
            blocks += 1;
        }
        true
    })?;
    println!("{blocks} ten-ms buffers, 7.1 peaks {peak:?}");
    assert!((f64::from(blocks) / 100. - clip.pcm.duration_secs()).abs() < 0.1);
    assert_eq!(&peak[4..6], &[0., 0.]);
    for i in [0, 1, 2, 3, 6, 7] {
        assert!(peak[i] > 0. && peak[i] < 1.);
    }
    Ok(())
}
