//! Original weather moment recordings and scheduling. Spec: `rain-pc.md`.
use super::moment_stream::Owner;
use super::view::Thunderclap;
use super::{Audio, AudioView, Group, stream_levels, volume};
use crate::audio::multichannel::{Placement, moment::Handle};
use blackbox_mixmap::{InputKey, Mixer, ObjectRef};
use kira::sound::static_sound::StaticSoundData;
use kira::{Tween, sound::PlaybackState};
use nfsmw_data::sound::MomentSound;
use std::time::Duration;

const OBJECT: ObjectRef = ObjectRef { state: 0, instance: 0, object: 6 };

/// The moment of a near or a far strike.
fn moment_key(close: bool) -> u32 {
    blackbox_attrib::vlt_hash(match close {
        true => "thunder_close",
        false => "thunder_distant",
    })
}

struct Recording {
    sound: StaticSoundData,
    definition: MomentSound,
}
pub(super) struct Slot {
    recordings: [Vec<Recording>; 2],
    failed: [Option<String>; 2],
    mixer: Option<Mixer>,
    voice: Option<Handle>,
    elapsed: f32,
    delay: f32,
    seed: u32,
    lightning: Lightning,
}

/// Thunder that lightning asks for, in place of the timer.
#[derive(Default)]
struct Lightning {
    heard: u32,
    /// Waits for the speech channel for a moment, then it is too late.
    due: Option<(Thunderclap, f32)>,
}

impl Lightning {
    const PATIENCE: f32 = 2.5;

    fn hear(&mut self, clap: Thunderclap, dt: f32) -> Option<Thunderclap> {
        if clap.number == 0 {
            // Nothing has struck yet in this world, whatever was heard in the one before.
            *self = Self::default();
            return None;
        }
        if clap.number != self.heard {
            self.heard = clap.number;
            self.due = Some((clap, 0.0));
        }
        let (due, waited) = self.due?;
        self.due = (waited < Self::PATIENCE).then_some((due, waited + dt));
        Some(due)
    }
}
impl Default for Slot {
    fn default() -> Self {
        Self {
            recordings: [Vec::new(), Vec::new()],
            failed: [None, None],
            mixer: None,
            voice: None,
            elapsed: 0.0,
            delay: 0.0,
            seed: 0x31A5_1731,
            lightning: Lightning::default(),
        }
    }
}
impl Slot {
    fn stop(&mut self) {
        if let Some(mut voice) = self.voice.take() {
            voice.stop(Tween { duration: Duration::ZERO, ..Default::default() });
        }
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        self.stop();
    }
}
impl Audio {
    pub(in crate::audio) fn stop_thunder_voice(&mut self) {
        self.thunder.stop();
    }

    pub(in crate::audio) fn thunder_playing(&self) -> bool {
        self.thunder.voice.as_ref().is_some_and(|voice| voice.state() != PlaybackState::Stopped)
    }

    /// Takes the decoded recordings once.
    pub(in crate::audio) fn prepare_thunder(&mut self) {
        if self.output.is_none() {
            return;
        }
        for close in [false, true] {
            let slot = usize::from(close);
            if !self.thunder.recordings[slot].is_empty() || self.thunder.failed[slot].is_some() {
                continue;
            }
            match self.load_thunder(close) {
                Ok((recording, mixer)) => {
                    self.thunder.recordings[slot] = recording;
                    self.thunder.mixer = Some(mixer);
                }
                Err(error) => {
                    self.thunder.failed[slot] = Some(error.clone());
                    log::warn!("stock thunder unavailable: {error}");
                }
            }
        }
    }
    fn load_thunder(&mut self, close: bool) -> Result<(Vec<Recording>, Mixer), String> {
        let moment = self.recordings.get(&self.dir, moment_key(close))?;
        let definition = moment.definition;
        let recordings = moment.takes.iter().map(|take| Recording { sound: take.sound.clone(), definition }).collect();
        let map = super::mixer::mix_map(&self.dir).map_err(|e| e.to_string())?;
        let mut mixer = Mixer::new(map, &[1]);
        mixer.attach(OBJECT, true);
        Ok((recordings, mixer))
    }
    pub(in crate::audio) fn update_thunder(&mut self, view: Option<AudioView>, dt: f32) {
        let Some(view) = view else {
            self.thunder.stop();
            self.moment_stopped(Owner::Thunder);
            return;
        };
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.thunder.elapsed += dt;
        if self.thunder.voice.as_ref().is_some_and(|v| v.state() == PlaybackState::Stopped) {
            self.thunder.voice = None;
        }
        let clap = match view.lightning {
            Some(clap) => match self.thunder.lightning.hear(clap, dt) {
                Some(due) => Some(due),
                None => return,
            },
            None => None,
        };
        if view.weather_streaming {
            return;
        }
        if clap.is_none() && (view.rain_intensity <= 0.25 || self.thunder.elapsed <= self.thunder.delay) {
            return;
        }
        // The first strike waits for the worker that decodes the recordings (`preload_moments`).
        if [false, true].into_iter().any(|close| !self.recordings.ready(moment_key(close))) {
            return;
        }
        self.prepare_thunder();
        self.thunder.elapsed = 0.0;
        self.thunder.seed = self.thunder.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.thunder.delay = 25.0 + (self.thunder.seed % 20) as f32;
        if self.speech.channel_busy() || self.thunder.voice.is_some() {
            return;
        }
        let selected = usize::from(clap.map_or(view.rain_intensity >= 0.5, |clap| clap.close));
        let recordings = &self.thunder.recordings[selected];
        if recordings.is_empty() {
            return;
        }
        let variant = (self.thunder.seed >> 8) as usize % recordings.len();
        // Thunder is a moment like any other: it waits for a higher-priority moment, and may replace a lower one.
        let key = moment_key(selected == 1);
        let Some((rank, _)) = self.request_moment(Owner::Thunder, key, None, &view) else { return };
        let options = self.options();
        let recordings = &self.thunder.recordings[selected];
        let (Some(recording), Some(mixer)) = (recordings.get(variant), &mut self.thunder.mixer) else {
            return;
        };
        options.publish(mixer);
        mixer.set_camera(view.camera_state);
        for (i, value) in view.distances(view.car_position).into_iter().enumerate() {
            mixer.set_input(InputKey::controller(0, 0, 2, i as u8), value);
        }
        mixer.set_input(InputKey::controller(0, 0, 2, 15), 1);
        mixer.set_input(InputKey::object(0, 0, 6, 5), 32767);
        mixer.process(dt);
        mixer.set_input(InputKey::object(0, 0, 6, 5), 0);
        let gain = mixer.volume(OBJECT, recording.definition.volume_slot).unwrap_or(0.0);
        let gain = stream_levels::moment_gain(gain) * clap.map_or(1.0, |clap| clap.gain);
        let sound = recording.sound.clone().volume(volume::decibels(gain));
        let offset = clap.map(|c| c.cloud).filter(|v| v.is_finite() && v.length_squared() > 0.);
        let angle = offset.map_or(0, |v| super::view::azimuth(v, view.camera_forward) as u16);
        let placement = offset.map(|v| Placement::Strike(v.normalize_or_zero().z));
        match self.play_moment(Group::World, sound, angle, placement) {
            Ok(voice) => {
                self.thunder.voice = Some(voice);
                self.thunder.lightning.due = None;
                self.moment_started(Owner::Thunder, key, rank, None);
            }
            Err(error) => log::warn!("stock thunder cannot play: {error}"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strike_thunders_once_and_gives_up_when_the_radio_stays_busy() {
        let mut lightning = Lightning::default();
        assert_eq!(lightning.hear(Thunderclap::default(), 0.1), None);
        let clap = Thunderclap { number: 1, close: true, gain: 0.8, ..Default::default() };
        assert_eq!(lightning.hear(clap, 0.1), Some(clap));
        lightning.due = None;
        assert_eq!(lightning.hear(clap, 0.1), None, "played");
        let next = Thunderclap { number: 2, ..clap };
        let tries = (0..100).filter(|_| lightning.hear(next, 0.1).is_some()).count();
        assert!((20..30).contains(&tries), "{tries}");
    }
    #[test]
    fn a_world_without_a_strike_yet_is_silent_and_its_first_strike_is_heard() {
        let none = Thunderclap::default();
        let first = Thunderclap { number: 1, close: false, gain: 0.5, ..Default::default() };
        let mut lightning = Lightning::default();
        assert_eq!(lightning.hear(none, 0.1), None);
        assert_eq!(lightning.hear(first, 0.1), Some(first));
        // Another world starts to count again.
        assert_eq!(lightning.hear(none, 0.1), None, "no silent thunder that holds the channel");
        assert_eq!(lightning.hear(first, 0.1), Some(first));
    }
    #[test]
    #[ignore = "requires the installed original moment streams"]
    fn installed_thunder_streams_resolve_and_produce_audio() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let mut audio = Audio::replay(dir, 48_000);
        audio.prepare_thunder();
        assert!(audio.thunder.recordings.iter().all(|r| !r.is_empty()), "{:?}", audio.thunder.failed);
        audio.update_thunder(Some(AudioView { rain_intensity: 1.0, ..Default::default() }), 1.0 / 60.0);
        assert!(audio.thunder.voice.is_some());
        let energy = audio.render_replay(48_000).iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        assert!(energy > 0.01, "stock thunder recording must be non-silent: {energy}");
        audio.update_thunder(None, 1.0 / 60.0);
        assert!(audio.thunder.voice.is_none());
    }
}
