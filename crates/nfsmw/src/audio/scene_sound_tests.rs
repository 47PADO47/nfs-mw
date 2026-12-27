//! A movie's sound stops with its movie (run out, skipped, stopped), and a scene change takes every scene-owned stream
//! along. Headless: the real mixer renders into memory, nothing reaches a device.
use super::super::nis::NisAudioRequest;
use super::super::{Audio, Group};
use crate::viewer::{Clip, Scene};
use ea_audio::Pcm;
use game_install::GameDir;

/// Ten seconds of a 440 Hz tone at 22050 Hz, mono: a stand-in for a movie's sound.
fn tone() -> Pcm {
    let rate = 22_050;
    let samples = (0..rate * 10)
        .map(|i| ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 12_000.0) as i16)
        .collect();
    Pcm { sample_rate: rate, channels: 1, samples, loop_range: None }
}

/// The tone at the linear gain `gain`.
fn clip(gain: f32) -> Clip {
    Clip {
        pcm: tone(),
        gain,
        #[cfg(windows)]
        surround: None,
    }
}

/// A scene that plays a movie: it hands its sound over once and says whether the movie still plays.
#[derive(Default)]
pub(crate) struct MovieStandIn {
    pub clip: Option<Clip>,
    pub playing: bool,
    pub nis: Option<NisAudioRequest>,
}

impl Scene for MovieStandIn {
    fn title(&self) -> String {
        String::new()
    }
    fn init(&mut self, _: &mut dyn blackbox_gfx::RenderBackend) -> anyhow::Result<()> {
        Ok(())
    }
    fn update(&mut self, _: &mut dyn blackbox_gfx::RenderBackend, _: &crate::input::ActionState, _: f32) {}
    fn frame(&mut self, _: f32) -> (blackbox_gfx::FrameParams, &[blackbox_gfx::Instance]) {
        unreachable!()
    }
    fn take_clip(&mut self) -> Option<Clip> {
        self.clip.take()
    }
    fn clip_playing(&self) -> bool {
        self.playing
    }
    fn nis_audio(&self) -> Option<&NisAudioRequest> {
        self.nis.as_ref()
    }
}

/// An audio over an empty folder with the headless mixer, and a trace file for it.
fn rig(name: &str) -> (Audio, std::path::PathBuf, tempdir::Dir) {
    let dir = tempdir::Dir::new(name);
    let audio = Audio::replay(GameDir::open(dir.path()).unwrap(), 48_000);
    let trace = dir.path().join("trace.jsonl");
    audio.trace.start(&trace).unwrap();
    (audio, trace, dir)
}

/// Renders `seconds` of output at 60 frames a second, following `scene` each frame as the plugin does. Returns the
/// loudest sample of the last frame.
fn run(audio: &mut Audio, scene: &mut MovieStandIn, seconds: f32) -> f32 {
    let mut last = 0.0;
    for _ in 0..(seconds * 60.0).round() as usize {
        audio.follow_clip(scene);
        audio.update_nis(scene.nis_audio());
        audio.trace.advance(1.0 / 60.0);
        last = audio.render_replay(800).iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    }
    last
}

fn trace_lines(audio: &mut Audio, path: &std::path::Path) -> Vec<String> {
    audio.trace.stop();
    std::fs::read_to_string(path).unwrap().lines().map(str::to_owned).collect()
}

#[test]
fn overlapping_presentations_mute_world_and_engine_until_both_clear() {
    let (mut audio, trace, _dir) = rig("presentation");
    for group in [Group::World, Group::Engine] {
        audio.play(group, super::super::pcm::sound(&tone())).unwrap();
    }
    let peak = |audio: &mut Audio| {
        audio.render_replay(4_800);
        audio.render_replay(800).iter().fold(0.0_f32, |max, sample| max.max(sample.abs()))
    };
    assert!(peak(&mut audio) > 0.05);
    audio.set_presentation_mix(Some(true), false);
    assert!(peak(&mut audio) < 0.001);
    audio.set_presentation_mix(Some(true), true);
    audio.set_presentation_mix(None, true);
    assert!(peak(&mut audio) < 0.001);
    audio.play_music(super::super::pcm::sound(&tone())).unwrap();
    assert!(peak(&mut audio) > 0.05, "the movie's own track plays");
    audio.stop_music("test");
    assert!(peak(&mut audio) < 0.001);
    audio.set_presentation_mix(None, false);
    assert!(peak(&mut audio) > 0.05, "the retained world voices resume");
    assert!(
        trace_lines(&mut audio, &trace).iter().any(|line| line.contains("presentation_mix") && line.contains("resume"))
    );
}

#[test]
fn a_movie_plays_at_its_own_level_whatever_the_volume_options_say() {
    use super::super::Volumes;
    let heard = |gain: f32, volumes: Volumes| {
        let (mut audio, _trace, _dir) = rig("level");
        audio.set_volumes(volumes);
        run(&mut audio, &mut MovieStandIn { clip: Some(clip(gain)), playing: true, nis: None }, 1.0)
    };
    let full = Volumes { master: 1.0, music: 1.0, sfx: 1.0, engine: 1.0, hud: 1.0 };
    let story = heard(1.0, full);
    assert!((story - 12_000.0 / 32_768.0).abs() < 0.01, "full level plays the recording as it is: {story}");
    let silent = Volumes { master: 1.0, music: 0.0, sfx: 0.0, engine: 0.0, hud: 0.0 };
    assert!((heard(1.0, silent) - story).abs() < 0.001, "no option but the master moves a movie");
    let rival = heard(65.0 / 127.0, silent);
    assert!((rival / story - 65.0 / 127.0).abs() < 0.005, "the clip's gain is heard: {rival} of {story}");
    assert!((heard(1.0, Volumes { master: 0.5, ..full }) / story - 0.5).abs() < 0.005, "the master moves it");
}

#[test]
fn a_skipped_movie_takes_its_sound_along_while_the_scene_stays() {
    let (mut audio, trace, _dir) = rig("skip");
    let mut scene = MovieStandIn { clip: Some(clip(1.0)), playing: true, nis: None };
    assert!(run(&mut audio, &mut scene, 2.0) > 0.05, "the movie's sound plays");
    assert_eq!(audio.active_streams(), ["movie"]);
    // Skipped at 2 s: the scene stays in the window (a world story movie), the movie is over.
    scene.playing = false;
    run(&mut audio, &mut scene, 0.1);
    assert!(audio.active_streams().is_empty(), "left playing: {:?}", audio.active_streams());
    assert!(run(&mut audio, &mut scene, 0.5) < 0.01, "nothing is heard after the skip");
    let lines = trace_lines(&mut audio, &trace);
    let start = lines.iter().find(|l| l.contains("\"stream_start\"") && l.contains("\"movie\"")).expect("start");
    let stop = lines.iter().find(|l| l.contains("\"stream_stop\"") && l.contains("movie over")).expect("stop");
    let instance = |line: &str| line.split("\"instance\":").nth(1).unwrap().split(',').next().unwrap().to_owned();
    assert_eq!(instance(start), instance(stop), "the stop names the stream it stops");
}

#[test]
fn a_movie_that_runs_out_is_recorded_as_ended() {
    let (mut audio, trace, _dir) = rig("end");
    let mut short = tone();
    short.samples.truncate(22_050);
    let mut scene = MovieStandIn { clip: Some(Clip { pcm: short, ..clip(1.0) }), playing: true, nis: None };
    run(&mut audio, &mut scene, 1.5);
    scene.playing = false;
    run(&mut audio, &mut scene, 0.1);
    let lines = trace_lines(&mut audio, &trace);
    assert!(lines.iter().any(|l| l.contains("\"stream_end\"") && l.contains("movie over")), "{lines:#?}");
}

#[test]
fn a_scene_change_stops_the_movie_and_the_nis_take() {
    let (mut audio, trace, _dir) = rig("change");
    let mut scene = MovieStandIn { clip: Some(clip(1.0)), playing: true, nis: None };
    run(&mut audio, &mut scene, 0.5);
    let nis = audio.play(Group::Sfx, super::super::pcm::sound(&tone())).unwrap();
    audio.nis.set_voice(nis);
    run(&mut audio, &mut scene, 0.1);
    assert_eq!(audio.active_streams(), ["movie", "nis ?"]);
    assert!(audio.follow_scene_change(1), "the host's count moved on");
    assert!(!audio.follow_scene_change(1), "the same change is followed once");
    run(&mut audio, &mut MovieStandIn::default(), 0.1);
    assert!(audio.active_streams().is_empty(), "left playing: {:?}", audio.active_streams());
    let lines = trace_lines(&mut audio, &trace);
    assert!(
        lines.iter().any(|l| l.contains("\"stream_stop\"") && l.contains("scene changed") && l.contains("\"movie\""))
    );
    assert!(
        lines.iter().any(|l| l.contains("\"stream_stop\"") && l.contains("scene changed") && l.contains("\"nis\""))
    );
}

#[test]
fn a_nis_take_stops_when_the_scene_no_longer_asks_for_it() {
    let (mut audio, trace, _dir) = rig("nis");
    let request = NisAudioRequest { scene: Some("IntroNis01".into()), countdown: false, serial: 1 };
    let mut scene = MovieStandIn { nis: Some(request), ..MovieStandIn::default() };
    run(&mut audio, &mut scene, 0.1);
    // The empty folder has no NIS stream; stand in for the take that would have started.
    let voice = audio.play(Group::Sfx, super::super::pcm::sound(&tone())).unwrap();
    audio.nis.set_voice(voice);
    run(&mut audio, &mut scene, 1.9);
    assert!(audio.nis_playing());
    // Skipped at 2 s: the player hands back no request.
    scene.nis = None;
    assert!(run(&mut audio, &mut scene, 0.5) < 0.01, "nothing is heard after the skip");
    assert!(audio.active_streams().is_empty(), "left playing: {:?}", audio.active_streams());
    let lines = trace_lines(&mut audio, &trace);
    assert!(lines.iter().any(|l| l.contains("\"stream_stop\"") && l.contains("request changed")), "{lines:#?}");
}

#[test]
fn a_nis_skip_is_taken_once() {
    super::super::nis::note_skip();
    super::super::nis::note_skip();
    let (mut audio, _trace, _dir) = rig("skip-once");
    audio.follow_nis_speech();
    assert!(!super::super::nis::skip_pending(), "the skip was taken");
}

/// A folder under the temp directory, removed when dropped.
mod tempdir {
    pub struct Dir(std::path::PathBuf);
    impl Dir {
        pub fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("nfsmw-scene-sound-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        pub fn path(&self) -> &std::path::Path {
            &self.0
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[test]
fn a_line_discarded_while_paused_is_silent_when_the_speech_track_returns() {
    use crate::audio::speech::{KiraSink, Sink};
    let (mut audio, _path, _dir) = rig("discard-held-speech");
    let track = audio.output().unwrap().manager.add_sub_track(Default::default()).unwrap();
    let mut speech = KiraSink::new(Some(track));
    let peak = |audio: &mut Audio| audio.render_replay(4800).iter().copied().map(f32::abs).fold(0.0, f32::max);
    speech.play(&tone()).unwrap();
    assert!(peak(&mut audio) > 0.01);
    speech.set_paused(true);
    assert!(peak(&mut audio) < 0.001);
    speech.stop();
    speech.set_paused(false);
    assert!(peak(&mut audio) < 0.001);
    speech.play(&tone()).unwrap();
    assert!(peak(&mut audio) > 0.01);
}

#[test]
fn repeated_pauses_hold_the_movie_and_scene_voice_without_restarting_either() {
    let (mut audio, path, _dir) = rig("pause-movie-voice");
    let mut movie = MovieStandIn { clip: Some(clip(1.0)), playing: true, nis: None };
    audio.follow_clip(&mut movie);
    let voice = audio.play(Group::Sfx, super::super::pcm::sound(&tone())).unwrap();
    audio.nis.set_voice(voice);
    let peak =
        |audio: &mut Audio, frames| audio.render_replay(frames).iter().copied().map(f32::abs).fold(0.0, f32::max);
    for pass in 1..=4 {
        assert!(peak(&mut audio, 4800) > 0.01);
        audio.set_race_paused(true);
        assert!(peak(&mut audio, 4800) < 0.001);
        let at = audio.music.as_ref().unwrap().0.position();
        assert!((at - f64::from(pass) * 0.1).abs() < 0.001, "movie clock at {at}");
        assert!(peak(&mut audio, 4800) < 0.001);
        assert_eq!(audio.music.as_ref().unwrap().0.position(), at);
        assert!(audio.nis_playing());
        audio.set_race_paused(false);
    }
    audio.set_race_paused(true);
    audio.follow_scene_change(1);
    audio.set_race_paused(false);
    assert!(audio.active_streams().is_empty());
    assert!(peak(&mut audio, 4800) < 0.001);
    let trace = trace_lines(&mut audio, &path);
    assert_eq!(trace.iter().filter(|l| l.contains("stream_start") && l.contains("movie")).count(), 1);
    assert_eq!(trace.iter().filter(|l| l.contains("gameplay_audio") && l.contains("pause")).count(), 5);
}

#[test]
fn the_driving_mix_stays_silent_from_the_first_covered_block_through_nested_handoffs() {
    for group in [Group::Engine, Group::World] {
        let (mut audio, path, _dir) = rig("story-handoff");
        let play = |audio: &mut Audio| audio.play(group, super::super::pcm::sound(&tone())).unwrap();
        let _old = play(&mut audio);
        let peak = |audio: &mut Audio| audio.render_replay(800).iter().copied().map(f32::abs).fold(0.0, f32::max);
        assert!(peak(&mut audio) > 0.01);
        for (photo, movie, covered) in
            [(Some(true), false, false), (None, false, true), (None, true, false), (None, false, true)]
        {
            audio.set_scene_mix(photo, movie, covered);
            assert!(peak(&mut audio) < 0.0001, "{group:?} leaked at the cut");
        }
        let _new = play(&mut audio);
        for frame in 0..120 {
            audio.set_race_paused((10..30).contains(&frame));
            audio.set_scene_mix(None, false, true);
            assert!(peak(&mut audio) < 0.0001, "{group:?} leaked on covered frame {frame}");
        }
        audio.set_scene_mix(None, false, false);
        assert!(peak(&mut audio) > 0.01);
        let log = trace_lines(&mut audio, &path);
        assert_eq!(log.iter().filter(|l| l.contains("presentation_mix") && l.contains("resume")).count(), 1);
    }
}
