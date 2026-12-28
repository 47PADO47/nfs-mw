//! The radar detector's click. Spec: `frontend-audio.md` ("Cues the HUD plays").
use std::cell::Cell;

use blackbox_mixmap::{InputKey, Mixer, ObjectRef, UNITY};

use super::{Audio, EffectModule, EffectSampler, Group, MenuPlayer};

const BANK: &str = "IG_GLOBAL/FX_Misc_MB.abk";
const CLASS: &str = "FX_Radar";
/// The mixer object of the front end and the HUD, and its output that carries the detector's volume.
const FEHUD: ObjectRef = ObjectRef { state: 0, instance: 0, object: 7 };
const OUTPUT: usize = 3;

thread_local! {
    static PENDING: Cell<Option<f32>> = const { Cell::new(None) };
}

/// Queues one click of the detector.
pub fn request_radar_click(range: f32) {
    PENDING.set(Some(range.clamp(0.0, 1.0)));
}

pub(crate) fn take() -> Option<f32> {
    PENDING.take()
}

/// The click's volume from the installed mixer map.
fn detector_mixer(audio: &Audio) -> Result<Mixer, String> {
    let map = crate::audio::mixer::mix_map(&audio.dir).map_err(|error| format!("{error:#}"))?;
    let mut mixer = Mixer::new(map, &[1]);
    mixer.attach(FEHUD, true);
    Ok(mixer)
}

fn volume(mixer: &mut Mixer, range: f32) -> Result<i32, String> {
    mixer.set_input(InputKey::controller(0, 0, 0, 10), (range * UNITY as f32) as i32);
    mixer.process(1.0 / 60.0);
    mixer.raw_slot(FEHUD, OUTPUT).map(i32::from).ok_or_else(|| "no detector output in the mixer map".into())
}

/// The detector's held instance and its class words.
pub(super) struct Click {
    module: EffectModule,
    words: [i32; 5],
}

impl Click {
    fn load(audio: &mut Audio, seed: u32, level: i32) -> Result<Self, String> {
        let words = [0, level, 0, 0, 0];
        Ok(Self { module: EffectModule::load(audio, BANK, CLASS, seed)?, words })
    }
}

impl MenuPlayer {
    /// One detector instance exists: a click ends the last one. It is held until the next click, not released after
    /// its first tick as a menu sound is.
    pub(super) fn start_radar(&mut self, audio: &mut Audio, range: f32) {
        if audio.output.is_none() || audio.movie_active || self.radar_unavailable {
            return;
        }
        self.radar = None;
        self.seed = self.seed.wrapping_add(1);
        let loaded: Result<Click, String> = (|| {
            let mixer = match self.detector_mix.as_mut() {
                Some(mixer) => mixer,
                None => self.detector_mix.insert(detector_mixer(audio)?),
            };
            audio.options().publish(mixer);
            Click::load(audio, self.seed, volume(mixer, range)?)
        })();
        audio.trace.record(crate::audio::trace::Record {
            event: "radar_click",
            instance: loaded.as_ref().map_or(0, |click| click.module.trace_instance()),
            group: Some("Sfx"),
            bank: BANK,
            class: CLASS,
            params: loaded.as_ref().map_or(&[], |click| &click.words[..]),
            success: Some(loaded.is_ok()),
            logical_ms: audio.trace.now_ms(),
            ..Default::default()
        });
        match loaded {
            Ok(click) => self.radar = Some(click),
            Err(error) => {
                self.radar_unavailable = true;
                log::warn!("radar click unavailable: {error}");
            }
        }
    }

    pub(super) fn update_radar(&mut self, audio: &mut Audio, dt: f32) {
        let Some(click) = self.radar.as_mut() else { return };
        let usable = click.module.update(&mut EffectSampler(audio, Group::Sfx), dt, &click.words);
        if !usable || click.module.finished() {
            self.radar = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed() -> Audio {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
        Audio::replay(dir, 48_000)
    }

    /// Seconds from the start to the last audible sample, and the peak, of `secs` seconds of one click.
    fn listen(audio: &mut Audio, player: &mut MenuPlayer, fps: usize, secs: usize) -> (f32, f32) {
        let (mut last, mut peak) = (0.0, 0.0_f32);
        for frame in 0..fps * secs {
            player.service(audio, 1.0 / fps as f32);
            let samples = (frame + 1) * 48_000 / fps - frame * 48_000 / fps;
            for sample in audio.render_replay(samples) {
                assert!(sample.is_finite());
                peak = peak.max(sample.abs());
                if sample.abs() > 0.0005 {
                    last = (frame + 1) as f32 / fps as f32;
                }
            }
        }
        (last, peak)
    }

    #[test]
    fn a_click_is_taken_once() {
        take();
        request_radar_click(0.7);
        request_radar_click(0.2);
        assert_eq!(take(), Some(0.2));
        assert_eq!(take(), None);
    }

    #[test]
    #[ignore = "needs the installed FX_Misc bank (set NFSMW_GAME_DIR)"]
    fn installed_radar_level_is_the_authored_mixer_output() {
        // A -6 dB base and a -8.44 dB preset, with the master controls at full.
        let mut mixer = detector_mixer(&installed()).unwrap();
        let mut read = |range| {
            let level = volume(&mut mixer, range).unwrap() as f32 / 32767.0;
            let db = 20.0 * level.log10();
            eprintln!("detector range {range} gain {db} dB");
            db
        };
        let [near, middle, far, returning] = [0.0, 0.5, 1.0, 0.25].map(&mut read);
        assert!((near + 14.44).abs() < 0.05);
        assert!((far + 10.22).abs() < 0.1);
        assert!(near < returning && returning < middle && middle < far);
    }

    #[test]
    #[ignore = "needs the installed FX_Misc bank (set NFSMW_GAME_DIR)"]
    fn installed_radar_click_sounds_alike_at_every_frame_rate_and_ends() {
        let mut heard = Vec::new();
        for fps in [30, 60, 144] {
            let mut audio = installed();
            let mut player = MenuPlayer::default();
            take();
            super::super::take();
            request_radar_click(0.5);
            let (last, peak) = listen(&mut audio, &mut player, fps, 2);
            eprintln!("{fps} FPS: radar click lasts {last:.3} s, peak {peak:.4}");
            assert!(peak > 0.001, "{fps} FPS: no click");
            assert!(last < 1.0, "{fps} FPS: the click does not end");
            heard.push(last);
        }
        assert!(heard.iter().all(|last| (last - heard[0]).abs() < 0.05), "a frame rate cuts the click: {heard:?}");
    }

    #[test]
    #[ignore = "needs the installed FX_Misc bank (set NFSMW_GAME_DIR)"]
    fn installed_radar_click_replaces_the_last_one_and_a_movie_holds_it_back() {
        let mut audio = installed();
        let mut player = MenuPlayer::default();
        take();
        request_radar_click(0.5);
        player.service(&mut audio, 1.0 / 60.0);
        assert!(player.radar.is_some(), "the first click plays");
        request_radar_click(0.5);
        player.service(&mut audio, 1.0 / 60.0);
        assert!(player.radar.is_some(), "the second click plays");
        assert!(player.active.is_empty(), "the click is no menu cue");
        player.radar = None;
        audio.set_presentation_mix(None, true);
        request_radar_click(0.5);
        player.service(&mut audio, 1.0 / 60.0);
        assert!(player.radar.is_none(), "a movie silences the HUD");
    }
}
