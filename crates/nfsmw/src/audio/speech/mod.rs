//! Speech: the police dispatch's radio lines, said one at a time through their own volume.
//!
//! Gameplay asks for an event ("the suspect is heading east"); the [`Dispatcher`] holds the request until it is
//! allowed (priority, interrupts, delays, expiry, intervals, silence between lines) and then asks the [`Speaker`]
//! to say it: a take of the recording is decoded from `copspeech.big` and played on the speech track. Spec:
//! `docs/specs/speech.md`.
//!
//! What works: the queue and its rules (from the attribute database's `speech` events), the sentences (an event's
//! phrases and, from the request's [`SpeechParams`], the variant of each that fits: the car, the direction, the
//! unit calling), the speech volume. What does not: the low-pass and panning, and the pursuit
//! flows that decide what to ask for. Nobody has listened to the result.

mod commands;
mod dispatcher;
mod glue;
mod history;
mod lines;
/// The vocabulary of the sentences' parameters. Most of it waits for the pursuit flows that will ask for lines by
/// situation (`Audio::say_with`), so the binary does not use it all yet.
#[allow(dead_code)]
pub mod params;
mod plugin;
pub(crate) mod random;
mod rules;
mod sink;
#[cfg(test)]
mod tests;

pub use commands::command;
pub use dispatcher::{Dispatcher, Dropped, Outcome, Request, Voice};
pub use glue::SpeechSlot;
pub use lines::{Files, Lines};
pub use params::{Param, SpeechParams};
pub use plugin::add as add_systems;
pub use rules::{Actor, Context};
pub use sink::{KiraSink, Sink};

use nfsmw_data::speech::{SpeechEvent, SpeechTune};

use super::radio_static::Chirp;
use super::stream_levels::Line;
use random::Rng;

/// Volumes below this switch speech off (it stops loading and requests are refused).
const AUDIBLE: f32 = 0.001;
/// The event that says a phone call or a message (`cell_call.rs`).
const PHONE_CALL: &str = "cellcall";

fn describe(event: &SpeechEvent, speaker: u16, params: &SpeechParams) -> Line {
    let phone_call = event.name.eq_ignore_ascii_case(PHONE_CALL);
    let double_level = phone_call
        && speaker == 0
        && params.get(Param::CellCallBucket) == Some(2)
        && params.get(Param::CellCallNumber) == Some(0x40);
    Line { speaker, clarity: event.clarity, phone_call, double_level }
}

/// The dispatcher, the recordings and the speech track.
pub struct Speech {
    dispatcher: Dispatcher,
    lines: Box<dyn Lines>,
    sink: Box<dyn Sink>,
    context: Context,
    /// The speech volume, and the authored level of the line under it.
    volume: f32,
    level: f32,
    /// The event and the speaker of a line played outside the queue, while it may still sound.
    by_hand: Option<Line>,
    /// Why the last line could not be said, for `speech`.
    last_error: Option<String>,
    said: u32,
    /// The line in progress was stopped from outside, so its end is no end of a transmission.
    cut: bool,
}

/// Plays the line a dispatcher asks for: takes it from the recordings and puts it on the sink.
pub struct Speaker<'a> {
    pub lines: &'a mut dyn Lines,
    pub sink: &'a mut dyn Sink,
    pub error: &'a mut Option<String>,
    pub said: &'a mut u32,
}

impl Voice for Speaker<'_> {
    fn busy(&self) -> bool {
        self.sink.busy()
    }

    fn play(&mut self, event: &SpeechEvent, request: &Request, cut: bool) -> bool {
        let numbered = params::lib_params(&event.name, request.speaker, &request.params);
        let pcm = match self.lines.take(event.id, request.speaker, &numbered) {
            Ok(pcm) => pcm,
            Err(e) => {
                log::debug!("speech {}: {e}", event.name);
                *self.error = Some(format!("{}: {e}", event.name));
                return false;
            }
        };
        if cut {
            self.sink.stop();
        }
        if let Err(e) = self.sink.play(&pcm) {
            *self.error = Some(format!("{}: {e}", event.name));
            return false;
        }
        *self.said += 1;
        log::debug!("speech: {} ({:.1} s)", event.name, pcm.frames() as f32 / pcm.sample_rate.max(1) as f32);
        true
    }
}

impl Speech {
    pub fn new(
        events: Vec<SpeechEvent>,
        tune: SpeechTune,
        lines: Box<dyn Lines>,
        sink: Box<dyn Sink>,
        rng: Rng,
    ) -> Self {
        Self {
            dispatcher: Dispatcher::new(events, tune, rng),
            lines,
            sink,
            context: Context::default(),
            volume: 1.0,
            level: 1.0,
            by_hand: None,
            last_error: None,
            said: 0,
            cut: false,
        }
    }

    pub fn dispatcher(&self) -> &Dispatcher {
        &self.dispatcher
    }

    pub fn dispatcher_mut(&mut self) -> &mut Dispatcher {
        &mut self.dispatcher
    }

    pub fn lines(&self) -> &dyn Lines {
        self.lines.as_ref()
    }

    /// The speech volume (linear, 0 to 1). Zero switches speech off: requests are refused.
    pub fn set_volume(&mut self, amplitude: f32) {
        self.volume = amplitude;
        self.sink.set_volume(amplitude * self.level);
        self.dispatcher.set_enabled(amplitude > AUDIBLE);
    }

    /// The authored level of the line that sounds, under the speech volume.
    pub fn set_level(&mut self, level: f32) {
        if self.level == level {
            return;
        }
        self.level = level;
        self.sink.set_volume(self.volume * level);
    }

    /// The line the channel is busy with: the queue's, or one played by hand.
    pub(in crate::audio) fn line(&self) -> Option<Line> {
        if let Some(line) = self.by_hand.filter(|_| self.sink.busy()) {
            return Some(line);
        }
        let (event, request) = self.dispatcher.channel()?;
        Some(describe(self.dispatcher.event(event)?, request.speaker, &request.params))
    }

    /// The state of the game the rules look at.
    pub fn set_context(&mut self, context: Context) {
        self.context = context;
    }

    /// Ask for an event to be said, in any variant of its wording.
    pub fn request(&mut self, event: u32, speaker: u16) -> Outcome {
        self.request_with(event, speaker, SpeechParams::new())
    }

    /// Ask for an event to be said by `speaker` (1 to 9; 0 for any) in the wording `params` describes.
    pub fn request_with(&mut self, event: u32, speaker: u16, params: SpeechParams) -> Outcome {
        self.dispatcher.request(event, Request { speaker, actor: None, params })
    }

    /// Ask for an event to be said as `request` describes (the speaker, the unit that would speak, the wording).
    pub fn request_as(&mut self, event: u32, request: Request) -> Outcome {
        self.dispatcher.request(event, request)
    }

    /// Stop the line that sounds and withdraw every waiting request, keeping what was said (the original's
    /// `ClearPlayback`).
    pub fn clear_playback(&mut self) {
        self.sink.stop();
        self.cut = true;
        self.by_hand = None;
        self.dispatcher.clear_pending();
    }

    /// Once per frame, with the time since the last one. Gives the radio static that a line's start or end calls for.
    pub(in crate::audio) fn update(&mut self, dt: f32) -> Option<Chirp> {
        let previous = self.said;
        let cut = std::mem::take(&mut self.cut);
        let ended = self.dispatcher.playing().map(|(event, _)| event).filter(|_| !cut && !self.sink.busy());
        let mut speaker = Speaker {
            lines: &mut *self.lines,
            sink: &mut *self.sink,
            error: &mut self.last_error,
            said: &mut self.said,
        };
        self.dispatcher.update(dt, self.context, &mut speaker);
        if self.said != previous || !self.sink.busy() {
            self.by_hand = None;
        }
        let started = self.dispatcher.current().filter(|_| self.said != previous);
        let chirps = |event: Option<u32>| {
            event.and_then(|event| self.dispatcher.event(event)).is_some_and(|event| event.radio_chirp)
        };
        // Only one sounds at a time, so the end of a line goes before the start of the next.
        match (chirps(ended), chirps(started)) {
            (true, _) => Some(Chirp::After),
            (_, true) => Some(Chirp::Before),
            _ => None,
        }
    }

    /// Say `event` at once, outside the queue and its rules, cutting any line in progress. Returns the length in
    /// seconds.
    pub fn play_now(&mut self, event: u32, speaker: u16, params: &SpeechParams) -> Result<f32, String> {
        let name = self.dispatcher.event(event).map_or("", |e| e.name.as_str());
        let pcm = self.lines.take(event, speaker, &params::lib_params(name, speaker, params))?;
        self.sink.stop();
        self.sink.play(&pcm)?;
        self.by_hand = self.dispatcher.event(event).map(|event| describe(event, speaker, params));
        Ok(pcm.frames() as f32 / pcm.sample_rate.max(1) as f32)
    }

    /// Play one recording by its place in the index, outside the queue. Returns the length in seconds.
    pub fn play_take(&mut self, bank: usize, take: usize) -> Result<f32, String> {
        let pcm = self.lines.bank_take(bank, take)?;
        self.by_hand = None;
        self.sink.stop();
        self.sink.play(&pcm)?;
        Ok(pcm.frames() as f32 / pcm.sample_rate.max(1) as f32)
    }

    /// Stop the line that is sounding and withdraw every request.
    pub fn silence(&mut self) {
        self.sink.stop();
        self.by_hand = None;
        self.dispatcher.reset();
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn said(&self) -> u32 {
        self.said
    }
}
