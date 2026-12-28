//! The authored levels of the streams (songs, pursuit music, speech, cut-scene audio), read from the dynamic mixer
//! every frame. Spec: `docs/specs/stream-levels.md`.
//!
//! Controller inputs include both the category and master settings before stream quantization.
use super::trace::Record;
use super::{Audio, volume};
use blackbox_mixmap::{InputKey, Mixer, ObjectRef};
use kira::Tween;
use std::f32::consts::FRAC_1_SQRT_2;

const SPEECH: ObjectRef = ObjectRef { state: 0, instance: 0, object: 1 };
const COMMON: ObjectRef = ObjectRef { state: 0, instance: 0, object: 4 };
const NIS: ObjectRef = ObjectRef { state: 0, instance: 0, object: 5 };
const MOMENT: ObjectRef = ObjectRef { state: 0, instance: 0, object: 6 };
const MUSIC: ObjectRef = ObjectRef { state: 1, instance: 0, object: 1 };

/// The static around a radio line shares the speech control.
const RADIO_STATIC_SLOT: usize = 13;
const MENU_SONG_SLOT: usize = 0;
const GAME_SONG_SLOT: usize = 1;
const PURSUIT_SLOT: usize = 3;
const NIS_START_SLOT: usize = 1;
const NIS_BUSTED_SLOT: usize = 2;
const ON: i32 = 32767;

/// The main-state and music-state events shared with independently clocked vehicle mixers.
/// The map determines their consumers, curves and attenuation.
const SHARED: [(u8, u8); 15] = [
    (0, 1),
    (0, 3),
    (0, 4),
    (0, 9),
    (0, 10),
    (0, 14),
    (0, 15),
    (0, 16),
    (0, 30),
    (0, 33),
    (1, 0),
    (1, 1),
    (1, 2),
    (1, 3),
    (1, 4),
];
pub(crate) type Shared = [blackbox_mixmap::EventOutput; SHARED.len()];

pub(super) fn publish(mixer: &mut Mixer, shared: Option<Shared>) {
    for (index, (state, event)) in SHARED.into_iter().enumerate() {
        mixer.override_event(state, 0, event, shared.map(|outputs| outputs[index]));
    }
}

/// What each speaker of a mono voice straight ahead gets: the pan law keeps the power, not the amplitude.
pub(super) const MONO_CENTRE: f32 = FRAC_1_SQRT_2;

fn q15(gain: f32) -> u32 {
    (gain.clamp(0.0, 1.0) * 32767.0) as u32
}

/// The gain of a stream whose level is set in whole percent of a 15-bit output (the music).
fn percent_gain(gain: f32) -> f32 {
    ((q15(gain) * 100) >> 15) as f32 / 100.0
}

/// The gain of the cut-scene and moment stream. Its 7-bit level is taken as a percentage, so anything from about
/// -2 dB up is full, and the percentage becomes a 7-bit voice level.
pub(super) fn moment_gain(gain: f32) -> f32 {
    let percent = (q15(gain) >> 8).min(100);
    (percent * 127 / 100) as f32 / 127.0
}

/// The gain of a speech line: whole percent on a 7-bit scale, so a full one stays 2 dB under full.
fn speech_gain(gain: f32) -> f32 {
    ((q15(gain) * 100) >> 15) as f32 / 127.0
}

/// The mixer output that holds the level of a speaker's lines. Phone calls and unnamed voices share the last.
fn speech_slot(speaker: u16) -> usize {
    match speaker {
        1 => 11,
        2 => 10,
        3..=8 => usize::from(speaker),
        _ => 14,
    }
}

/// The line that sounds, as the mixer needs to know it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Line {
    pub speaker: u16,
    /// 0 to 10: how strongly a line lowers the music.
    pub clarity: u32,
    pub phone_call: bool,
    /// The one phone selector with an extra gain before voice quantization.
    pub double_level: bool,
}

/// Active music drives the vehicle mixer events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Music {
    Song,
    Pursuit,
}

/// What the streams' levels depend on this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Signals {
    pub line: Option<Line>,
    pub speedbreaker: bool,
    pub photo_fade: bool,
    /// A pursuit breaker's recording started.
    pub pursuit_breaker: bool,
    /// The shot of a starting pursuit began.
    pub visual_pulse: bool,
    pub music: Option<Music>,
    pub view: super::AudioView,
}

/// The linear gains of one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Levels {
    pub world_gain: f32,
    pub menu_song: f32,
    pub game_song: f32,
    pub pursuit: f32,
    pub speech: f32,
    pub radio_static: f32,
    pub nis_start: f32,
    pub nis_busted: f32,
}

impl Levels {
    /// Every stream at full level, for an install whose mixer map cannot be read.
    const FULL: Self = Self {
        world_gain: 1.0,
        menu_song: 1.0,
        game_song: 1.0,
        pursuit: 1.0,
        speech: 1.0,
        radio_static: 1.0,
        nis_start: 1.0,
        nis_busted: 1.0,
    };
}

pub(super) struct StreamMixer {
    mixer: Mixer,
    speaker: u16,
}

impl StreamMixer {
    pub fn new(map: std::sync::Arc<blackbox_mixmap::MixMap>) -> Self {
        let mut mixer = Mixer::new(map, &[1, 1]);
        for object in [SPEECH, COMMON, NIS, MOMENT, MUSIC] {
            mixer.attach(object, true);
        }
        Self { mixer, speaker: 0 }
    }

    pub fn update(&mut self, signals: &Signals, dt: f32) -> Option<Levels> {
        let line = signals.line.unwrap_or_default();
        let sounding = signals.line.is_some();
        if sounding {
            self.speaker = line.speaker;
        }
        let on = |wanted: bool| i32::from(wanted) * ON;
        self.mixer.set_input(InputKey::object(0, 0, 1, 0), on(sounding && !line.phone_call));
        self.mixer.set_input(InputKey::object(0, 0, 1, 4), on(sounding && line.phone_call));
        self.mixer.set_input(InputKey::controller(0, 0, 1, 12), on(signals.photo_fade));
        self.mixer.set_input(InputKey::controller(0, 0, 0, 8), on(signals.speedbreaker));
        // Both the jump and the roadblock use the car-tracking camera. The cop zoom keeps the driving mix.
        self.mixer.set_input(InputKey::controller(0, 0, 0, 9), on(signals.view.camera_state == 3));
        self.mixer.set_input(InputKey::object(0, 0, 4, 1), on(signals.visual_pulse));
        self.mixer.set_input(InputKey::object(0, 0, 6, 5), on(signals.pursuit_breaker));
        self.mixer.set_input(InputKey::object(1, 0, 1, 6), on(signals.music == Some(Music::Song)));
        self.mixer.set_input(InputKey::object(1, 0, 1, 7), on(signals.music == Some(Music::Pursuit)));
        if sounding {
            let clarity = line.clarity.min(10) as i32 * ON / 10;
            self.mixer.set_input(InputKey::object(0, 0, 1, 3), clarity);
        }
        super::explosion::publish(&mut self.mixer, signals.view.car_position, signals.view);
        self.mixer.process(dt);
        let level = |object, slot| self.mixer.volume(object, slot);
        let mut speech = level(SPEECH, speech_slot(self.speaker))?;
        if line.double_level {
            speech = (speech * 2.0).min(1.0);
        }
        // The scene may retain the last vehicle frame throughout the fade. Apply this
        // event on its output tracks, leaving it out of the shared vehicle events.
        let world_gain = self
            .mixer
            .event_output(0, 0, 29)
            .map_or(1.0, |event| blackbox_mixmap::q15_from_db(event.level) as f32 / ON as f32);
        Some(Levels {
            world_gain,
            menu_song: percent_gain(level(MUSIC, MENU_SONG_SLOT)?),
            game_song: percent_gain(level(MUSIC, GAME_SONG_SLOT)?),
            pursuit: percent_gain(level(MUSIC, PURSUIT_SLOT)?),
            speech: speech_gain(speech),
            radio_static: level(SPEECH, RADIO_STATIC_SLOT)?,
            nis_start: moment_gain(level(NIS, NIS_START_SLOT)?),
            nis_busted: moment_gain(level(NIS, NIS_BUSTED_SLOT)?),
        })
    }
}

#[derive(Default)]
pub(super) struct Slot {
    mixer: Option<StreamMixer>,
    failed: bool,
    levels: Option<Levels>,
    pursuit_breaker: bool,
    visual_pulse: bool,
}

impl Slot {
    pub(super) fn unavailable(&self) -> bool {
        self.failed
    }

    pub(super) fn active(&self) -> bool {
        self.levels.is_some()
    }

    pub(super) fn world_gain(&self) -> f32 {
        self.levels.unwrap_or(Levels::FULL).world_gain
    }

    pub(super) fn menu_ambience(&self) -> f32 {
        self.mixer.as_ref().and_then(|m| m.mixer.volume(MUSIC, 4)).map(percent_gain).unwrap_or(0.25)
    }

    pub(super) fn radio_static(&self) -> f32 {
        self.levels.unwrap_or(Levels::FULL).radio_static
    }

    pub(super) fn snapshot(&self) -> Option<Shared> {
        let mixer = &self.mixer.as_ref()?.mixer;
        let mut output = Shared::default();
        for (index, (state, event)) in SHARED.into_iter().enumerate() {
            output[index] = mixer.event_output(state, 0, event)?;
        }
        Some(output)
    }

    /// The level of the cut-scene stream of `scene`. An arrest has its own.
    pub fn nis(&self, scene: &str) -> f32 {
        let levels = self.levels.unwrap_or(Levels::FULL);
        match scene.get(..6).is_some_and(|prefix| prefix.eq_ignore_ascii_case("arrest")) {
            true => levels.nis_busted,
            false => levels.nis_start,
        }
    }

    #[cfg(test)]
    pub fn levels(&self) -> Option<Levels> {
        self.levels
    }
}

impl Audio {
    /// A pursuit breaker's recording started: the music steps back for it on the next update.
    pub(super) fn duck_for_pursuit_breaker(&mut self) {
        self.stream_levels.pursuit_breaker = true;
    }

    /// The shot of a starting pursuit began: the world steps back for it on the next update.
    pub(super) fn duck_for_visual_pulse(&mut self) {
        self.stream_levels.visual_pulse = true;
    }

    /// Silence clears both triggers so the map releases the driving mix.
    pub(super) fn music_sounding(&self) -> Option<Music> {
        if self.volumes.music <= 0.001 {
            return None;
        }
        if self.interactive.sounding() {
            return Some(Music::Pursuit);
        }
        self.now_playing().is_some_and(|now| !now.paused).then_some(Music::Song)
    }

    /// Once per frame: moves every stream to its authored level. `menu` says the songs play at the menus' level.
    pub(super) fn update_stream_levels(&mut self, menu: bool, view: super::AudioView, dt: f32) {
        if !dt.is_finite() || dt < 0.0 {
            return;
        }
        let pursuit_breaker = std::mem::take(&mut self.stream_levels.pursuit_breaker);
        let visual_pulse = std::mem::take(&mut self.stream_levels.visual_pulse);
        let signals = Signals {
            line: self.speech.loaded().and_then(|speech| speech.line()),
            speedbreaker: view.speedbreaker,
            photo_fade: self.photo == Some(false),
            pursuit_breaker,
            visual_pulse,
            music: self.music_sounding(),
            view: self.mix_view(view),
        };
        let Some(levels) = self.evaluate_stream_levels(&signals, dt) else { return };
        let previous = self.stream_levels.levels.replace(levels);
        if previous.is_none() {
            self.apply_volumes();
        } else if previous.unwrap_or(Levels::FULL).world_gain != levels.world_gain {
            self.set_world_levels();
        }
        if let Some(speech) = self.speech.loaded_mut() {
            speech.set_level(levels.speech);
        }
        self.level_nis_voice();
        let song = if menu { levels.menu_song } else { levels.game_song };
        let Some(out) = self.output.as_mut() else { return };
        // The first level applies at once, so a song that starts with the game does not fade down from full.
        let tween = match previous {
            Some(_) => Tween::default(),
            None => Tween { duration: std::time::Duration::ZERO, ..Tween::default() },
        };
        out.songs.set_volume(volume::decibels(song), tween);
        out.pursuit_music.set_volume(volume::decibels(levels.pursuit), tween);
    }

    fn evaluate_stream_levels(&mut self, signals: &Signals, dt: f32) -> Option<Levels> {
        if self.stream_levels.failed {
            return None;
        }
        if self.stream_levels.mixer.is_none() {
            match super::mixer::mix_map(&self.dir) {
                Ok(map) => self.stream_levels.mixer = Some(StreamMixer::new(map)),
                Err(error) => {
                    let error = format!("{error:#}");
                    self.stream_levels.failed = true;
                    self.apply_volumes();
                    self.trace.record(Record {
                        event: "module_unavailable",
                        class: "STREAM_LEVELS",
                        detail: &error,
                        ..Default::default()
                    });
                    log::warn!("stream levels unavailable, using fallback levels: {error}");
                }
            }
        }
        self.stream_levels.mixer.as_mut()?.update(signals, dt)
    }
}

#[cfg(test)]
mod tests;
