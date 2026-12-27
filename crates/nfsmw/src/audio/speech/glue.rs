//! Speech inside [`Audio`]: loaded on first use, updated every frame.

use super::random::Rng;
use super::{Context, Files, KiraSink, Outcome, Speech, SpeechParams};
use crate::audio::Audio;
use crate::parity::seed::Stream;

/// The speech of an [`Audio`]: not loaded yet, failed to load, or ready; and the volume it will have.
pub struct SpeechSlot {
    state: State,
    volume: f32,
    context: Context,
    pursuit_secs: f32,
}

enum State {
    Unloaded,
    Failed(String),
    Ready(Box<Speech>),
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod session_tests;

impl Default for SpeechSlot {
    fn default() -> Self {
        Self { state: State::Unloaded, volume: 1.0, context: Context::default(), pursuit_secs: 0.0 }
    }
}
impl SpeechSlot {
    pub(in crate::audio) fn volume(&self) -> f32 {
        self.volume
    }

    pub(in crate::audio) fn channel_busy(&self) -> bool {
        match &self.state {
            State::Ready(speech) => speech.dispatcher.busy(),
            _ => false,
        }
    }
}

/// The recordings and their index, relative to the install.
const INDEX: &str = "SOUND/SPEECH/copspeech.idx";
const BIG: &str = "SOUND/SPEECH/copspeech.big";
const EVT: &str = "SOUND/SPEECH/copspeech.evt";

impl SpeechSlot {
    pub(in crate::audio) fn set_paused(&mut self, paused: bool) {
        if let Some(speech) = self.loaded_mut() {
            speech.sink.set_paused(paused);
        }
    }

    /// Whether the speech volume lets requests through.
    pub(in crate::audio) fn audible(&self) -> bool {
        self.volume > super::AUDIBLE
    }

    pub(in crate::audio) fn loaded(&self) -> Option<&Speech> {
        match &self.state {
            State::Ready(speech) => Some(speech),
            _ => None,
        }
    }

    pub(in crate::audio) fn loaded_mut(&mut self) -> Option<&mut Speech> {
        match &mut self.state {
            State::Ready(speech) => Some(speech),
            _ => None,
        }
    }
}

impl Audio {
    /// Speech, loading it the first time (the events from the attribute database, the recordings from the install).
    pub(in crate::audio) fn speech(&mut self) -> Result<&mut Speech, String> {
        if matches!(self.speech.state, State::Unloaded) {
            self.speech.state = match self.load_speech() {
                Ok(speech) => State::Ready(Box::new(speech)),
                Err(e) => {
                    log::warn!("no speech: {e}");
                    State::Failed(e)
                }
            };
        }
        match &mut self.speech.state {
            State::Ready(speech) => Ok(speech),
            State::Failed(e) => Err(format!("speech could not be loaded: {e}")),
            State::Unloaded => Err("speech is not loaded".into()),
        }
    }

    fn load_speech(&mut self) -> Result<Speech, String> {
        let _trace = blackbox_trace::scope("Audio: load speech");
        let db = self.database()?;
        let events = nfsmw_data::speech::events(&db);
        if events.is_empty() {
            return Err("the attribute database has no speech events".into());
        }
        let tune = nfsmw_data::speech::tune(&db);
        let index = self.dir.read(INDEX).map_err(|e| format!("{INDEX}: {e}"))?;
        let evt = self.dir.read(EVT).map_err(|e| format!("{EVT}: {e}"))?;
        let big = self.dir.resolve(BIG).ok_or_else(|| format!("{BIG} is not in the install"))?;
        let files = Files::open(&index, &evt, big, Rng::for_run(Stream::SpeechFiles))?;
        let track = match self.output.as_mut() {
            Some(out) => Some(crate::audio::multichannel::group(
                &mut out.manager,
                &mut out.parents,
                crate::audio::multichannel::Tap::Centre,
            )?),
            None => None,
        };
        let mut speech = Speech::new(
            events,
            tune,
            Box::new(files),
            Box::new(KiraSink::new(track)),
            Rng::for_run(Stream::SpeechEvents),
        );
        speech.set_volume(self.speech_track_gain());
        speech.sink.set_paused(self.streams_paused());
        Ok(speech)
    }

    /// Once per frame, with the time since the last one. Does nothing until speech has been asked for.
    pub fn update_speech(&mut self, dt: f32) {
        let was_busy = self.speech.channel_busy();
        let State::Ready(speech) = &mut self.speech.state else { return };
        speech.set_context(self.speech.context);
        speech.dispatcher_mut().set_pursuit_secs(self.speech.pursuit_secs);
        let chirp = speech.update(dt);
        self.update_radio_static(chirp, dt);
        // The audio trace marks when a line starts to sound (the stop is traced by `silence_speech`).
        if !was_busy && self.speech.channel_busy() {
            self.trace_stream(
                crate::audio::streams::Event::Start,
                crate::audio::streams::Kind::Speech,
                0,
                "line starts",
            );
        }
    }

    /// The speech volume (linear, 0 to 1). Zero refuses requests and keeps speech from loading.
    pub fn set_speech_volume(&mut self, amplitude: f32) {
        self.speech.volume = amplitude;
        self.apply_speech_volume();
    }

    fn speech_track_gain(&self) -> f32 {
        if self.stream_levels.active() {
            // The authored slot includes both sliders. Retain the request gate.
            if self.speech.audible() { 1.0 } else { 0.0 }
        } else {
            self.options().relative(crate::audio::Group::Radio)
        }
    }

    pub(in crate::audio) fn apply_speech_volume(&mut self) {
        let amplitude = self.speech_track_gain();
        if let Some(out) = self.output.as_mut() {
            out.radio.set_volume(crate::audio::volume::decibels(amplitude), kira::Tween::default());
        }
        if let State::Ready(speech) = &mut self.speech.state {
            speech.set_volume(amplitude);
        }
    }

    /// Ask for a speech event (by its `SpeechID`) to be said by `speaker` (1 to 9; 0 for any), in any variant of its
    /// wording. Use [`Audio::say_with`] when the situation is known.
    pub fn say(&mut self, event: u32, speaker: u16) -> Result<Outcome, String> {
        if self.speech.volume <= super::AUDIBLE {
            return Ok(Outcome::Muted);
        }
        Ok(self.speech()?.request(event, speaker))
    }

    /// Ask for a speech event (by its `SpeechID`) to be said by `speaker` (1 to 9; 0 for any), worded for the
    /// situation `params` describes: the entry point for the flows that watch the pursuit.
    ///
    /// `params` names the event's parameters as the game's speech interface does (`Param::CarColor`,
    /// `Param::Direction`, ...; the values are in [`super::params::values`] and the argument list of each event in
    /// [`super::params::signature`]). A parameter left out lets any variant through; the speaker is not a parameter,
    /// it is the second argument. The request is then queued and judged like any other (`docs/specs/speech.md`).
    #[allow(dead_code)] // The pursuit flows that call it come in a later change; the console uses `request_with`.
    pub fn say_with(&mut self, event: u32, speaker: u16, params: SpeechParams) -> Result<Outcome, String> {
        if self.speech.volume <= super::AUDIBLE {
            return Ok(Outcome::Muted);
        }
        Ok(self.speech()?.request_with(event, speaker, params))
    }

    /// The state of the pursuit the speech rules look at: the wanted level, the player's speed in miles per hour
    /// and how long the pursuit has lasted. Set every frame by the chase (see `chase.rs`).
    pub fn set_speech_context(&mut self, heat: i32, player_mph: f32, pursuit_secs: f32) {
        self.speech.context = Context { heat, player_speed: player_mph };
        self.speech.pursuit_secs = pursuit_secs;
    }
}
