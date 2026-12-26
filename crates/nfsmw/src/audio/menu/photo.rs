//! The photo entrance's authored camera cue, independent of menu acceptance sounds.
use std::cell::Cell;

use super::{Audio, EffectModule, Group, MenuPlayer, Running};

thread_local! {
    static PENDING: Cell<bool> = const { Cell::new(false) };
    static TRANSITION: Cell<bool> = const { Cell::new(false) };
    static ANSWERED: Cell<bool> = const { Cell::new(false) };
}

pub fn request_photo_transition() {
    TRANSITION.with(|pending| pending.set(true));
}

pub(super) fn take_transition() -> bool {
    TRANSITION.with(|pending| pending.replace(false))
}

pub(super) fn start_transition(audio: &mut Audio) {
    let view = audio.speedbreaker.view;
    audio.trace.note("photo_transition_trigger", "game_camera");
    audio.update_world_effect_audio(
        vec![crate::audio::WorldEffectAudio {
            effect: 0,
            zone: nfsmw_data::sound::CollisionZone::default(),
            // No place: the moment follows the player's car (`race-presentation-followup.md`).
            position: glam::Vec3::ZERO,
            magnitude: 1.0,
            moment: Some(blackbox_attrib::vlt_hash("game_camera")),
        }],
        view,
        0.0,
    );
}

/// Queue misc sound 2 once for the photo entrance. The normal audio frame services it while paused.
pub fn request_photo_finish() {
    ANSWERED.with(|answered| answered.set(false));
    PENDING.with(|pending| pending.set(true));
}

/// Whether the audio frame has taken the last [`request_photo_finish`]: the shutter plays from now on, or cannot be played.
pub fn photo_finish_answered() -> bool {
    ANSWERED.with(Cell::get)
}

pub(super) fn take() -> bool {
    let asked = PENDING.with(|pending| pending.replace(false));
    if asked {
        ANSWERED.with(|answered| answered.set(true));
    }
    asked
}

impl MenuPlayer {
    /// The shutter: misc sound 2, `FX_Camera` (`race-presentation-followup.md`). From install data, its graph starts
    /// three voices of its one recording (1.44 s at 36 kHz, at 1.0, 1.07 and 0.5 of its rate, panned apart) and its
    /// destroy node stops them, so the module is held until they have run out rather than released after its first
    /// tick as a menu sound is.
    pub(super) fn start_photo(&mut self, audio: &mut Audio) -> Result<(), String> {
        let bank = "IG_GLOBAL/FX_Camera.abk";
        let class = "FX_Camera";
        self.seed = self.seed.wrapping_add(1);
        let module = EffectModule::load(audio, bank, class, self.seed)?;
        // The camera takes its full-volume input from the common SFX channel.
        let master = blackbox_mixmap::db_from_q15(blackbox_mixmap::UNITY);
        let gain = blackbox_mixmap::q15_from_db(-900 - 288 + master);
        let words = vec![0, gain, 0, 0, 0, 0, 0, 0];
        audio.trace.record(crate::audio::trace::Record {
            event: "photo_finish_trigger",
            instance: module.trace_instance(),
            bank,
            class,
            params: &words,
            success: Some(true),
            logical_ms: audio.trace.now_ms(),
            ..Default::default()
        });
        self.active.push(Running {
            module,
            words,
            age: 0.0,
            released: false,
            group: Group::Sfx,
            hold: true,
            rap_sheet: false,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entrance_request_is_consumed_once() {
        take();
        request_photo_finish();
        request_photo_finish();
        assert!(!photo_finish_answered(), "the page waits for the sound");
        assert!(take() && photo_finish_answered());
        assert!(!take());
        request_photo_finish();
        assert!(!photo_finish_answered(), "each photo has its own");
        take();
    }

    #[test]
    #[ignore = "needs installed FX_Camera bank; verifies positive output and completion"]
    fn installed_race_presentation_photo_camera_sound_plays_and_finishes() {
        let dir = game_install::GameDir::open(std::path::PathBuf::from(
            std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR"),
        ))
        .unwrap();
        let mut mixer = blackbox_mixmap::Mixer::new(crate::audio::mixer::mix_map(&dir).unwrap(), &[1]);
        let common = blackbox_mixmap::ObjectRef { state: 0, instance: 0, object: 4 };
        mixer.attach(common, true);
        mixer.process(1.0 / 60.0);
        let expected = mixer.raw_slot(common, 0).unwrap();
        for fps in [30, 60, 144, 360, 1000] {
            let mut audio = Audio::replay(dir.clone(), 48000);
            let mut player = MenuPlayer::default();
            take();
            request_photo_finish();
            player.service(&mut audio, 0.0);
            assert_eq!(player.active.len(), 1, "authored camera class must load");
            assert_eq!(player.active[0].words[1], i32::from(expected));
            let mut peak = 0.0_f32;
            let mut last_heard = 0;
            let mut first_heard = None;
            for frame in 0..fps * 5 {
                player.update(&mut audio, 1.0 / fps as f32);
                let samples = (frame + 1) * 48000 / fps - frame * 48000 / fps;
                for sample in audio.render_replay(samples) {
                    assert!(sample.is_finite());
                    peak = peak.max(sample.abs());
                    if sample.abs() > 0.05 {
                        first_heard = first_heard.or(Some(frame));
                    }
                    if sample.abs() > 0.001 {
                        last_heard = frame;
                    }
                }
            }
            // The recording is 1.44 s long (2.9 s on its half-rate voice): a module released after its first tick
            // stops it after about 17 ms.
            let heard = last_heard as f32 / fps as f32;
            assert!(heard > 1.2, "{fps} FPS: the shutter was cut after {heard:.3} s");
            // The page's flash falls on the start of the sound (`frontend/photo.rs`).
            let click = first_heard.map(|frame| frame as f32 / fps as f32);
            println!("{fps} FPS: click at {click:?} s, heard until {heard:.3} s, peak {peak:.3}");
            assert!(click.is_some_and(|click| click < 0.1), "{fps} FPS: the click comes at {click:?} s");
            assert!(peak > 0.0001, "{fps} FPS: no camera sound, peak={peak}");
            assert!(player.active.is_empty(), "{fps} FPS: camera sound did not complete");
        }
    }
}
