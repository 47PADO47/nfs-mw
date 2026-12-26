//! What the player spends, on the dial's ring: the nitrous up its left side and the Speedbreaker up its right, each filling
//! from its sign at the foot to the top. The end of an arc is always the charge itself; what moves is round it.
//!
//! - **The nitrous flows.** It is one arc. In use it burns white-hot, thicker, and throws a light; the start of a burn
//!   flares once. What was just burnt stays behind as a pale trail that is drawn after the arc.
//! - **The Speedbreaker comes in slices** ([`SLICES`]), as time does. In use the slice that is running out is lit, and the
//!   others stand still.
//! - **Refilling** either is dimmed behind a bright end. **Full again** a light runs up it once and its sign gives a small
//!   jump. **Spent** the empty arc blinks once, and stays broken into short pieces under a dim sign until there is charge.
//! - With motion reduction nothing runs or jumps: each of these moments is a light held for its time.
//! - A car without nitrous has no arc for it. In free roam the Speedbreaker dims once it has rested full and unused for
//!   `memory::SPEEDBREAKER_HIDE_S`, and is back as soon as it is used or drains; in races and pursuits it stays bright.

use std::f32::consts::PI;

use blackbox_ui::DEFAULT_Z;

use super::super::dial::{RING, RING_AT, TRACK, arc};
use super::super::notify::icon::icon;
use super::super::parts::Parts;
use super::super::shape::{Rgba, Shape, mix};
use super::super::tokens::keys;
use super::frame::Frame;
use super::memory::{Moment, Presented};
use crate::hud::HudState;

/// Where an arc starts at the foot and ends near the top, degrees from the top on its own side.
const FOOT: f32 = 146.0;
const TOP: f32 = 7.0;
/// Where the sign under an arc stands and its size, in dial units, and how much larger it gets as its arc is full again.
const SIGN_AT: f32 = 157.0;
const SIGN: f32 = 9.0;
const SIGN_JUMP: f32 = 0.45;
/// How much thicker an arc in use is.
const IN_USE: f32 = 1.55;
/// What is left of an arc's colour while it refills, and while it rests unused; and the share of white of its trail.
const REFILL: f32 = 0.55;
const RESTING: f32 = 0.55;
const TRAIL: f32 = 0.55;
/// How long the bright end of a refilling arc is, and the light that runs up a full one, degrees.
const END: f32 = 5.0;
const RUNNER: f32 = 20.0;
/// How many slices the Speedbreaker has, and the room between two, degrees.
pub const SLICES: u32 = 8;
const SLICE_GAP: f32 = 2.6;
/// The pieces of a spent arc: how many, how much of its place each fills, and their share of white.
const PIECES: u32 = 14;
const PIECE: f32 = 0.42;
const BROKEN: f32 = 0.42;
/// From here down there is nothing left.
const NOTHING: f32 = 0.005;

/// One arc to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Charge {
    /// The side it is on: -1 the left, 1 the right.
    pub side: f32,
    pub sign: &'static str,
    /// How full it is, 0 to 1, and how full it was a moment ago.
    pub fill: f32,
    pub trail: f32,
    pub key: &'static str,
    /// How many slices it comes in: 1 for a whole one.
    pub slices: u32,
    /// How strongly it burns, 0 to 1: nothing at rest.
    pub heat: f32,
    pub refilling: bool,
    /// It has rested full and unused for a while.
    pub resting: bool,
    /// It has just become full, or run out.
    pub ready: Moment,
    pub spent: Moment,
}

/// The nitrous arc, or `None` for a car without nitrous.
pub fn nitrous(hud: &HudState, presented: &Presented) -> Option<Charge> {
    if !hud.has_nos {
        return None;
    }
    let heat = match hud.telemetry.nos_burning || presented.nos_pulse > 0.0 {
        true => 0.5 + 0.5 * presented.nos_pulse,
        false => 0.0,
    };
    Some(Charge {
        side: -1.0,
        sign: "nitrous",
        fill: presented.nos,
        trail: presented.nos_trail,
        key: keys::NITROUS,
        slices: 1,
        heat,
        refilling: presented.nos_refilling,
        resting: false,
        ready: presented.nos_ready,
        spent: presented.nos_spent,
    })
}

/// The Speedbreaker's arc.
pub fn speedbreaker(hud: &HudState, presented: &Presented) -> Charge {
    let heat = match hud.speedbreaker_active {
        true => 0.6,
        false => 0.0,
    };
    let fill = hud.speedbreaker.clamp(0.0, 1.0);
    Charge {
        side: 1.0,
        sign: "timer",
        fill,
        trail: presented.speedbreaker_trail,
        key: keys::SPEEDBREAKER,
        slices: SLICES,
        heat,
        refilling: presented.speedbreaker_refilling,
        resting: presented.speedbreaker_hidden,
        ready: presented.speedbreaker_ready,
        spent: presented.speedbreaker_spent,
    }
}

impl Charge {
    /// The angle the arc has reached at `fill`, degrees clockwise from the top.
    fn angle(&self, fill: f32) -> f32 {
        self.side * (FOOT + (TOP - FOOT) * fill.clamp(0.0, 1.0))
    }

    /// The pieces the stretch `from` to `to` (charges) is drawn in: whole, or the parts of it on each slice.
    pub fn pieces(&self, from: f32, to: f32) -> Vec<(f32, f32)> {
        let gap = match self.slices {
            0 | 1 => 0.0,
            _ => SLICE_GAP / (FOOT - TOP) / 2.0,
        };
        let count = self.slices.max(1);
        let slice = |i: u32| (i as f32 / count as f32, (i + 1) as f32 / count as f32);
        let inner = |(a, b): (f32, f32), i: u32| {
            let a = match i {
                0 => a,
                _ => a + gap,
            };
            match i + 1 == count {
                true => (a, b),
                false => (a, b - gap),
            }
        };
        let cut = (0..count).map(|i| inner(slice(i), i)).map(|(a, b)| (a.max(from), b.min(to)));
        cut.filter(|(a, b)| b > a).collect()
    }

    /// The part of the arc that runs out now: its last slice, or none of a whole one.
    fn running(&self) -> f32 {
        let count = self.slices as f32;
        ((self.fill * count - 0.001).floor().max(0.0) / count).min(self.fill)
    }

    fn empty(&self) -> bool {
        self.fill <= NOTHING
    }
}

/// Draws stretches of one charge's arc.
struct Pen<'a> {
    frame: &'a Frame,
    charge: &'a Charge,
}

impl Pen<'_> {
    /// The stretch between two charges, `width` canvas units wide.
    fn stretch(&self, parts: &mut Parts<'_>, (from, to): (f32, f32), width: f32, colour: Rgba) {
        for (a, b) in self.charge.pieces(from, to) {
            self.arc(parts, (self.charge.angle(a), self.charge.angle(b)), width, colour);
        }
    }

    fn arc(&self, parts: &mut Parts<'_>, ends: (f32, f32), width: f32, colour: Rgba) {
        if let Some(line) = arc(self.frame.centre(), RING_AT * self.frame.unit(), ends, width, (colour, DEFAULT_Z)) {
            parts.push(line);
        }
    }

    /// The light that runs up a full arc, or the whole of it lit when nothing moves.
    fn ready(&self, parts: &mut Parts<'_>, width: f32) {
        match self.charge.ready {
            Moment::Past => {}
            Moment::Held => self.stretch(parts, (0.0, 1.0), 1.3 * width, parts.colour(keys::TEXT, 0.9)),
            Moment::Running(t) => {
                let long = RUNNER / (FOOT - TOP);
                let head = t * (1.0 + long);
                let white = parts.colour(keys::TEXT, 1.0 - 0.5 * t);
                self.stretch(parts, ((head - long).max(0.0), head.min(1.0)), 1.45 * width, white);
                let at = self.frame.at(self.charge.angle(head.min(1.0)), RING_AT);
                let reach = 8.0 * self.frame.unit();
                let light = parts.colour(self.charge.key, 0.8 * (1.0 - t));
                parts.shape(Shape::new().light(at.into(), (reach, reach), light));
            }
        }
    }

    /// The empty arc: broken into short pieces, which light up once as it runs out.
    fn broken(&self, parts: &mut Parts<'_>, width: f32) {
        let lit = match self.charge.spent {
            Moment::Past => 0.0,
            Moment::Held => 0.6,
            Moment::Running(t) => (1.0 - t) * (0.5 + 0.5 * (t * 4.0 * PI).cos()),
        };
        let colour = parts.colour(keys::TEXT, BROKEN + (1.0 - BROKEN) * lit);
        for i in 0..PIECES {
            let at = |along: f32| self.charge.angle((i as f32 + along) / (PIECES as f32 - 1.0 + PIECE));
            self.arc(parts, (at(0.0), at(PIECE)), width, colour);
        }
    }
}

/// Adds `charge`.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, charge: &Charge) {
    let u = frame.unit();
    let pen = Pen { frame, charge };
    let (colour, white) = (parts.colour(charge.key, 1.0), parts.colour(keys::TEXT, 1.0));
    let still = charge.heat == 0.0;
    let rest = match (charge.refilling, charge.resting) {
        (true, _) => parts.colour(charge.key, REFILL),
        (_, true) => parts.colour(charge.key, RESTING),
        _ => colour,
    };
    let burning = mix(colour, white, 0.75 * charge.heat);
    let hot = RING * u * (1.0 + (IN_USE - 1.0) * (2.0 * charge.heat).min(1.0));
    match charge.empty() {
        true => pen.broken(parts, 0.7 * RING * u),
        false => pen.stretch(parts, (0.0, 1.0), RING * u, parts.colour(keys::TEXT, TRACK)),
    }
    if charge.trail > charge.fill {
        pen.stretch(parts, (charge.fill, charge.trail), 0.7 * RING * u, parts.colour(keys::TEXT, TRAIL));
    }
    match (still, charge.slices > 1) {
        (true, _) => pen.stretch(parts, (0.0, charge.fill), RING * u, rest),
        (false, false) => {
            // In use the arc glows: the same arc once more, wide and faint, under it.
            let glow = |share: f32| parts.colour(charge.key, share * charge.heat);
            let (wide, near) = (glow(0.22), glow(0.30));
            pen.stretch(parts, (0.0, charge.fill), 3.6 * hot, wide);
            pen.stretch(parts, (0.0, charge.fill), 2.2 * hot, near);
            pen.stretch(parts, (0.0, charge.fill), hot, burning);
        }
        (false, true) => {
            let from = charge.running();
            pen.stretch(parts, (0.0, from), RING * u, colour);
            pen.stretch(parts, (from, charge.fill), 2.2 * hot, parts.colour(charge.key, 0.30));
            pen.stretch(parts, (from, charge.fill), hot, mix(colour, white, 0.8));
        }
    }
    let end = charge.angle(charge.fill);
    if charge.refilling && still {
        let back = (end + charge.side * END).abs().min(FOOT) * charge.side;
        pen.arc(parts, (back, end), RING * u, colour);
    }
    if !still && !charge.empty() {
        let (head, reach) = (frame.at(end, RING_AT), 9.0 * u);
        let flare = parts.colour(charge.key, charge.heat);
        parts.shape(Shape::new().light(head.into(), (reach, reach), flare));
    }
    pen.ready(parts, RING * u);
    let ink = match charge.empty() && !charge.refilling {
        false => mix(if still { rest } else { burning }, white, 0.15),
        true => parts.colour(keys::TEXT, 0.45),
    };
    let jump = match charge.ready {
        Moment::Running(t) => 1.0 + SIGN_JUMP * (t * PI).sin(),
        Moment::Past | Moment::Held => 1.0,
    };
    let at = frame.at(charge.side * SIGN_AT, RING_AT - 1.0);
    let side = SIGN * jump * u;
    parts.push(icon(charge.sign, blackbox_ui::Rect::new(at.x, at.y, side, side), ink, DEFAULT_Z));
}
