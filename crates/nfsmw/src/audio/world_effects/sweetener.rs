//! The world's moment voice: impact sweeteners (a booth breaking apart, a car crash), sequence moments and the
//! breaker moments the marker queue releases. Admission belongs to the shared moment stream. Spec:
//! `scenery-effect-audio.md` ("Stream sweeteners", "Shared moment stream").
use super::super::moment_recordings::STREAM;
use super::super::moment_stream::Owner;
use super::super::{Audio, AudioView, Group, explosion, trace::Record, volume};
use crate::audio::multichannel::{Placement, moment::Handle};
use blackbox_mixmap::{InputKey, Mixer};
use glam::Vec3;
use kira::Tween;
use kira::sound::PlaybackState;

use nfsmw_data::sound::MomentSound;
use std::time::Duration;

/// A request this near the world origin, in metres, names no place: the moment follows the player's car.
const NO_PLACE: f32 = 1.0;

#[derive(Default)]
pub(in crate::audio) struct Voice {
    mixer: Option<Mixer>,
    voice: Option<Handle>,
    current: Option<(u32, MomentSound)>,
    plays: usize,
}

impl Voice {
    pub fn stop(&mut self) {
        if let Some(mut voice) = self.voice.take() {
            voice.stop(Tween { duration: Duration::ZERO, ..Tween::default() });
        }
        self.current = None;
    }

    pub fn is_playing(&self) -> bool {
        self.voice.as_ref().is_some_and(|voice| voice.state() != PlaybackState::Stopped)
    }

    fn mixer(&mut self, audio: &Audio) -> Option<&mut Mixer> {
        if self.mixer.is_none() {
            let map = super::super::mixer::mix_map(&audio.dir).ok()?;
            let mut mixer = Mixer::new(map, &[1]);
            mixer.attach(explosion::OBJECT, true);
            self.mixer = Some(mixer);
        }
        self.mixer.as_mut()
    }

    /// Starts moment `key` at `point` when the shared stream admits it (a released queued moment plays at its
    /// marker), stopping whichever voice held the stream. A `point` at the world origin follows the player's car.
    pub fn play(&mut self, audio: &mut Audio, key: u32, point: Vec3, partner: Option<u64>, view: AudioView) {
        if !point.is_finite() {
            return;
        }
        let Some((rank, at)) = audio.request_moment(Owner::World, key, Some(point), &view) else { return };
        let place = Some(at.unwrap_or(point)).filter(|place| place.length() >= NO_PLACE);
        let point = place.unwrap_or(view.car_position);
        let plays = self.plays;
        let moment = match audio.recordings.get(&audio.dir, key) {
            Ok(moment) => moment,
            Err(error) => {
                log::warn!("moment {key:08X} unavailable: {error}");
                return;
            }
        };
        let (definition, data) = (moment.definition, moment.takes[plays % moment.takes.len()].sound.clone());
        let Some(mixer) = self.mixer(audio) else { return };
        explosion::publish(mixer, point, audio.mix_view(view));
        set_movie(mixer, audio.movie_active);
        mixer.set_input(InputKey::object(0, 0, 6, 5), 32767);
        mixer.process(1.0 / 60.0);
        mixer.set_input(InputKey::object(0, 0, 6, 5), 0);
        let Some((gain, pan, angle)) = explosion::levels(mixer, definition) else { return };
        self.stop();
        // The photo transition shares the menu submix and survives the photo's world mute.
        // See docs/specs/race-presentation-followup.md.
        let group = match definition.volume_slot {
            12 => Group::Sfx,
            _ => Group::World,
        };
        match audio.play_moment(
            group,
            data.volume(volume::decibels(gain)).panning(pan),
            angle,
            definition.positioned.then_some(Placement::Point),
        ) {
            Ok(voice) => {
                self.voice = Some(voice);
                self.current = Some((key, definition));
                self.plays += 1;
                audio.moment_started(Owner::World, key, rank, place);
                audio.moments.arbiter.bind_crash(partner);
                audio.trace.record(Record {
                    event: "sample_start",
                    class: "IMPACT_SWEETENER",
                    bank: STREAM,
                    params: &[key as i32, definition.volume_slot as i32],
                    success: Some(true),
                    ..Default::default()
                });
            }
            Err(error) => log::warn!("impact sweetener cannot play: {error}"),
        }
    }

    /// Pan and attenuate from the same source the stream uses for its range check.
    pub fn update(&mut self, place: Option<Vec3>, view: AudioView, dt: f32, movie: bool) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        if self.voice.as_ref().is_some_and(|voice| voice.state() == PlaybackState::Stopped) {
            self.stop();
        }
        let (Some(voice), Some((_, definition)), Some(mixer)) = (&mut self.voice, self.current, &mut self.mixer) else {
            return;
        };
        explosion::publish(mixer, place.unwrap_or(view.car_position), view);
        set_movie(mixer, movie);
        mixer.process(dt);
        let Some((gain, _, angle)) = explosion::levels(mixer, definition) else { return };
        let tween = Tween { duration: Duration::ZERO, ..Tween::default() };
        voice.voice.set_volume(volume::decibels(gain), tween);
        voice.move_to(angle, tween);
    }

    #[cfg(test)]
    pub fn playing(&self) -> Option<u32> {
        self.current.map(|(key, _)| key)
    }

    #[cfg(test)]
    pub fn plays(&self) -> usize {
        self.plays
    }
}

fn set_movie(mixer: &mut Mixer, movie: bool) {
    mixer.set_input(InputKey::controller(0, 0, 1, 6), i32::from(movie));
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.stop();
    }
}
