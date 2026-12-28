//! The calls at the top centre, in the `Banner` slot: the race's line (a lap time, a time bonus, a perfect start, the
//! race-over line), the career's total bounty after a chase, and a mod's line (`bb.hud`).
//!
//! Each has a place of its own under the other, and comes and goes as every message does (`arrive.rs`). A line that follows
//! another in the same place takes over its panel: the panel changes its width while the old words leave at the top and the new
//! ones come from below, so two lines never lie over each other. Figures that run on (the time left) change in place.

use blackbox_pursuit::EndReason;
use blackbox_ui::{DEFAULT_Z, Rect};

use super::arrive::{self, LEAVE_S, OPEN_S, Stand, stand};
use super::camera_card;
use super::feed::CustomFeed;
use super::layout::Anchor;
use super::memory::Frame;
use super::parts::{Parts, centred, edges};
use super::radar;
use super::shape::ease_out;
use super::strike;
use super::text::Label;
use super::tokens::{Motion, keys, ramp};
use super::words::grouped;
use crate::hud::{Message, MessageKind, ModMessageTone, game_word};

/// A call's box at scale 1, how far down the first one sits, and the words' size, plain and big.
const CALL_BOX: (f32, f32) = (340.0, 24.0);
/// What a second line adds to the box, and its size.
const CALL_LINE: f32 = 13.0;
const CALL_LINE_SIZE: f32 = 11.5;
const CALL_DOWN: f32 = 6.0;
/// The room beside the words on their panel, and between two calls.
const CALL_PAD: f32 = 22.0;
const CALL_GAP: f32 = 5.0;
const CALL_SIZE: f32 = 18.0;
const BIG_SIZE: f32 = 23.0;
/// The career's total bounty after a chase: the game's word for it, and its size.
const LABEL_TOTAL_BOUNTY: u32 = 0x7D01_71E4;
const TOTAL_SIZE: f32 = 14.0;
/// The longest call the stencil sets: more words than this are read, not glanced at, and take the plain face.
const GLANCED: (usize, usize) = (3, 18);
/// The old words of a line that is followed by another: how long they take to go, seconds, and how far up they go.
const HANDED_S: f32 = 0.09;
const HANDED_UP: f32 = 7.0;

/// What one call says and how.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The same number is the same line, whatever its figures are.
    pub serial: u32,
    pub text: String,
    pub size: f32,
    pub key: &'static str,
    pub mark: &'static str,
    pub value_key: &'static str,
}

/// One place for a call: the line in it, and the one before it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot {
    line: Option<Line>,
    before: Option<Line>,
    since: f32,
}

impl Slot {
    fn follow(&mut self, line: Option<Line>, now: f32) {
        if now < self.since {
            *self = Self::default();
        }
        let same = self.line.as_ref().map(|line| line.serial) == line.as_ref().map(|line| line.serial);
        if same {
            self.line = line;
            return;
        }
        self.before = std::mem::replace(&mut self.line, line);
        self.since = now;
    }
}

/// The places, from the top: the race's, the total bounty's, a mod's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calls([Slot; 3]);

impl Calls {
    /// Moves on to the frame at `now`, on which `lines` are up. The same frame twice changes nothing.
    pub fn follow(&mut self, lines: [Option<Line>; 3], now: f32) {
        for (slot, line) in self.0.iter_mut().zip(lines) {
            slot.follow(line, now);
        }
    }
}

/// The lines that are up in `feed`.
pub fn lines(feed: &CustomFeed) -> [Option<Line>; 3] {
    let hud = &feed.hud;
    // The end card says "busted" already, and a cop car wrecked and a speed camera have their own card.
    let told = |message: &Message| {
        let busted = message.kind == MessageKind::Busted && hud.context.pursuit_end.is_some();
        busted || message.wreck.is_some() || matches!(message.kind, MessageKind::SpeedTrap { .. })
    };
    let said =
        |serial, text, size| Line { serial, text, size, key: keys::TEXT, mark: keys::ACCENT, value_key: keys::TEXT };
    let message = hud.message.as_ref().filter(|message| !message.text.is_empty() && !told(message));
    let race = message.map(|message| {
        let mut line = said(message.serial, message.text.clone(), CALL_SIZE);
        if hud.trial.is_some()
            && let MessageKind::Split { ahead } = message.kind
        {
            line.value_key = if ahead { keys::SUCCESS } else { keys::DANGER };
        }
        line
    });
    // The escape card has the total on its second line.
    let escaped = hud.context.pursuit_end.as_ref().is_some_and(|end| end.reason == EndReason::Evaded);
    let total = feed.total_bounty.filter(|_| !escaped && !hud.score_hidden).map(|(total, _)| {
        let text = format!("{} {}", game_word(LABEL_TOTAL_BOUNTY, "Total bounty:"), grouped(total));
        said(0, text, TOTAL_SIZE)
    });
    let told_by_mod = hud.context.mod_message.as_ref().map(|(text, tone)| {
        let line = said(0, text.clone(), CALL_SIZE);
        match tone {
            ModMessageTone::Info => line,
            ModMessageTone::Warning => Line { key: keys::CAUTION, mark: keys::CAUTION, ..line },
            ModMessageTone::Big => Line { size: BIG_SIZE, ..line },
        }
    });
    [race, total, told_by_mod]
}

/// How far down the first call starts at scale 1: under the detector, and under a card that the mirror pushed down.
fn top(feed: &CustomFeed, frame: &Frame) -> f32 {
    let carded = feed.mirror && frame.marks.shot.is_some_and(|shot| shot.up(frame.now));
    CALL_DOWN
        + match carded {
            true => strike::middle(feed, camera_card::HEIGHT) + camera_card::HEIGHT / 2.0,
            false => radar::taken(feed),
        }
}

/// Adds the calls of the frame.
pub fn draw(parts: &mut Parts<'_>, feed: &CustomFeed, frame: &Frame, calls: &Calls, motion: &Motion) {
    let mut down = top(feed, frame);
    for slot in &calls.0 {
        let age = frame.age(slot.since);
        let taken = match (&slot.line, &slot.before) {
            (Some(line), Some(before)) if age < OPEN_S => {
                handed(parts, down, (before, line), age, motion);
                height(line)
            }
            (Some(line), _) => {
                call(parts, down, line, &stand(age, f32::INFINITY, motion));
                height(line) * arrive::room(age, f32::INFINITY, motion)
            }
            (None, Some(before)) if age < LEAVE_S => {
                let left = LEAVE_S - age;
                call(parts, down, before, &stand(f32::MAX, left, motion));
                height(before) * arrive::room(f32::MAX, left, motion)
            }
            _ => continue,
        };
        down += taken + CALL_GAP;
    }
}

/// A call's height at scale 1.
fn height(line: &Line) -> f32 {
    match split(&line.text).1.is_empty() {
        true => CALL_BOX.1,
        false => CALL_BOX.1 + CALL_LINE,
    }
}

/// The words on a panel that opens from the middle.
fn call(parts: &mut Parts<'_>, down: f32, line: &Line, stand: &Stand) {
    let whole = parts.place(Anchor::TopCentre, (0.0, down), (CALL_BOX.0, height(line)));
    let panel = Rect { w: width(parts, line, whole) * stand.open, ..whole };
    parts.fade(stand.opacity);
    parts.band(panel, line.mark);
    parts.dim(stand.words, |parts| words(parts, line, whole, stand.rise));
    if let Some(run) = stand.light {
        arrive::light(parts, panel, run, DEFAULT_Z);
    }
}

/// The panel while the line `from` hands it to `to`, `age` seconds after that came.
fn handed(parts: &mut Parts<'_>, down: f32, (from, to): (&Line, &Line), age: f32, motion: &Motion) {
    let place = |parts: &Parts<'_>, height| parts.place(Anchor::TopCentre, (0.0, down), (CALL_BOX.0, height));
    let t = match motion.pulse_moves {
        true => ease_out(age, OPEN_S),
        false => 1.0,
    };
    let (old, new) = (place(parts, height(from)), place(parts, height(to)));
    let whole = place(parts, height(from) + (height(to) - height(from)) * t);
    let (a, b) = (width(parts, from, old), width(parts, to, new));
    let panel = Rect { w: a + (b - a) * t, ..whole };
    parts.fade(1.0);
    parts.band(panel, to.mark);
    let gone = ramp(age, HANDED_S);
    let up = match motion.pulse_moves {
        true => -HANDED_UP * gone,
        false => 0.0,
    };
    parts.dim(1.0 - gone, |parts| words(parts, from, old, up));
    let stand = stand(age - 0.5 * HANDED_S, f32::INFINITY, motion);
    parts.dim(stand.words * stand.opacity, |parts| words(parts, to, new, stand.rise));
}

fn first(parts: &Parts<'_>, line: &Line, whole: Rect) -> Label {
    let label = headline(&split(&line.text).0, line.size).colour(line.key).justify(centred());
    parts.fitted(label, 0.86 * whole.w)
}

/// How wide the panel of `line` is, in the box `whole`.
fn width(parts: &Parts<'_>, line: &Line, whole: Rect) -> f32 {
    let label = first(parts, line, whole);
    (parts.width(&label) + 2.0 * CALL_PAD * parts.scale()).clamp(0.3 * whole.w, whole.w)
}

/// The words of `line` in the box `whole`, `rise` units under their place. A line break (the game's own text has one before a
/// combo's bounty) starts a second, smaller line.
fn words(parts: &mut Parts<'_>, line: &Line, whole: Rect, rise: f32) {
    let s = parts.scale();
    let whole = Rect { y: whole.y + rise * s, ..whole };
    let foot = whole.min_y() + CALL_BOX.1 * s;
    let label = first(parts, line, whole);
    parts.text(label, edges(whole.min_x(), whole.min_y(), whole.max_x(), foot));
    let second = split(&line.text).1;
    if !second.is_empty() {
        let label = Label::heading(second.to_uppercase(), CALL_LINE_SIZE).colour(line.value_key).justify(centred());
        let label = parts.fitted(label, 0.86 * whole.w);
        parts.text(label, edges(whole.min_x(), foot - 4.0 * s, whole.max_x(), whole.max_y()));
    }
}

/// A call in capitals: a short one in the stencil, a longer one in the plain heavy face.
fn headline(text: &str, size: f32) -> Label {
    let short = text.split_whitespace().count() <= GLANCED.0 && text.chars().count() <= GLANCED.1;
    match short {
        true => Label::stencil(text.to_uppercase(), size),
        false => Label::display(text.to_uppercase(), size),
    }
}

/// A call's first line, and the rest of it on one second line.
fn split(text: &str) -> (String, String) {
    let mut lines = text.split(['\n', '^']).map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default().to_owned();
    (first, lines.collect::<Vec<_>>().join("  "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_time_trial_tints_the_second_line_of_a_split() {
        let mut feed = CustomFeed::default();
        for (ahead, key) in [(true, keys::SUCCESS), (false, keys::DANGER)] {
            let hud = std::sync::Arc::make_mut(&mut feed.hud);
            hud.message = Some(Message::of(9, "vs. Last Run\n+0.12", MessageKind::Split { ahead }));
            hud.trial = Some(crate::hud::TrialTarget::LastRun(77.));
            assert_eq!(lines(&feed)[0].as_ref().unwrap().value_key, key);
            std::sync::Arc::make_mut(&mut feed.hud).trial = None;
            assert_eq!(lines(&feed)[0].as_ref().unwrap().value_key, keys::TEXT);
        }
    }

    fn line(serial: u32, text: &str) -> Option<Line> {
        Some(Line {
            serial,
            text: text.into(),
            size: CALL_SIZE,
            key: keys::TEXT,
            mark: keys::ACCENT,
            value_key: keys::TEXT,
        })
    }

    #[test]
    fn a_call_is_one_line_or_a_line_and_the_rest() {
        assert_eq!(split("Lap 2 of 3"), ("Lap 2 of 3".into(), String::new()));
        assert_eq!(split("Cruiser\nCombo bounty: 500"), ("Cruiser".into(), "Combo bounty: 500".into()));
        assert_eq!(split("One^Two\n\nThree"), ("One".into(), "Two  Three".into()));
        assert_eq!(split(""), (String::new(), String::new()));
    }

    #[test]
    fn a_line_that_goes_or_is_followed_is_kept_to_leave_and_running_figures_are_the_same_line() {
        let mut slot = Slot::default();
        slot.follow(line(1, "10.00"), 5.0);
        assert_eq!((slot.since, &slot.before), (5.0, &None));
        slot.follow(line(1, "9.98"), 5.1);
        assert_eq!((slot.since, slot.line.as_ref().unwrap().text.as_str()), (5.0, "9.98"));
        slot.follow(line(2, "Next"), 6.0);
        assert_eq!((slot.since, slot.before.clone()), (6.0, line(1, "9.98")));
        slot.follow(None, 7.0);
        slot.follow(None, 7.0);
        assert_eq!((slot.since, slot.before.clone()), (7.0, line(2, "Next")), "the same frame twice");
        slot.follow(line(3, "Later"), 9.0);
        assert_eq!(slot.before, None, "what is long gone hands nothing over");
        slot.follow(line(4, "Restarted"), 0.5);
        assert_eq!((slot.since, &slot.before), (0.5, &None), "another drive");
    }
}
