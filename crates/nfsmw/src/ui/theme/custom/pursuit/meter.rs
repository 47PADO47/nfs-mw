//! Which way the chase is going, at the bottom centre: two runs of leaning ticks from a white mark in the middle. The left
//! one fills outward, in `danger`, as the police close in to bust the player; the right one as the cooldown runs down (in
//! `nav`) or a hiding spot takes the player in (in `success`). The ticks grow towards the ends, so how close it is reads
//! from the shape alone. Both words are quiet at first and take their side's colour as it fills; one stands up large once
//! its side is past the half ([`URGENT`]).

use blackbox_ui::Rect;

use super::super::layout::Anchor;
use super::super::memory::Frame;
use super::super::parts::{Parts, edges, left, right};
use super::super::shape::{Shape, clear, mix};
use super::super::text::Label;
use super::super::tokens::{Motion, keys};
use super::model::PanelModel;
use crate::i18n::t;

/// The meter at scale 1: the length of one side, its ticks, and how far up from the safe area's bottom it sits.
const SIDE: f32 = 112.0;
const TICKS: usize = 14;
const RAISE: f32 = 20.0;
/// A tick: the share of its pitch it fills, and its height in the middle and at the end.
const TICK_SHARE: f32 = 0.62;
const TICK_HEIGHT: (f32, f32) = (7.0, 17.0);
/// The gap between the middle's mark and the first tick, and the mark.
const MIDDLE_GAP: f32 = 5.0;
const NOTCH: (f32, f32) = (3.0, 17.0);
/// The words: their size on a side past [`URGENT`] and before it, the gap to the ticks, and the room they have.
const WORD_SIZE: f32 = 19.0;
const WORD_REST: f32 = 12.0;
const WORD_GAP: f32 = 9.0;
const WORD_WIDTH: f32 = 110.0;
/// The share of an unlit tick, and of the word of a side that rests.
const EMPTY: f32 = 0.26;
const RESTING: f32 = 0.55;
/// The share from which a side is close: its word stands up, and the bust pulses; and how long a pulse takes, seconds.
const URGENT: f32 = 0.5;
const PULSE_SECS: f32 = 0.6;

/// One side of the meter: how full it is, 0 to 1, its colour and its word.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub fill: f32,
    pub key: &'static str,
    pub word: String,
}

/// The two sides for `model`, busted first; `None` while neither has anything to say.
pub fn sides(model: &PanelModel) -> Option<[Side; 2]> {
    let bust = model.bust.unwrap_or(0.0);
    let away = match (model.hiding, model.cooldown) {
        (Some(hiding), cooldown) if hiding > 0.0 && cooldown.is_none() => {
            Side { fill: hiding, key: keys::SUCCESS, word: t!("hud-pursuit-hiding") }
        }
        (_, cooldown) => Side { fill: cooldown.unwrap_or(0.0), key: keys::NAV, word: t!("hud-pursuit-escaping") },
    };
    if bust <= 0.0 && away.fill <= 0.0 && model.cooldown.is_none() {
        return None;
    }
    Some([Side { fill: bust, key: keys::DANGER, word: t!("hud-pursuit-busted") }, away])
}

/// How bright tick `i` of [`TICKS`] is at `fill`, 0 to 1: the one the fill has reached is part lit.
pub fn lit(fill: f32, i: usize) -> f32 {
    (fill * TICKS as f32 - i as f32).clamp(0.0, 1.0)
}

/// Draws the meter for `model`.
pub fn draw(parts: &mut Parts<'_>, model: &PanelModel, frame: &Frame, motion: &Motion) {
    let Some([bust, away]) = sides(model) else { return };
    let width = 2.0 * (SIDE + WORD_GAP + WORD_WIDTH);
    let place = parts.place(Anchor::BottomCentre, (0.0, -RAISE), (width, TICK_HEIGHT.1 + 8.0));
    let beat = match motion.pulse_moves && bust.fill >= URGENT {
        true => 0.5 + 0.5 * (frame.now * std::f32::consts::TAU / PULSE_SECS).sin(),
        false => 0.0,
    };
    ground(parts, place);
    run(parts, place, &bust, (-1.0, beat));
    run(parts, place, &away, (1.0, 0.0));
    let s = parts.scale();
    let notch = Rect::new(place.x, place.y, NOTCH.0 * s, NOTCH.1 * s);
    let white = parts.colour(keys::TEXT, 1.0);
    parts.shape(Shape::new().slab(notch, white));
}

/// The dark ground under the whole meter: full behind the ticks, gone at both ends.
fn ground(parts: &mut Parts<'_>, place: Rect) {
    let ink = parts.colour(keys::INK, 0.66);
    let half = SIDE * parts.scale();
    let row = |x0: f32, x1: f32| edges(x0, place.min_y(), x1, place.max_y());
    let shape = Shape::new()
        .across(row(place.min_x(), place.x - half), clear(ink), ink)
        .slab(row(place.x - half, place.x + half), ink)
        .across(row(place.x + half, place.max_x()), ink, clear(ink));
    parts.shape(shape);
}

/// One side of the meter, going `way` (-1 left, 1 right) from the middle: its ticks, lighter by `beat`, and its word.
fn run(parts: &mut Parts<'_>, place: Rect, side: &Side, (way, beat): (f32, f32)) {
    let s = parts.scale();
    let pitch = (SIDE - MIDDLE_GAP) / TICKS as f32;
    let (full, empty) = (parts.colour(side.key, 1.0), parts.colour(keys::TEXT, EMPTY));
    let full = mix(full, parts.colour(keys::TEXT, 1.0), 0.45 * beat);
    let mut ticks = Shape::new();
    for i in 0..TICKS {
        let along = (i as f32 + 0.5) / TICKS as f32;
        let x = place.x + way * (MIDDLE_GAP + (i as f32 + 0.5) * pitch) * s;
        let height = TICK_HEIGHT.0 + (TICK_HEIGHT.1 - TICK_HEIGHT.0) * along;
        let tick = Rect::new(x, place.y, TICK_SHARE * pitch * s, height * s);
        ticks = ticks.slab(tick, mix(empty, full, lit(side.fill, i)));
    }
    parts.shape(ticks);
    let from = place.x + way * (SIDE + WORD_GAP) * s;
    let to = from + way * WORD_WIDTH * s;
    let cell = edges(from.min(to), place.min_y(), from.max(to), place.max_y());
    let flags = match way < 0.0 {
        true => right(),
        false => left(),
    };
    let word = side.word.to_uppercase();
    if side.fill < URGENT {
        let near = side.fill / URGENT;
        let mut label = Label::heading(word, WORD_REST).justify(flags);
        if side.fill > 0.0 {
            label = label.colour(side.key);
        }
        parts.dim(RESTING + (1.0 - RESTING) * near, |parts| parts.bare(label, cell));
        return;
    }
    let label = parts.fitted(Label::stencil(word, WORD_SIZE).colour(side.key).justify(flags), cell.w);
    parts.bare(label, cell);
}
