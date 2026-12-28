//! Authored petrol-station moment stream. Spec: `petrol-station-explosion.md`; admission and interruption belong to
//! the shared moment stream (`scenery-effect-audio.md`).
use super::moment_recordings::STREAM;
use super::moment_stream::Owner;
use super::{Audio, AudioView, Group, shaped, stream_levels, trace::Record, volume};
use crate::audio::multichannel::{Placement, moment::Handle};
use blackbox_mixmap::{InputKey, Mixer, ObjectRef};
use glam::Vec3;
use kira::Tween;
use kira::sound::PlaybackState;
use kira::sound::static_sound::StaticSoundData;
use nfsmw_data::sound::MomentSound;
use std::time::Duration;

pub(super) const OBJECT: ObjectRef = ObjectRef { state: 0, instance: 0, object: 6 };
const MOMENT: u32 = blackbox_attrib::vlt_hash("expl_gas_station");
const RANGE: f32 = 120.0;

struct Recording {
    data: StaticSoundData,
    definition: MomentSound,
    bank: usize,
    take: usize,
}

#[derive(Default)]
pub(super) struct Slot {
    recording: Option<Recording>,
    mixer: Option<Mixer>,
    failed: bool,
    voice: Option<Handle>,
    point: Vec3,
}

impl Slot {
    fn stop(&mut self) {
        if let Some(mut voice) = self.voice.take() {
            voice.stop(Tween { duration: Duration::ZERO, ..Tween::default() });
        }
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(super) fn publish(mixer: &mut Mixer, point: Vec3, view: AudioView) {
    view.options.publish(mixer);
    mixer.set_camera(view.camera_state);
    for (index, value) in view.distances(point).into_iter().enumerate() {
        mixer.set_input(InputKey::controller(0, 0, 2, index as u8), value);
    }
    let valid = point.is_finite() && view.car_position.is_finite() && view.camera_position.is_finite();
    mixer.set_input(InputKey::controller(0, 0, 2, 15), i32::from(valid));
}

pub(super) fn levels(mixer: &Mixer, definition: MomentSound) -> Option<(f32, f32, u16)> {
    let gain = mixer.volume(OBJECT, definition.volume_slot)?;
    let gain = stream_levels::moment_gain(gain);
    let azimuth = match definition.positioned {
        true => mixer.azimuth(OBJECT, 0)?,
        false => 0,
    };
    Some((gain, shaped::pan(azimuth), azimuth))
}

impl Audio {
    /// Takes the decoded recording once, for the first blast.
    pub(in crate::audio) fn prepare_explosion(&mut self) {
        if self.output.is_none() || self.explosion.failed || self.explosion.recording.is_some() {
            return;
        }
        let result = self.load_explosion();
        match result {
            Ok((recording, mixer)) => {
                self.explosion.recording = Some(recording);
                self.explosion.mixer = Some(mixer);
            }
            Err(error) => {
                self.explosion.failed = true;
                self.trace.record(Record {
                    event: "module_unavailable",
                    class: "PETROL_EXPLOSION",
                    bank: STREAM,
                    detail: &error,
                    ..Default::default()
                });
                log::warn!("petrol explosion recording unavailable: {error}");
            }
        }
    }

    fn load_explosion(&mut self) -> Result<(Recording, Mixer), String> {
        let moment = self.recordings.get(&self.dir, MOMENT)?;
        let take = moment.only()?;
        let map = super::mixer::mix_map(&self.dir).map_err(|e| format!("{e:#}"))?;
        let mut mixer = Mixer::new(map, &[1]);
        mixer.attach(OBJECT, true);
        let recording = Recording { data: take.sound, definition: moment.definition, bank: take.bank, take: take.take };
        Ok((recording, mixer))
    }

    pub(super) fn stop_explosion(&mut self) {
        self.explosion.stop();
        self.moment_stopped(Owner::Petrol);
    }

    pub(super) fn stop_explosion_voice(&mut self) {
        self.explosion.stop();
    }

    pub(super) fn explosion_playing(&self) -> bool {
        self.explosion.voice.as_ref().is_some_and(|voice| voice.state() != PlaybackState::Stopped)
    }

    pub(super) fn update_explosion(&mut self, view: AudioView, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let view = self.mix_view(view);
        let slot = &mut self.explosion;
        if slot.voice.as_ref().is_some_and(|voice| voice.state() == PlaybackState::Stopped)
            || slot.point.distance(view.car_position) > RANGE
        {
            slot.stop();
        }
        let Some(voice) = &mut slot.voice else { return };
        let (Some(recording), Some(mixer)) = (&slot.recording, &mut slot.mixer) else { return };
        publish(mixer, slot.point, view);
        mixer.process(dt);
        let Some((gain, _, angle)) = levels(mixer, recording.definition) else { return };
        let tween = Tween { duration: Duration::ZERO, ..Tween::default() };
        voice.voice.set_volume(volume::decibels(gain), tween);
        voice.move_to(angle, tween);
    }

    pub(super) fn play_explosion(&mut self, point: Vec3, view: AudioView) {
        if !point.is_finite() || point.distance(view.car_position) > RANGE {
            return;
        }
        self.prepare_explosion();
        if self.explosion.recording.is_none() {
            return;
        }
        // The shared stream decides: a chained blast does not restart it, a queued one is released at its marker.
        let Some((rank, at)) = self.request_moment(Owner::Petrol, MOMENT, Some(point), &view) else { return };
        let view = self.mix_view(view);
        let point = at.unwrap_or(point);
        let slot = &mut self.explosion;
        let (Some(recording), Some(mixer)) = (&slot.recording, &mut slot.mixer) else { return };
        publish(mixer, point, view);
        mixer.set_input(InputKey::object(0, 0, 6, 5), 32767);
        mixer.process(1.0 / 60.0);
        mixer.set_input(InputKey::object(0, 0, 6, 5), 0);
        let Some((gain, pan, angle)) = levels(mixer, recording.definition) else { return };
        let data = recording.data.clone().volume(volume::decibels(gain)).panning(pan);
        let selection = [recording.bank as i32, recording.take as i32, recording.definition.volume_slot as i32];
        slot.stop();
        slot.point = point;
        match self.play_moment(Group::World, data, angle, Some(Placement::Point)) {
            Ok(voice) => {
                self.explosion.voice = Some(voice);
                self.moment_started(Owner::Petrol, MOMENT, rank, Some(point));
                self.trace.record(Record {
                    event: "sample_start",
                    class: "PETROL_EXPLOSION",
                    bank: STREAM,
                    params: &selection,
                    success: Some(true),
                    ..Default::default()
                });
            }
            Err(error) => log::warn!("petrol explosion cannot play: {error}"),
        }
    }
}

#[cfg(test)]
mod tests;
