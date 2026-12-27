//! Playing what the effects mixer asks for: one-shots, loops that keep their voice between frames, and the
//! collision stitches.

use std::sync::Arc;
use std::time::Duration;

use blackbox_carsound::{ImpactRequest, SoundCommand, SoundRef};
use kira::sound::static_sound::StaticSoundData;
use kira::{PlaybackRate, StartTime, Tween};
use nfsmw_data::car::physics::SurfaceTable;
use nfsmw_data::sound::{Stitch, collision_stitches};

use super::car::{CarAudio, CarEvent};
use super::refs;
use super::volume::decibels;
use super::{Audio, Group};

/// A loop changes its volume and pitch over this long, so a frame's step is not heard as a click.
const SMOOTH: Duration = Duration::from_millis(60);
/// A loop that stops fades out over this long.
const FADE_OUT: Duration = Duration::from_millis(120);

fn tween(duration: Duration) -> Tween {
    Tween { duration, ..Tween::default() }
}

impl Audio {
    pub(super) fn play_landing(&mut self, car: &mut CarAudio, landing: blackbox_carsound::Landing) {
        let Some(index) = car.impacts.landing_index(landing.magnitude, landing.hard) else { return };
        let stitches = self.stitches();
        let Some(stitch) = stitches.get(index) else { return };
        let bucket = (((landing.magnitude.clamp(0.0, 1.0) * 127.0) as usize) >> 5).min(3);
        car.impacts.landing(self, stitch, [13000, 15000, 24000, 32767][bucket]);
    }
    /// The collision stitches of `InGameB.bun`, read once (empty when the file cannot be read).
    pub(super) fn stitches(&mut self) -> Arc<Vec<Stitch>> {
        if let Some(stitches) = &self.stitches {
            return stitches.clone();
        }
        let stitches = match nfsmw_data::shared::ingame_b(&self.dir) {
            Ok(bytes) => collision_stitches(&bytes),
            Err(e) => {
                log::warn!("no collision stitches: {e:#}");
                Vec::new()
            }
        };
        let stitches = Arc::new(stitches);
        self.stitches = Some(stitches.clone());
        stitches
    }

    /// The sound `sound` of this car as playable data, `None` (and a note in the log, once) when it has none.
    fn effect_data(&mut self, car: &CarAudio, sound: SoundRef) -> Option<(StaticSoundData, Group)> {
        let target = refs::resolve(&car.sound, sound)?;
        match self.bank_sound(&target.bank, target.index) {
            Ok(data) => Some((data, target.group)),
            Err(e) => {
                if self.missing.insert((target.bank.clone(), target.index)) {
                    log::warn!("no sound for {sound:?}: {e}");
                }
                None
            }
        }
    }

    /// Carry out one command of the effects mixer.
    pub(super) fn apply(&mut self, car: &mut CarAudio, command: SoundCommand) {
        if self.trace.enabled() {
            self.trace.record(super::trace::Record {
                event: "fallback_command",
                class: super::car::routing::command_family(command),
                logical_ms: self.trace.now_ms(),
                detail: &format!("car={} command={command:?}", car.car),
                ..Default::default()
            });
        }
        match command {
            SoundCommand::Play { sound, volume, pitch } => {
                let Some((data, group)) = self.effect_data(car, sound) else { return };
                let data = data
                    .volume(decibels(volume))
                    .playback_rate(f64::from(pitch))
                    .start_time(StartTime::Delayed(Duration::from_secs_f32(car.event_delay)));
                if let Err(e) = self.play_mapped(group, data) {
                    log::debug!("{sound:?}: {e}");
                }
            }
            SoundCommand::SetLoop { id, sound, volume, pitch } => {
                if let Some((playing, handle)) = car.loops.get_mut(&id) {
                    if *playing == sound {
                        handle.set_volume(decibels(volume), tween(SMOOTH));
                        handle.set_playback_rate(PlaybackRate(f64::from(pitch)), tween(SMOOTH));
                        return;
                    }
                    handle.stop(tween(FADE_OUT));
                    car.loops.remove(&id);
                }
                let Some((data, group)) = self.effect_data(car, sound) else { return };
                // A loop without loop points repeats whole.
                let data = match data.settings.loop_region {
                    Some(_) => data,
                    None => {
                        let seconds = data.frames.len() as f64 / f64::from(data.sample_rate.max(1));
                        data.loop_region(0.0..seconds)
                    }
                };
                let data = data.volume(decibels(volume)).playback_rate(f64::from(pitch));
                let voice = match sound {
                    SoundRef::Scrape(_) => self.play(group, data),
                    _ => self.play_mapped(group, data),
                };
                match voice {
                    Ok(handle) => {
                        log::debug!("loop {id:?} starts: {sound:?}");
                        car.loops.insert(id, (sound, handle));
                    }
                    Err(e) => log::debug!("{sound:?}: {e}"),
                }
            }
            SoundCommand::StopLoop(id) => {
                if let Some((_, mut handle)) = car.loops.remove(&id) {
                    handle.stop(tween(FADE_OUT));
                }
            }
        }
    }

    /// A hit: pick the collection of the car for the kind of hit and surface, the stitch by magnitude, and play
    /// its pieces through their authored module with independent offsets.
    pub(super) fn play_impact(
        &mut self,
        car: &mut CarAudio,
        event: &CarEvent,
        _input: &blackbox_carsound::CarInput,
        view: &super::AudioView,
    ) {
        let default = SurfaceTable::hash_of("default");
        let owned = self.contact_sound(event.sound_profile, event.vehicle);
        if (event.sound_profile != 0 || event.vehicle.is_some()) && owned.is_none() {
            return;
        }
        let rules = owned.as_deref().unwrap_or(&car.sound.collision);
        let Some(rule) = rules.rule_for_zone(event.kind, event.surface, default, event.audio_zone.unwrap_or_default())
        else {
            return;
        };
        let sound = rule.sound;
        let lengths = std::array::from_fn(|i| sound.levels[i].len() as u32);
        let volumes = std::array::from_fn(|i| (sound.volumes[i] * 32768.0).round() as u32);
        let tuning =
            blackbox_carsound::CollisionTuning { level_lengths: lengths, volumes, stream_thresholds: Vec::new() };
        let request = ImpactRequest {
            magnitude: event.magnitude,
            light_wall: sound.has("WALL") && sound.has("SMOKABLE"),
            tuning: &tuning,
        };
        let Some(play) = car.effects.impact(&request) else { return };
        let stitches = self.stitches();
        self.impact_counter = self.impact_counter.wrapping_add(1);
        let index = self.impact_counter as usize % sound.levels[play.level].len();
        log::debug!("{:?} impact {:.2} -> level {} sample {}", event.kind, event.magnitude, play.level, index);
        let Some(stitch) = sound.levels[play.level].get(index).and_then(|id| stitches.get(*id as usize)) else {
            return;
        };
        let volume = ((sound.volumes[play.level] * 32768.0).round() as i32).clamp(0, 32767);
        // Stitch selection advances even when the collision manager refuses the voice.
        if !car.impacts.admit(sound, event, view.car_identity) {
            return;
        }
        car.impacts.collision(self, stitch, sound, *event, car.mixer.as_ref(), volume);
        self.play_impact_sweetener(sound, event, *view);
    }
}
