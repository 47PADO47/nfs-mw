//! Countdown request switching, prefetch ownership and audible output through the play wrapper.
use super::*;
use crate::viewer::Scene;

struct Request(NisAudioRequest);

impl Scene for Request {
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
    fn nis_audio(&self) -> Option<&NisAudioRequest> {
        Some(&self.0)
    }
}

#[test]
#[ignore = "needs installed NIS stream; verifies production request switch and countdown output"]
fn installed_race_presentation_countdown_request_reaches_audible_output() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    for (scene, take) in [("IntroNis02", 11), ("IntroNis04", 15), ("IntroNis06", 19)] {
        let tables = tables(&dir).unwrap();
        let selected = nfsmw_data::sound::nis_countdown_take(&tables.index, &tables.sentences, scene).unwrap();
        assert_eq!(
            tables.index.banks()[selected.bank].header.event,
            0x4023,
            "race starts must use the native start bank, not arrest audio"
        );
        assert_eq!(selected.take, take, "{scene}: wrong countdown recording");
        let full: Slot = Arc::new(Mutex::new(Some(load(&dir, scene, false))));
        let countdown: Slot = Arc::new(Mutex::new(Some(load(&dir, scene, true))));
        *lock(&PREFETCHED) =
            Some(Prefetched { scene: scene.into(), full: Some(full), countdown: Some(countdown.clone()) });
        let mut audio = Audio::replay(dir.clone(), 48000);
        let full_request = NisAudioRequest { scene: Some(scene.into()), countdown: false, serial: 0 };
        audio.update_nis(Some(&full_request));
        audio.update_nis(Some(&full_request));
        let request = Request(NisAudioRequest { countdown: true, ..full_request });
        let wrapped = crate::frontend::Pausable::new(Box::new(request), Default::default());
        audio.update_nis(wrapped.nis_audio());
        assert!(
            Arc::ptr_eq(&audio.nis.pending.as_ref().unwrap().1, &countdown),
            "countdown must use its prefetched section"
        );
        audio.update_nis(wrapped.nis_audio());
        let mut peak = 0.0_f32;
        for _ in 0..180 {
            audio.update_nis(wrapped.nis_audio());
            for sample in audio.render_replay(800) {
                peak = peak.max(sample.abs());
            }
        }
        assert!(peak > 0.001, "{scene}: countdown window is silent: {peak}");
        let restart_take: Slot = Arc::new(Mutex::new(Some(load(&dir, scene, true))));
        *lock(&PREFETCHED) =
            Some(Prefetched { scene: scene.into(), full: None, countdown: Some(restart_take.clone()) });
        let restart = NisAudioRequest { scene: Some(scene.into()), countdown: true, serial: 1 };
        audio.update_nis(Some(&restart));
        assert!(Arc::ptr_eq(
            &audio.nis.pending.as_ref().expect("restart must replay the same countdown").1,
            &restart_take
        ));
        audio.update_nis(Some(&restart));
        assert!(audio.nis.voice.is_some(), "restarted countdown must reach the output");
    }
}

#[test]
#[ignore = "needs installed speech data, uses the offline mixer"]
fn installed_opening_speech_plays_once_and_a_skip_cancels_the_cue() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let mut audio = Audio::replay(dir, 48000);
    audio.set_speech_volume(1.0);
    note_dday_speech();
    note_skip();
    audio.follow_nis_speech();
    let id = audio.speech().unwrap().dispatcher().find("D_Day").unwrap().id;
    assert!(!audio.speech().unwrap().dispatcher().is_queued(id));
    note_dday_speech();
    audio.follow_nis_speech();
    assert!(audio.speech().unwrap().dispatcher().is_queued(id));
    let mut peak = 0.0_f32;
    for _ in 0..180 {
        audio.follow_nis_speech();
        audio.update_speech(1.0 / 60.0);
        for sample in audio.render_replay(800) {
            peak = peak.max(sample.abs());
        }
    }
    let speech = audio.speech().unwrap();
    assert_eq!(speech.said(), 1, "{:?}", speech.last_error());
    assert!(peak > 0.001, "opening speech is silent");
    eprintln!("opening speech event {id}, peak {peak}");
}

#[test]
#[ignore = "needs installed cinematic streams, uses the offline mixer"]
fn installed_prologue_streams_reach_the_mix() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    for scene in ["IntroNisDD", "GenericStart", "IntroNis05", "IntroNis10", "EndingNis03", "IntroNis04"] {
        let mut audio = Audio::replay(dir.clone(), 48000);
        let request = NisAudioRequest { scene: Some(scene.into()), countdown: false, serial: 0 };
        let full = Arc::new(Mutex::new(Some(load(&dir, scene, false))));
        audio.nis.requested.set(Some(&request));
        audio.nis.pending = Some((scene.into(), full));
        let mut peak = 0.0_f32;
        for _ in 0..240 {
            audio.update_nis(Some(&request));
            for sample in audio.render_replay(800) {
                peak = peak.max(sample.abs());
            }
        }
        eprintln!("{scene} peak {peak}");
        assert!(peak > 0.001, "{scene} is silent");
    }
}

#[test]
fn pending_decode_measures_only_time_that_the_scene_could_advance() {
    let start = Instant::now();
    let mut nis = NisAudio::default();
    nis.asked = Some(start);
    let ms = |n| start + Duration::from_millis(n);
    nis.hold_decode_clock(true, ms(13));
    nis.hold_decode_clock(true, ms(1000));
    nis.hold_decode_clock(false, ms(2013));
    assert_eq!(ms(2020).duration_since(nis.asked.unwrap()), Duration::from_millis(20));
    nis.hold_decode_clock(true, ms(2025));
    nis.asked = Some(ms(2040));
    nis.hold_decode_clock(false, ms(3100));
    assert_eq!(nis.asked, Some(ms(3100)));
}

#[test]
fn a_completed_decode_waits_for_resume_and_cannot_start_after_cancellation() {
    let dir = std::env::temp_dir().join(format!("nfsmw-pending-nis-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut audio = Audio::replay(GameDir::open(&dir).unwrap(), 48_000);
    std::fs::remove_dir(&dir).unwrap();
    let request = NisAudioRequest { scene: Some("example".into()), ..Default::default() };
    let pending: Slot = Arc::new(Mutex::new(Some(Ok(None))));
    audio.nis.requested.set(Some(&request));
    audio.nis.pending = Some(("example".into(), pending.clone()));
    audio.set_race_paused(true);
    audio.update_nis(Some(&request));
    assert!(audio.nis.pending.is_some());
    audio.set_race_paused(false);
    audio.update_nis(None);
    assert!(audio.nis.pending.is_none());
    assert!(lock(&pending).is_some(), "a superseded decode must never reach the output");
}
