//! The two arcs round the dial, for what the player spends: the nitrous up its left side and the speedbreaker over its
//! top. Each starts at a small sign, and they differ by more than colour: the nitrous is one solid arc behind a pair of
//! chevrons, the speedbreaker a row of [`BEATS`] beats behind a clock.
//!
//! - **At rest** an arc stands in its colour, filled to its charge. **In use** it burns white-hot, thicker, and throws a
//!   light; the start of a burn flares once (a static highlight with motion reduction). **Refilling** it is dimmed behind
//!   a bright end. **Empty** its sign is dimmed with it.
//! - A car without nitrous has no nitrous arc. In free roam the speedbreaker leaves once it has rested full and unused for
//!   `memory::SPEEDBREAKER_HIDE_S`, and returns as soon as it is used or drains; in races and pursuits it stays.

use blackbox_ui::{LineCap, Polyline};

use super::super::art;
use super::super::parts::Parts;
use super::super::shape::{Rgba, Shape, mix};
use super::super::tokens::keys;
use super::frame::{Frame, OUTER, RING};
use super::memory::Presented;
use crate::hud::HudState;

/// The beats of the speedbreaker's arc, and the space between two in degrees.
pub const BEATS: usize = 5;
const BEAT_GAP: f32 = 2.4;
/// The arcs' middle radius and thickness, in dial units, and how much thicker one in use is.
const RADIUS: f32 = (RING + OUTER) / 2.0 + 0.6;
const THICK: f32 = 4.0;
const IN_USE: f32 = 1.35;
/// The dark bed under an arc: how much wider it is, and its strength.
const BED: f32 = 2.6;
const BED_SHADE: f32 = 0.62;
/// An arc's empty part, what is left of it while it refills, and its sign when there is nothing to spend.
const TRACK: f32 = 0.20;
const REFILL: f32 = 0.55;
const SPENT: f32 = 0.35;
/// The charge under which there is nothing to spend.
const EMPTY: f32 = 0.02;
/// How long the bright end of a refilling arc is, in degrees.
const END: f32 = 5.0;
/// The degrees between two points of an arc.
const STEP: f32 = 4.0;

/// The sign an arc starts at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Chevrons,
    Clock,
}

/// One arc to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub sign: Sign,
    /// Where its sign stands and where the arc runs from and to, in degrees clockwise from three o'clock.
    at: f32,
    from: f32,
    to: f32,
    beats: usize,
    /// How full it is, 0 to 1.
    pub fill: f32,
    pub key: &'static str,
    /// How strongly it burns, 0 to 1: nothing at rest.
    pub heat: f32,
    pub refilling: bool,
}

/// The nitrous arc, or `None` for a car without nitrous.
pub fn nitrous(hud: &HudState, presented: &Presented) -> Option<Arc> {
    if !hud.has_nos {
        return None;
    }
    let heat = match hud.telemetry.nos_burning || presented.nos_pulse > 0.0 {
        true => 0.5 + 0.5 * presented.nos_pulse,
        false => 0.0,
    };
    Some(Arc {
        sign: Sign::Chevrons,
        at: 124.0,
        from: 132.0,
        to: 228.0,
        beats: 1,
        fill: presented.nos,
        key: keys::NITROUS,
        heat,
        refilling: presented.nos_refilling,
    })
}

/// The speedbreaker's arc, or `None` while it rests hidden in free roam.
pub fn speedbreaker(hud: &HudState, presented: &Presented) -> Option<Arc> {
    if presented.speedbreaker_hidden {
        return None;
    }
    let heat = match hud.speedbreaker_active {
        true => 0.6,
        false => 0.0,
    };
    Some(Arc {
        sign: Sign::Clock,
        at: 240.0,
        from: 248.0,
        to: 344.0,
        beats: BEATS,
        fill: hud.speedbreaker.clamp(0.0, 1.0),
        key: keys::SPEEDBREAKER,
        heat,
        refilling: presented.speedbreaker_refilling,
    })
}

/// The beats of an arc from `from` to `to` degrees: each one's ends.
fn beats(arc: &Arc) -> impl Iterator<Item = (f32, f32)> {
    let (from, count) = (arc.from, arc.beats);
    let long = (arc.to - arc.from - BEAT_GAP * (count - 1) as f32) / count as f32;
    (0..count).map(move |i| {
        let start = from + i as f32 * (long + BEAT_GAP);
        (start, start + long)
    })
}

/// A stroke along the ring from `from` to `to` degrees, `thick` dial units wide. Nothing when it has no length.
fn stroke(parts: &mut Parts<'_>, frame: &Frame, (from, to): (f32, f32), thick: f32, colour: Rgba) {
    if to - from < 0.2 {
        return;
    }
    let steps = ((to - from) / STEP).ceil().max(1.0) as usize;
    let points = (0..=steps).map(|i| frame.around(from + (to - from) * i as f32 / steps as f32, RADIUS)).collect();
    let line = Polyline::new(points, thick * frame.unit() / art::LINE_BODY, colour).with_cap(LineCap::Butt);
    parts.push(line.with_texture(art::LINE));
}

/// Adds `arc`.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, arc: &Arc) {
    let colour = parts.colour(arc.key, 1.0);
    let hot = mix(colour, parts.colour(keys::TEXT, 1.0), 0.75 * arc.heat);
    let thick = THICK * (1.0 + (IN_USE - 1.0) * (2.0 * arc.heat).min(1.0));
    let bed = parts.colour(keys::INK, BED_SHADE);
    stroke(parts, frame, (arc.at - 6.0, arc.to + 1.2), THICK + BED, bed);
    let end = arc.from + (arc.to - arc.from) * arc.fill;
    let body = match arc.refilling && arc.heat == 0.0 {
        true => parts.colour(arc.key, REFILL),
        false => hot,
    };
    if arc.heat > 0.0 {
        stroke(parts, frame, (arc.from, end), 3.4 * thick, parts.colour(arc.key, 0.4 * arc.heat));
    }
    let track = parts.colour(keys::TEXT, TRACK);
    for (from, to) in beats(arc) {
        stroke(parts, frame, (from.max(end.min(to)), to), THICK, track);
        stroke(parts, frame, (from, to.min(end)), thick, body);
    }
    if arc.refilling && arc.heat == 0.0 {
        stroke(parts, frame, ((end - END).max(arc.from), end), THICK, colour);
    }
    let strength = match arc.fill < EMPTY {
        true => SPENT,
        false => 1.0,
    };
    sign(parts, frame, arc, parts.colour(arc.key, strength));
}

/// Adds the sign `arc` starts at.
fn sign(parts: &mut Parts<'_>, frame: &Frame, arc: &Arc, colour: Rgba) {
    let (at, u) = (frame.around(arc.at, RADIUS), frame.unit());
    let ground = parts.colour(keys::INK, 0.9);
    let shape = Shape::new().upright().texture(art::DISC, frame.square(at, 10.5), ground);
    let shape = match arc.sign {
        Sign::Chevrons => shape.chevron((at.x - 1.3 * u, at.y), 5.0 * u, 1.5 * u, 1.0, colour).chevron(
            (at.x + 1.5 * u, at.y),
            5.0 * u,
            1.5 * u,
            1.0,
            colour,
        ),
        Sign::Clock => shape
            .texture(art::RING, frame.square(at, 7.4), colour)
            .slab(blackbox_ui::Rect::new(at.x, at.y - 0.9 * u, 0.9 * u, 2.4 * u), colour)
            .slab(blackbox_ui::Rect::new(at.x + 0.8 * u, at.y, 2.2 * u, 0.9 * u), colour),
    };
    parts.shape(shape);
}
