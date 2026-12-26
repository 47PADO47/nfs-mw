//! The `Banner` slot of the Custom HUD (`docs/specs/custom-hud/layout.md` section 3): the transient cards, each where
//! its zone is.
//!
//! - **Top-left column**: the race's intro card during the intro (with the Advanced preset; the original has none); otherwise the discovery chips (`free_roam/chips.rs`).
//! - **Bottom centre**: the entry prompt of the place the car stands in.
//! - **Upper third, top-centre**: the countdown (`race/intro.rs`), the escape and busted cards (`pursuit/end_card.rs`), or
//!   the card of a cop car wrecked (`pursuit/takedown.rs`) or of a speed camera (`camera_card.rs`).
//! - **Top centre**: the calls: the race's banner line (a checkpoint, a lap, the race-over line), the career's total bounty
//!   after a chase and a mod's line (`bb.hud`), the lines the HUD package's message group and the world's egui card showed.
//!
//! A race's message card (`message_card.rs`) takes the whole window and stands alone.
//!
//! Under Custom the world leaves its egui cards out (`hud/cards.rs`), so this is where the player reads them. Nothing
//! shows while the HUD is hidden.

use blackbox_pursuit::EndReason;
use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::camera_card;
use super::feed::{CustomFeed, CustomFeedCell};
use super::free_roam::chips;
use super::layout::Anchor;
use super::map::cue;
use super::memory::Frame;
use super::message_card;
use super::mode::{Detail, HudMode};
use super::parts::{Drawn, Parts, centred, edges};
use super::pursuit::{end_card, takedown};
use super::race::intro::{countdown, intro_card};
use super::radar;
use super::shape::ease_out;
use super::strike;
use super::text::Label;
use super::tokens::{Motion, keys, ramp};
use super::words::grouped;
use crate::hud::{Message, MessageKind, ModMessageTone, TOTAL_BOUNTY_SECS as TOTAL_SECS, game_word};

/// A call's box at scale 1, how far down the first one sits, and the words' size, plain and big.
const CALL_BOX: (f32, f32) = (340.0, 24.0);
/// What a second line adds to the box, and its size.
const CALL_LINE: f32 = 13.0;
const CALL_LINE_SIZE: f32 = 11.5;
const CALL_DOWN: f32 = 6.0;
/// The room beside the words on their panel.
const CALL_PAD: f32 = 22.0;
const CALL_SIZE: f32 = 18.0;
const BIG_SIZE: f32 = 23.0;
/// The career's total bounty after a chase: the game's word for it, and its size.
const LABEL_TOTAL_BOUNTY: u32 = 0x7D01_71E4;
const TOTAL_SIZE: f32 = 14.0;
/// The longest call the stencil sets: more words than this are read, not glanced at, and take the plain face.
const GLANCED: (usize, usize) = (3, 18);

/// The Custom `Banner` component.
pub struct Banner {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl Banner {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for Banner {
    /// The cards place themselves in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        self.drawn = match feed.card_age {
            Some(age) => message_card::draw(&feed, age, cx),
            None => draw(&feed, &self.feed.memory().frame(&feed), cx),
        };
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The cards of the frame.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    if frame.mode() == HudMode::Hidden {
        return Drawn::default();
    }
    let motion = Motion::for_settings(&feed.settings);
    let hud = &feed.hud;
    // The original's drag package keeps its messages up through the Speedbreaker; the other one fades them with the rest.
    let hud_box = match hud.drag {
        true => feed.frame().with_shown(1.0),
        false => feed.frame(),
    };
    let mut parts = Parts::new(cx, hud_box, &feed.settings);
    let count = hud.race.and_then(|race| race.count);
    // The top-left column: the intro card until the countdown starts, else the discovery chips.
    let introduced = frame.mode() == HudMode::RaceIntro && count.is_none();
    let intro =
        hud.context.race_intro.as_ref().filter(|_| introduced && Detail::of(&feed.settings) == Detail::Advanced);
    match intro {
        Some(intro) => {
            parts.fade(frame.opacity(|mode| mode == HudMode::RaceIntro, &motion));
            intro_card(&mut parts, intro, cue::taken(feed), frame.clock.age(frame.now), &motion);
        }
        None => chips::draw(&mut parts, feed, frame, &motion),
    }
    chips::caption(&mut parts, feed, frame, &motion);
    chips::entry(&mut parts, feed, frame, &motion);
    chips::letter(&mut parts, feed, frame, &motion);
    // The upper third: the countdown, or the end of a chase.
    if let Some(step) = count {
        parts.fade(1.0);
        let age = frame.marks.count.map_or(0.0, |mark| frame.age(mark.since));
        countdown(&mut parts, step, age, &motion);
    }
    let end = hud.context.pursuit_end.as_ref().filter(|_| count.is_none());
    if let Some((end, kind)) = end.and_then(|end| end_card::end_kind(end, hud.busted_overlay).map(|kind| (end, kind))) {
        parts.fade(end_card::card_opacity(end.since_end, &motion));
        let total = hud.total_bounty.or(hud.career_bounty).filter(|_| !hud.score_hidden);
        let bounty = end_card::Bounty { earned: frame.marks.chase_bounty, total };
        end_card::draw(&mut parts, end, kind, bounty, &motion);
    }
    if count.is_none() && end.is_none() {
        strikes(&mut parts, feed, frame, &motion);
    }
    calls(&mut parts, feed, frame, &motion);
    parts.finish()
}

/// The card of a speed camera or of a cop car wrecked: of the later one, when both are up.
fn strikes(parts: &mut Parts<'_>, feed: &CustomFeed, frame: &Frame, motion: &Motion) {
    let wreck = feed.hud.message.as_ref().and_then(|message| message.wreck.as_ref()).zip(frame.marks.takedown);
    let shot = frame.marks.shot.filter(|shot| shot.up(frame.now));
    if let Some(shot) = shot.filter(|shot| wreck.is_none_or(|(_, hit)| shot.since >= hit.since)) {
        let middle = strike::middle(feed, camera_card::HEIGHT);
        camera_card::draw(parts, &shot, frame.age(shot.since), (middle, feed.units), motion);
        return;
    }
    if let Some((wreck, hit)) = wreck {
        let middle = strike::middle(feed, takedown::HEIGHT);
        takedown::draw(parts, wreck, (hit, frame.age(hit.since)), middle, motion);
    }
}

/// How far down the first call starts at scale 1: under the detector, and under a card that the mirror pushed down.
fn calls_down(feed: &CustomFeed, frame: &Frame) -> f32 {
    let carded = feed.mirror && frame.marks.shot.is_some_and(|shot| shot.up(frame.now));
    CALL_DOWN
        + match carded {
            true => strike::middle(feed, camera_card::HEIGHT) + camera_card::HEIGHT / 2.0,
            false => radar::taken(feed),
        }
}

/// The calls at the top: the race's, then a mod's.
fn calls(parts: &mut Parts<'_>, feed: &CustomFeed, frame: &Frame, motion: &Motion) {
    let hud = &feed.hud;
    let mut down = calls_down(feed, frame);
    // The end card says "busted" already, and a cop car wrecked and a speed camera have their own card.
    let told = |message: &Message| {
        let busted = message.kind == MessageKind::Busted && hud.context.pursuit_end.is_some();
        busted || message.wreck.is_some() || matches!(message.kind, MessageKind::SpeedTrap { .. })
    };
    if let Some(message) = hud.message.as_ref().filter(|message| !message.text.is_empty() && !told(message)) {
        let age = frame.marks.message.map_or(0.0, |mark| frame.age(mark.since));
        parts.fade(ramp(age, motion.fade_in));
        down += call(parts, down, &message.text, (CALL_SIZE, keys::TEXT, keys::ACCENT), age, motion) + 5.0;
    }
    // The escape card has the total on its second line.
    let escaped = hud.context.pursuit_end.as_ref().is_some_and(|end| end.reason == EndReason::Evaded);
    if let Some((total, age)) = feed.total_bounty.filter(|_| !escaped && !hud.score_hidden) {
        parts.fade(ramp(age, motion.fade_in).min(ramp(TOTAL_SECS - age, motion.fade_out)));
        let text = format!("{} {}", game_word(LABEL_TOTAL_BOUNTY, "Total bounty:"), grouped(total));
        down += call(parts, down, &text, (TOTAL_SIZE, keys::TEXT, keys::ACCENT), age, motion) + 5.0;
    }
    if let Some((text, tone)) = &hud.context.mod_message {
        parts.fade(1.0);
        let look = match tone {
            ModMessageTone::Info => (CALL_SIZE, keys::TEXT, keys::ACCENT),
            ModMessageTone::Warning => (CALL_SIZE, keys::CAUTION, keys::CAUTION),
            ModMessageTone::Big => (BIG_SIZE, keys::TEXT, keys::ACCENT),
        };
        call(parts, down, text, look, f32::INFINITY, motion);
    }
}

/// A call across the top centre at `down` units under the safe area's top: the words on a panel that opens from the middle.
/// `look` is the words' size, their colour and the mark's. A line break (the game's own text has one before a combo's
/// bounty) starts a second, smaller line. Returns the call's height at scale 1.
fn call(
    parts: &mut Parts<'_>,
    down: f32,
    text: &str,
    (size, key, mark): (f32, &'static str, &'static str),
    age: f32,
    motion: &Motion,
) -> f32 {
    let (first, second) = lines(text);
    let height = match second.is_empty() {
        true => CALL_BOX.1,
        false => CALL_BOX.1 + CALL_LINE,
    };
    let open = match motion.pulse_moves {
        true => ease_out(age, 1.5 * motion.slide),
        false => 1.0,
    };
    let whole = parts.place(Anchor::TopCentre, (0.0, down), (CALL_BOX.0, height));
    let label = headline(&first, size).colour(key).justify(centred());
    let label = parts.fitted(label, 0.86 * whole.w);
    let width = (parts.width(&label) + 2.0 * CALL_PAD * parts.scale()).clamp(0.3 * whole.w, whole.w);
    parts.band(Rect { w: width * (0.3 + 0.7 * open), ..whole }, mark);
    let split = whole.min_y() + CALL_BOX.1 * parts.scale();
    parts.text(label, edges(whole.min_x(), whole.min_y(), whole.max_x(), split));
    if !second.is_empty() {
        let label = Label::heading(second.to_uppercase(), CALL_LINE_SIZE).colour(keys::TEXT).justify(centred());
        let label = parts.fitted(label, 0.86 * whole.w);
        parts.text(label, edges(whole.min_x(), split - 4.0 * parts.scale(), whole.max_x(), whole.max_y()));
    }
    height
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
fn lines(text: &str) -> (String, String) {
    let mut lines = text.split(['\n', '^']).map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default().to_owned();
    (first, lines.collect::<Vec<_>>().join("  "))
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn a_call_is_one_line_or_a_line_and_the_rest() {
        assert_eq!(lines("Lap 2 of 3"), ("Lap 2 of 3".into(), String::new()));
        assert_eq!(lines("Cruiser\nCombo bounty: 500"), ("Cruiser".into(), "Combo bounty: 500".into()));
        assert_eq!(lines("One^Two\n\nThree"), ("One".into(), "Two  Three".into()));
        assert_eq!(lines(""), (String::new(), String::new()));
    }
}
