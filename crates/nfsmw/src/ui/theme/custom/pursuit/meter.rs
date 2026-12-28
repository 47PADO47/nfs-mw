//! Which way the chase is going, at the bottom centre. One of two is up through the whole chase, as in the original:
//!
//! - **The meter**, while the police are on the player: two runs of leaning ticks from a white mark in the middle, for the
//!   original's signed value. The left one fills outward, in `danger`, as the police close in to bust the player; the right
//!   one, in `nav`, as the player gets away from them. The ticks grow towards the ends, so how close it is reads from the
//!   shape alone. Both words are quiet at first and take their side's colour as it fills; one stands up large once its side
//!   is past the half ([`URGENT`]).
//! - **The cooldown bar**, from the moment the cooldown begins: its word and one run of tall ticks over the whole width,
//!   which fills from the left. While a hiding spot takes the player in, the bar turns to `success` and a tile stands on it.
//!
//! What stands on it tells of the backup on its way (`backup.rs`).
//!
//! They change places at once, with one light over the ticks.

use blackbox_ui::Rect;

use super::super::layout::Anchor;
use super::super::memory::Frame;
use super::super::parts::{Parts, centred, edges, left, on, right};
use super::super::shape::{Shape, leaned, mix};
use super::super::text::Label;
use super::super::tokens::{Motion, keys, ramp};
use super::model::PanelModel;
use crate::i18n::t;

/// The meter at scale 1: the length of one side, its ticks, and how far up from the safe area's bottom it sits.
const SIDE: f32 = 106.0;
const TICKS: usize = 14;
const RAISE: f32 = 4.0;
/// A tick: the share of its pitch it fills, and its height in the middle and at the end.
const TICK_SHARE: f32 = 0.62;
const TICK_HEIGHT: (f32, f32) = (6.0, 13.0);
/// The gap between the middle's mark and the first tick, and the mark.
const MIDDLE_GAP: f32 = 5.0;
const NOTCH: (f32, f32) = (3.0, 15.0);
/// The panel's height, and the words: their size on a side past [`URGENT`] and before it, the gap to the ticks, the room
/// they have, and the room past them.
const HEIGHT: f32 = 21.0;
const WORD_SIZE: f32 = 15.0;
const WORD_REST: f32 = 10.0;
const WORD_GAP: f32 = 9.0;
const WORD_WIDTH: f32 = 66.0;
const WORD_PAD: f32 = 5.0;
/// Both panels' width.
const WIDTH: f32 = 2.0 * (SIDE + WORD_GAP + WORD_WIDTH + WORD_PAD);
/// The cooldown bar: the panel's height, the room at its ends, its word's size and room, and its ticks: how many, their
/// height, and the share of the pitch one fills.
const COOL_HEIGHT: f32 = 28.0;
const COOL_PAD: f32 = 11.0;
const COOL_WORD: (f32, f32) = (18.0, 92.0);
const COOL_TICKS: usize = 25;
const COOL_TICK: (f32, f32) = (17.0, 0.72);
/// The hiding tile on the bar: its size, the gap to the panel, and its word's size.
const HIDING: (f32, f32) = (70.0, 17.0);
const HIDING_GAP: f32 = 2.5;
const HIDING_SIZE: f32 = 13.0;
/// The share of an unlit tick, and of the word of a side that rests.
const EMPTY: f32 = 0.2;
const RESTING: f32 = 0.7;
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

/// What stands at the bottom centre.
#[derive(Clone, Debug, PartialEq)]
pub enum Gauge {
    /// The meter's two sides, busted first.
    Meter([Side; 2]),
    /// The cooldown bar: how full it is, 0 to 1, and whether a hiding spot takes the player in.
    Cooldown { fill: f32, hiding: bool },
}

impl Gauge {
    /// The one for `model`; `None` when the player turned the chase's details off, which keeps the cooldown bar.
    pub fn of(model: &PanelModel) -> Option<Self> {
        if let Some(fill) = model.cooldown {
            return Some(Self::Cooldown { fill, hiding: model.hiding });
        }
        let swing = model.swing?;
        let bust = Side { fill: swing.max(0.0), key: keys::DANGER, word: t!("hud-pursuit-busted") };
        let away = Side { fill: (-swing).max(0.0), key: keys::NAV, word: t!("hud-pursuit-escaping") };
        Some(Self::Meter([bust, away]))
    }
}

/// How far up from the safe area's bottom the gauge of `model` reaches, units at scale 1: what stands on it starts here.
pub fn top(model: &PanelModel) -> f32 {
    RAISE
        + match Gauge::of(model) {
            Some(Gauge::Cooldown { .. }) => COOL_HEIGHT,
            Some(Gauge::Meter(_)) | None => HEIGHT,
        }
}

/// How bright tick `i` of `ticks` is at `fill`, 0 to 1: the one the fill has reached is part lit.
pub fn lit(fill: f32, i: usize, ticks: usize) -> f32 {
    (fill * ticks as f32 - i as f32).clamp(0.0, 1.0)
}

/// Draws the meter or the cooldown bar for `model`.
pub fn draw(parts: &mut Parts<'_>, model: &PanelModel, frame: &Frame, motion: &Motion) {
    // The light over the ticks after the two changed places, 1 to 0.
    let changed = frame.marks.cooling.filter(|mark| mark.previous.is_some());
    let light = changed.map_or(0.0, |mark| 1.0 - ramp(frame.age(mark.since), motion.pulse));
    match Gauge::of(model) {
        Some(Gauge::Meter(sides)) => meter(parts, &sides, light, (frame, motion)),
        Some(Gauge::Cooldown { fill, hiding }) => cooldown(parts, fill, hiding, light),
        None => {}
    }
}

/// The colour of a tick nothing has lit, under the `light` of a change.
fn unlit(parts: &Parts<'_>, light: f32) -> [u8; 4] {
    parts.colour(keys::TEXT, EMPTY + (0.9 - EMPTY) * light)
}

/// The cooldown bar, `fill` full: its word, the ticks over the rest of the panel, and the tile of a hiding spot.
fn cooldown(parts: &mut Parts<'_>, fill: f32, hiding: bool, light: f32) {
    let place = parts.place(Anchor::BottomCentre, (0.0, -RAISE), (WIDTH, COOL_HEIGHT));
    let s = parts.scale();
    let key = match hiding {
        true => keys::SUCCESS,
        false => keys::NAV,
    };
    parts.panel(place);
    let from = place.min_x() + COOL_PAD * s;
    let word = edges(from, place.min_y(), from + COOL_WORD.1 * s, place.max_y());
    let label = Label::stencil(t!("hud-pursuit-status-cooldown").to_uppercase(), COOL_WORD.0).justify(left());
    let label = parts.fitted(label.colour(key), word.w);
    parts.text(label, word);
    let start = word.max_x() + WORD_GAP * s;
    let pitch = (place.max_x() - COOL_PAD * s - start) / COOL_TICKS as f32;
    let (full, empty) = (parts.colour(key, 1.0), unlit(parts, light));
    let mut ticks = Shape::new();
    for i in 0..COOL_TICKS {
        let tick = Rect::new(start + (i as f32 + 0.5) * pitch, place.y, COOL_TICK.1 * pitch, COOL_TICK.0 * s);
        ticks = ticks.slab(tick, mix(empty, full, lit(fill, i, COOL_TICKS)));
    }
    parts.shape(ticks);
    if !hiding {
        return;
    }
    let foot = place.min_y() - HIDING_GAP * s;
    let end = place.max_x();
    let tile = leaned(edges(end - HIDING.0 * s, foot - HIDING.1 * s, end, foot), place.y);
    parts.tile(tile, key);
    let word = Label::stencil(t!("hud-pursuit-hiding").to_uppercase(), HIDING_SIZE).colour(on(key));
    let word = parts.fitted(word.justify(centred()), tile.w - 2.0 * WORD_PAD * s);
    parts.text(word, tile);
}

/// The meter with its two `sides`.
fn meter(parts: &mut Parts<'_>, [bust, away]: &[Side; 2], light: f32, (frame, motion): (&Frame, &Motion)) {
    let place = parts.place(Anchor::BottomCentre, (0.0, -RAISE), (WIDTH, HEIGHT));
    let beat = match motion.pulse_moves && bust.fill >= URGENT {
        true => 0.5 + 0.5 * (frame.now * std::f32::consts::TAU / PULSE_SECS).sin(),
        false => 0.0,
    };
    parts.panel(place);
    run(parts, place, bust, (-1.0, beat, light));
    run(parts, place, away, (1.0, 0.0, light));
    let s = parts.scale();
    let notch = Rect::new(place.x, place.y, NOTCH.0 * s, NOTCH.1 * s);
    let white = parts.colour(keys::TEXT, 1.0);
    parts.shape(Shape::new().slab(notch, white));
}

/// One side of the meter, going `way` (-1 left, 1 right) from the middle: its ticks, lighter by `beat`, and its word.
fn run(parts: &mut Parts<'_>, place: Rect, side: &Side, (way, beat, light): (f32, f32, f32)) {
    let s = parts.scale();
    let pitch = (SIDE - MIDDLE_GAP) / TICKS as f32;
    let (full, empty) = (parts.colour(side.key, 1.0), unlit(parts, light));
    let full = mix(full, parts.colour(keys::TEXT, 1.0), 0.45 * beat);
    let mut ticks = Shape::new();
    for i in 0..TICKS {
        let along = (i as f32 + 0.5) / TICKS as f32;
        let x = place.x + way * (MIDDLE_GAP + (i as f32 + 0.5) * pitch) * s;
        let height = TICK_HEIGHT.0 + (TICK_HEIGHT.1 - TICK_HEIGHT.0) * along;
        let tick = Rect::new(x, place.y, TICK_SHARE * pitch * s, height * s);
        ticks = ticks.slab(tick, mix(empty, full, lit(side.fill, i, TICKS)));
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
        parts.dim(RESTING + (1.0 - RESTING) * near, |parts| parts.text(label, cell));
        return;
    }
    let label = parts.fitted(Label::stencil(word, WORD_SIZE).colour(side.key).justify(flags), cell.w);
    parts.text(label, cell);
}
