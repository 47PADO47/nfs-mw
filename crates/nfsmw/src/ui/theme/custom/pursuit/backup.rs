//! The backup the police called, at the bottom centre on top of the busted meter (`meter.rs`), where the original has it
//! too: a small tag that says how long it still takes.
//!
//! - **On its way:** `BACKUP IN` on a tile in the police's blue, and the time beside it. The tag comes up from the meter.
//! - **The last [`CLOSE`] seconds:** the whole tag is filled in `danger`, counts in tenths, and flashes at the pace of the
//!   original's row. Without motion it stands still.
//! - **There [ours]:** the tag says so for [`ARRIVED_SECS`], then it goes. The original's row leaves without a word.
//!
//! It makes no sound, as in the original. A backup that is called off, because the cooldown began, leaves at once. While
//! the Speedbreaker's bar comes in over the meter the tag makes way for it first.

use super::super::layout::Anchor;
use super::super::memory::Frame;
use super::super::parts::{Parts, centred, edges, left};
use super::super::shape::{Shape, leaned, mix};
use super::super::text::Label;
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::clock;
use super::model::Status;
use crate::hud::HudState;
use crate::i18n::t;

/// The seconds from which the backup is close: the original's row flashes from here.
pub const CLOSE: f32 = 10.0;
/// How long one flash takes, seconds: the original's.
const FLASH_SECS: f32 = 0.4;
/// How long the tag says that the backup is there, and how long it takes to go, seconds.
pub const ARRIVED_SECS: f32 = 1.6;
const LEAVE: f32 = 0.12;
/// A countdown that was this low when it went has run out, seconds; a higher one was called off.
const RUN_OUT: f32 = 0.5;
/// A countdown that is this much higher than a frame ago is another call's, seconds.
const NEW_CALL: f32 = 1.0;
/// The tag at scale 1: its height, the gap to the meter, and how far it travels as it comes up.
const HEIGHT: f32 = 20.0;
const GAP: f32 = 2.5;
const TRAVEL: f32 = 7.0;
/// The words: their size, the most room they have, and the room beside them.
const WORD_SIZE: f32 = 11.0;
const WORD_ROOM: f32 = 110.0;
const PAD: f32 = 7.0;
/// The time: its size and its room.
const TIME_SIZE: f32 = 18.0;
const TIME_ROOM: f32 = 38.0;
/// How dark the fill gets between two flashes, and how white the tag is as it comes up or changes.
const DARK: f32 = 0.5;
const LIGHT: f32 = 0.85;
/// How much faster than the rest of the HUD the tag makes way for the Speedbreaker's bar.
const MAKE_WAY: f32 = 3.0;

/// What the HUD remembers of the backup from frame to frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Backup {
    /// The seconds left, while some is on its way, and when it was called and came close, elapsed seconds.
    eta: Option<f32>,
    called: f32,
    close: Option<f32>,
    /// When the last one got there.
    arrived: Option<f32>,
    /// The seconds the last one still had when it was called off, and when that was.
    off: Option<(f32, f32)>,
}

/// What the tag says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Says {
    /// The seconds left.
    On(f32),
    Arrived,
}

/// The tag of one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tag {
    pub says: Says,
    /// How far it has come up and how much of it is still there, both 0 to 1.
    pub up: f32,
    pub shown: f32,
    /// Seconds since it came up, or since what it says last changed its look.
    pub age: f32,
}

impl Backup {
    /// Moves on to the frame `hud` at `now`.
    pub fn update(&mut self, hud: &HudState, now: f32) {
        let running = matches!(Status::of(hud.pursuit_phase), Some(Status::Active | Status::Search));
        let chase = hud.pursuit.filter(|chase| running && !chase.cooldown_shown());
        let eta = chase.map(|chase| chase.backup_eta).filter(|eta| *eta > 0.0);
        let before = std::mem::replace(&mut self.eta, eta);
        let same = before.zip(eta).is_some_and(|(before, eta)| eta <= before + NEW_CALL);
        if let Some(before) = before.filter(|_| !same) {
            match before <= RUN_OUT && chase.is_some() {
                true => self.arrived = Some(now),
                false => self.off = Some((before, now)),
            }
        }
        if eta.is_some() && !same {
            (self.called, self.close) = (now, None);
        }
        self.close = self.close.or(eta.filter(|eta| *eta <= CLOSE).map(|_| now));
    }

    /// The tag at `now`; `None` while there is nothing to say.
    pub fn tag(&self, now: f32, motion: &Motion) -> Option<Tag> {
        let since = |from: f32| (now - from).max(0.0);
        let leaving = |from: f32| 1.0 - ramp(since(from), LEAVE);
        if let Some(at) = self.arrived.filter(|at| since(*at) < ARRIVED_SECS + LEAVE) {
            let shown = leaving(at + ARRIVED_SECS);
            return Some(Tag { says: Says::Arrived, up: 1.0, shown, age: since(at) });
        }
        if let Some(eta) = self.eta {
            // One called while the last one's arrival was still up comes after it.
            let from = self.arrived.map_or(self.called, |at| self.called.max(at + ARRIVED_SECS + LEAVE));
            let up = 1.0 - (1.0 - ramp(since(from), motion.slide)).powi(3);
            let age = since(self.close.map_or(from, |close| close.max(from)));
            return Some(Tag { says: Says::On(eta), up, shown: ramp(since(from), motion.fade_in), age });
        }
        let (eta, at) = self.off.filter(|(_, at)| since(*at) < LEAVE)?;
        Some(Tag { says: Says::On(eta), up: 1.0, shown: leaving(at), age: f32::MAX })
    }
}

/// The time on the tag: `m:ss` up to the whole second, as a countdown reads, and tenths once it is close.
pub fn time(secs: f32) -> String {
    match secs <= CLOSE {
        true => format!("{:.1}", (secs.max(0.0) * 10.0).floor() / 10.0),
        false => {
            let time = clock(secs.ceil());
            time.strip_prefix('0').unwrap_or(&time).to_owned()
        }
    }
}

/// Draws the tag on what stands `foot` units up from the safe area's bottom.
pub fn draw(parts: &mut Parts<'_>, foot: f32, frame: &Frame, motion: &Motion) {
    let Some(tag) = frame.marks.backup.tag(frame.now, motion) else { return };
    let shown = tag.shown * (1.0 - MAKE_WAY * frame.breaker).max(0.0);
    if shown <= 0.0 {
        return;
    }
    let travel = match motion.pulse_moves {
        true => TRAVEL * (1.0 - tag.up),
        false => 0.0,
    };
    let raise = foot + GAP - travel;
    parts.dim(shown, |parts| match tag.says {
        Says::On(eta) => countdown(parts, raise, eta, (&tag, frame, motion)),
        Says::Arrived => arrived(parts, raise, &tag, motion),
    });
}

/// `text` as the tag's words, and the units they take with the room beside them.
fn words(parts: &Parts<'_>, text: String) -> (Label, f32) {
    let label = Label::heading(text.to_uppercase(), WORD_SIZE).colour(keys::TEXT).justify(centred());
    let label = parts.fitted(label, WORD_ROOM * parts.scale());
    let width = parts.width(&label) / parts.scale() + 2.0 * PAD;
    (label, width)
}

/// `key` as the tag is filled with it, whiter just after it came up or changed.
fn fill(parts: &Parts<'_>, key: &str, tag: &Tag, motion: &Motion) -> [u8; 4] {
    let light = 1.0 - ramp(tag.age, motion.pulse);
    mix(parts.colour(key, 1.0), parts.colour(keys::TEXT, 1.0), LIGHT * light * light)
}

/// The words on their tile and the seconds left beside them; one filled tile once it is close.
fn countdown(parts: &mut Parts<'_>, raise: f32, eta: f32, (tag, frame, motion): (&Tag, &Frame, &Motion)) {
    let (label, word) = words(parts, t!("hud-pursuit-backup-label"));
    let place = parts.place(Anchor::BottomCentre, (0.0, -raise), (word + TIME_ROOM + 2.0 * PAD, HEIGHT));
    let s = parts.scale();
    let split = place.min_x() + word * s;
    let tile = edges(place.min_x(), place.min_y(), split, place.max_y());
    let rest = edges(split, place.min_y(), place.max_x(), place.max_y());
    parts.panel(place);
    match eta <= CLOSE {
        true => {
            let dark = match motion.pulse_moves {
                true => DARK * (frame.now / FLASH_SECS).fract(),
                false => 0.0,
            };
            let ground = mix(fill(parts, keys::DANGER, tag, motion), parts.colour(keys::INK, 1.0), dark);
            parts.shape(Shape::new().slab(place, ground));
        }
        false => {
            let ground = fill(parts, keys::POLICE, tag, motion);
            parts.shape(Shape::new().slab(leaned(tile, place.y), ground));
        }
    }
    parts.text(label, tile);
    let cell = edges(rest.min_x() + PAD * s, rest.min_y(), rest.max_x() - PAD * s, rest.max_y());
    let time = Label::stencil(time(eta), TIME_SIZE).colour(keys::TEXT).justify(left());
    let time = parts.fitted(time, cell.w);
    parts.text(time, cell);
}

/// The word that the backup is there, on one tile.
fn arrived(parts: &mut Parts<'_>, raise: f32, tag: &Tag, motion: &Motion) {
    let (label, word) = words(parts, t!("hud-pursuit-backup-arrived"));
    let (_, counted) = words(parts, t!("hud-pursuit-backup-label"));
    let width = word.max(counted + TIME_ROOM + 2.0 * PAD);
    let place = parts.place(Anchor::BottomCentre, (0.0, -raise), (width, HEIGHT));
    let ground = fill(parts, keys::POLICE, tag, motion);
    parts.panel(place);
    parts.shape(Shape::new().slab(place, ground));
    parts.text(label, place);
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
