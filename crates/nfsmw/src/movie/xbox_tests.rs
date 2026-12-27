//! CPU-only checks of the optional picture track and the original movie clock.

use super::{Frame, Pictures};
use blackbox_movie::YuvFrame;
use std::sync::mpsc;

#[test]
fn xbox_holds_a_repeat_only_until_the_next_timestamp_and_never_waits() {
    let (tx, queue) = mpsc::sync_channel(2);
    let mut track = Pictures { queue, current: None, next: None };
    let frame = |index| Frame { index, image: YuvFrame { y: vec![index as u8], ..Default::default() } };
    assert!(track.at(0).is_none());
    tx.send(frame(2)).unwrap();
    tx.send(frame(5)).unwrap();
    assert!(track.at(1).is_none());
    assert_eq!(track.at(2).unwrap().y, [2]);
    assert_eq!(track.at(4).unwrap().y, [2]);
    assert_eq!(track.at(5).unwrap().y, [5]);
    assert!(track.at(6).is_none());
    drop(tx);
    assert!(track.at(7).is_none());
}

#[cfg(windows)]
mod installed {
    use crate::movie::xbox;
    use crate::movie::{MoviePlayback, wmf};
    use anyhow::{Context, Result};
    use game_install::GameDir;
    use nfsmw_data::xbox_movies::{FILMS, MOD_ID};
    use std::{
        env,
        path::PathBuf,
        thread,
        time::{Duration, Instant},
    };

    fn files() -> Result<PathBuf> {
        Ok(PathBuf::from(env::var_os("NFSMW_XBOX_FILES").context("imported movie mod files folder")?))
    }

    #[test]
    #[ignore = "requires the English PC game, imported Xbox movies and the Windows decoder"]
    fn xbox_surround_decode_all_audio() -> Result<()> {
        let root = files()?.join("XBOX_MOVIES").canonicalize()?;
        let pc = PathBuf::from(env::var_os("NFSMW_GAME_DIR").context("PC")?).join("MOVIES");
        let mut count = 0;
        for film in FILMS {
            if film.stem == "ealogo" || film.stem.ends_with("_tutorial") {
                continue;
            }
            let mut active = [false; 6];
            let mut frames = 0;
            wmf::audio(&root.join(film.file()), |block| {
                frames += block.len();
                for frame in block {
                    for (used, v) in active.iter_mut().zip(frame) {
                        *used |= v != 0;
                    }
                }
                true
            })
            .with_context(|| film.stem)?;
            println!("{} {frames} frames {active:?}", film.stem);
            assert!(active.iter().enumerate().all(|(i, v)| *v || i == 3 && film.stem == "psa"));
            // Several story movies have audio beyond the last picture. Compare
            // soundtrack to soundtrack. Only the attract loop has an extra Xbox tail.
            let file = pc.join(format!("{}_english_ntsc.vp6", film.stem));
            let pcm = crate::movie::sound::decode(&file, &false.into())?.context("missing PC audio")?;
            let tail = if film.stem == "attract_movie" { 0.470 } else { 0. };
            let delta = frames as f64 / 44100. - pcm.duration_secs();
            assert!((delta - tail).abs() < 0.005, "{} audio difference {delta}", film.stem);
            count += 1;
        }
        assert_eq!(count, 26);
        Ok(())
    }

    #[test]
    #[ignore = "requires imported Xbox movies and the Windows decoder"]
    fn xbox_media_foundation_decodes_all_samples() -> Result<()> {
        let root = files()?.join("XBOX_MOVIES").canonicalize()?;
        for film in FILMS {
            let mut last = None;
            let mut frames = 0;
            let path = root.join(film.file());
            wmf::read(&path, film.size, |time, image| {
                assert_eq!(image.y.len(), (film.size[0] * film.size[1]) as usize);
                assert!(last.is_none_or(|t| time >= t));
                if frames == 0 {
                    assert!(time.abs() < 170_000, "{}: {time}", film.stem);
                }
                last = Some(time);
                frames += 1;
                true
            })
            .with_context(|| film.stem)?;
            println!("{} {frames} frames, last {:?}", film.stem, last);
            assert_eq!(frames, film.samples, "{}", film.stem);
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires a PC install and a folder with a deliberately damaged test WMV"]
    fn xbox_damaged_movie_uses_the_pc_picture() -> Result<()> {
        let mut dir = GameDir::open(PathBuf::from(env::var_os("NFSMW_GAME_DIR").context("PC")?))?;
        dir.add_overlay(
            MOD_ID,
            PathBuf::from(env::var_os("NFSMW_XBOX_DAMAGED").context("damaged movie folder")?),
            -100,
        )?;
        let choice = xbox::alternative(&dir, "blacklist_01_english_ntsc.vp6").context("missing test overlay")?;
        let (tx, _) = std::sync::mpsc::sync_channel(1);
        assert!(xbox::decode(choice, 0, &tx).is_err());
        play(&dir, false)?;
        Ok(())
    }

    #[test]
    #[ignore = "requires imported Xbox movies and the English PC game"]
    fn xbox_playback_and_pc_sound() -> Result<()> {
        let mut dir = GameDir::open(PathBuf::from(env::var_os("NFSMW_GAME_DIR").context("PC")?))?;
        let pc = play(&dir, false)?;
        dir.add_overlay(MOD_ID, files()?, -100)?;
        let hd = play(&dir, true)?;
        assert_eq!(pc, hd);
        crate::i18n::start(&dir, Some("en".parse().unwrap()));
        for film in FILMS {
            let file = format!("{}_english_ntsc.vp6", film.stem);
            assert!(xbox::alternative(&dir, &file).is_some(), "{file}");
        }
        assert!(xbox::alternative(&dir, "psa_german_pal.vp6").is_none());
        let tutorial = MoviePlayback::open(&dir, "bounty_tutorial", 5.4)?;
        let (first, second) = tutorial.subtitle_lines();
        assert!(first.is_some() && second.is_some());
        drop(tutorial);
        if let Some(intro) = env::var_os("NFSMW_TEST_INTRO_FILES") {
            assert!(xbox::alternative(&dir, "psa_english_ntsc.vp6").is_some());
            dir.add_overlay("test.intro", PathBuf::from(intro), 500)?;
            assert!(xbox::alternative(&dir, "psa_english_ntsc.vp6").is_none());
        }
        Ok(())
    }

    fn play(dir: &GameDir, hd: bool) -> Result<(usize, f32, f64)> {
        use crate::devtools::trace::process_counters;
        let cpu = process_counters().0.unwrap();
        let start = Instant::now();
        let mut movie = MoviePlayback::open(dir, "blacklist_01", 0.)?;
        while !movie.loaded() {
            movie.advance(0.);
            assert!(!movie.finished() && start.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(1));
        }
        let sound = movie.take_clip().context("missing PC audio")?;
        let mut count = 0;
        let mut high = 0;
        let mut first = None;
        let loaded = start.elapsed();
        let clock = Instant::now();
        let mut rss = 0.;
        for tick in 1..=240 {
            let at = Duration::from_secs_f64(tick as f64 / 60.);
            thread::sleep(at.saturating_sub(clock.elapsed()));
            movie.advance(1. / 60.);
            if let Some(picture) = movie.picture()
                && picture.rgba.is_some()
            {
                count += 1;
                if picture.size == [1280, 720] {
                    assert_eq!(picture.fit, crate::viewer::Fit::Contain(16. / 9.));
                    assert_eq!(picture.view, [0., 0., 1., 1.]);
                    first.get_or_insert(tick);
                    high += 1;
                }
            }
            if tick % 15 == 0 {
                for (key, value) in process_counters().1 {
                    if key == "working_set_bytes" {
                        rss = f64::max(rss, value);
                    }
                }
            }
        }
        let seconds = process_counters().0.unwrap() - cpu;
        println!(
            "Xbox {hd} loaded {loaded:?} first HD tick {first:?} frames {count} HD {high} CPU {seconds:.3}s peak sampled RSS {:.1} MiB",
            rss / 1048576.
        );
        assert!(count >= 100);
        assert_eq!(high > 80, hd);
        // Only a verified overlay may supply audio. A damaged WMV has a candidate but cannot play.
        assert_eq!(sound.surround.as_ref().is_some_and(|track| track.verify().is_ok()), hd);
        let before = movie.elapsed();
        movie.advance(0.);
        assert_eq!(movie.elapsed(), before);
        movie.skip();
        assert!(movie.finished());
        Ok((sound.pcm.samples.len(), sound.gain, movie.duration().unwrap()))
    }
}
