//! Channel and playback checks use memory only.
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
    use kira::sound::static_sound::StaticSoundData;
    let dir = std::env::temp_dir().join(format!("nfsmw-movie-speakers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut audio = Audio::replay(game_install::GameDir::open(&dir).unwrap(), 48000);
    let _ = std::fs::remove_dir(&dir);
    let sound = StaticSoundData {
        sample_rate: 48000,
        frames: vec![kira::Frame::from_mono(0.5); 48000].into(),
        settings: Default::default(),
        slice: None,
    };
    audio.play_music(sound.volume(volume::decibels(0.5))).unwrap();
    let control = Arc::new(Mutex::new(Control::default()));
    let (tx, rx) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let _ = rx.recv();
    });
    audio.surround = Some(Playback { control: control.clone(), worker, pc_gain: 0.5, switched: false });
    let last = |audio: &mut Audio| *audio.render_replay(2048).last().unwrap();
    audio.update_surround();
    assert!((last(&mut audio) - 0.25).abs() < 1e-5);
    control.lock().unwrap().ready = true;
    audio.update_surround();
    assert!(last(&mut audio).abs() < 1e-5);
    audio.set_race_paused(true);
    audio.update_surround();
    assert!(control.lock().unwrap().paused);
    audio.render_replay(2048);
    audio.render_replay(2048);
    let held = audio.music.as_ref().unwrap().0.position();
    audio.render_replay(2048);
    assert_eq!(audio.music.as_ref().unwrap().0.position(), held);
    audio.set_race_paused(false);
    drop(tx);
    let start = Instant::now();
    while audio.surround.is_some() {
        audio.update_surround();
        assert!(start.elapsed() < Duration::from_secs(2));
        thread::yield_now();
    }
    assert!((last(&mut audio) - 0.25).abs() < 1e-5);
    assert!(control.lock().unwrap().stop);
    audio.render_replay(2048);
    assert!(audio.music.as_ref().unwrap().0.position() > held);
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
