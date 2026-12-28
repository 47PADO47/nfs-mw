//! Sequenced scenery one-shots. Spec: `scenery-effect-audio.md`.
use super::{Audio, AudioView, CarEvent, car::impacts::ImpactPlayback, mixer::collision::CollisionMixer};
use blackbox_carsound::CarInput;
use glam::Vec3;
use nfsmw_data::sound::{CollisionZone, EffectSound, EventKind, ImpactSound, StreamSweetener};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct WorldEffectAudio {
    pub effect: u32,
    pub zone: CollisionZone,
    pub position: Vec3,
    pub magnitude: f32,
    /// Stream this `aud_moment_strm` collection at `position` instead of an effect. With `position` at the world origin
    /// the recording follows the player's car (`scenery-effect-audio.md`, "Shared moment stream").
    pub moment: Option<u32>,
}

impl CarEvent {
    /// Either body can deliver the contact. Both deliveries name the same opponent.
    fn crash_partner(&self, listener: Option<u64>) -> Option<u64> {
        let Some(owner) = self.vehicle else { return self.other_body };
        (listener.is_some() && self.other_body == listener).then_some(owner.identity)
    }

    #[cfg(test)]
    pub(super) fn test_hit(position: Vec3, magnitude: f32) -> Self {
        Self {
            body_pair: None,
            sound_profile: 0,
            vehicle: None,
            other_body: None,
            audio_zone: None,
            kind: EventKind::HitObject,
            surface: 0,
            magnitude,
            front: false,
            smackable: false,
            position,
        }
    }
}

#[derive(Default)]
pub(super) struct Slot {
    definitions: HashMap<(u32, CollisionZone), Option<EffectSound>>,
    playback: ImpactPlayback,
    pub(in crate::audio) sweetener: sweetener::Voice,
}

impl Slot {
    fn start(&mut self, audio: &mut Audio, request: WorldEffectAudio, view: AudioView) {
        if !request.position.is_finite() {
            return;
        }
        if let Some(moment) = request.moment {
            // `unpause` names no recording: it releases the moment queued at the breaker marker within reach.
            let (moment, point) = match moment {
                super::moment_stream::UNPAUSE => {
                    let Some(target) = audio.unpause_moment(request.position) else { return };
                    target
                }
                moment => (moment, request.position),
            };
            self.sweetener.play(audio, moment, point, None, view);
            return;
        }
        let key = (request.effect, request.zone);
        if let std::collections::hash_map::Entry::Vacant(entry) = self.definitions.entry(key) {
            let definition = audio.database().ok().and_then(|db| EffectSound::read(&db, key.0, key.1));
            entry.insert(definition);
        }
        let Some(definition) = &self.definitions[&key] else { return };
        let Some(magnitude) = definition.magnitude(request.magnitude, view.camera_position.distance(request.position))
        else {
            return;
        };
        let sound = &definition.sound;
        let count = sound.levels.iter().take_while(|level| !level.is_empty()).count();
        if count == 0 {
            return;
        }
        let level = ((magnitude * (count - 1) as f32 + 0.5) as usize).min(count - 1);
        audio.impact_counter = audio.impact_counter.wrapping_add(1);
        let index = audio.impact_counter as usize % sound.levels[level].len();
        let stitches = audio.stitches();
        let Some(stitch) = stitches.get(sound.levels[level][index] as usize) else { return };
        let mixer = super::mixer::mix_map(&audio.dir).ok().map(CollisionMixer::new);
        let event = CarEvent {
            body_pair: None,
            sound_profile: 0,
            vehicle: None,
            other_body: None,
            audio_zone: Some(request.zone),
            kind: EventKind::Detached,
            surface: 0,
            magnitude,
            front: false,
            smackable: sound.has("SMOKABLE"),
            position: request.position,
        };
        let volume = ((sound.volumes[level] * 32768.0).round() as i32).clamp(0, 32767);
        // The original's collision object skips its sweetener while world data streams in.
        let sweetener = (sound.has("EVENT") && !view.weather_streaming)
            .then(|| StreamSweetener::select(&sound.sweeteners, (magnitude * 127.0) as i32))
            .flatten();
        self.playback.collision_with_mixer(audio, stitch, sound, event, mixer, volume);
        if let Some(sweetener) = sweetener {
            self.sweetener.play(audio, sweetener.moment, request.position, None, view);
        }
    }
}

impl Audio {
    pub(crate) fn update_world_effect_audio(&mut self, requests: Vec<WorldEffectAudio>, view: AudioView, dt: f32) {
        let view = self.mix_view(view);
        let mut slot = std::mem::take(&mut self.world_effects);
        for request in requests {
            slot.start(self, request, view);
        }
        slot.playback.update(self, dt, 0.0, &CarInput::default(), &view, (1.0, 0));
        slot.sweetener.update(self.moments.arbiter.point(), view, dt, self.movie_active);
        self.world_effects = slot;
    }

    /// Only a player collision or an authored `EVENT` may take the shared stream.
    pub(super) fn play_impact_sweetener(&mut self, sound: &ImpactSound, event: &CarEvent, view: AudioView) {
        let partner = event.crash_partner(view.car_identity);
        let primary = event.vehicle.is_none() || partner.is_some();
        if view.weather_streaming || !(sound.has("EVENT") || primary && sound.has("TWO_CAR")) {
            return;
        }
        let intensity = (event.magnitude.clamp(0.0, 1.0) * 127.0) as i32;
        let Some(sweetener) = StreamSweetener::select(&sound.sweeteners, intensity) else { return };
        let mut voice = std::mem::take(&mut self.world_effects.sweetener);
        voice.play(self, sweetener.moment, event.position, partner, view);
        self.world_effects.sweetener = voice;
    }

    pub(super) fn stop_world_effect_audio(&mut self) {
        self.world_effects.playback = ImpactPlayback::default();
        self.world_effects.sweetener.stop();
    }
}

pub(in crate::audio) mod sweetener;
#[cfg(test)]
mod tests;
