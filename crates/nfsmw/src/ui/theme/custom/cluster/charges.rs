//! What the player spends, along the panel's foot: the nitrous as one solid bar and the speedbreaker as [`BEATS`] beats, so
//! they differ by more than colour.
//!
//! - **At rest** a bar stands in its colour, filled to its charge. **In use** it burns white-hot, thicker, and throws a
//!   light; the start of a burn flares once (a static highlight with motion reduction). **Refilling** it is dimmed behind a
//!   bright end.
//! - A car without nitrous has no bar for it, and the beats take the whole foot. In free roam the speedbreaker dims once it
//!   has rested full and unused for `memory::SPEEDBREAKER_HIDE_S`, and is back as soon as it is used or drains; in races and
//!   pursuits it stays bright.

use blackbox_ui::Rect;

use super::super::parts::Parts;
use super::super::shape::{Shape, mix};
use super::super::tokens::keys;
use super::frame::{Frame, PANEL};
use super::memory::Presented;
use crate::hud::HudState;

/// The beats of the speedbreaker, and the space between two, in panel units.
pub const BEATS: usize = 5;
const BEAT_GAP: f32 = 2.0;
/// The foot: the room at both its ends, how far down its middle is, where the nitrous ends and the beats begin.
const INSET: f32 = 8.0;
const MIDDLE: f32 = 75.5;
const NITROUS_END: f32 = 100.0;
const BEATS_START: f32 = 106.0;
/// A bar's height, and how much thicker one in use is.
const THICK: f32 = 6.0;
const IN_USE: f32 = 1.4;
/// A bar's empty part, what is left of its colour while it refills, and while it rests unused.
const TRACK: f32 = 0.16;
const REFILL: f32 = 0.55;
const RESTING: f32 = 0.5;
/// How long the bright end of a refilling bar is.
const END: f32 = 4.0;

/// One bar to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Charge {
    /// Where it starts and ends along the foot, in panel units, and in how many pieces.
    from: f32,
    to: f32,
    pub beats: usize,
    /// How full it is, 0 to 1.
    pub fill: f32,
    pub key: &'static str,
    /// How strongly it burns, 0 to 1: nothing at rest.
    pub heat: f32,
    pub refilling: bool,
    /// It has rested full and unused for a while.
    pub resting: bool,
}

/// The nitrous bar, or `None` for a car without nitrous.
pub fn nitrous(hud: &HudState, presented: &Presented) -> Option<Charge> {
    if !hud.has_nos {
        return None;
    }
    let heat = match hud.telemetry.nos_burning || presented.nos_pulse > 0.0 {
        true => 0.5 + 0.5 * presented.nos_pulse,
        false => 0.0,
    };
    Some(Charge {
        from: INSET,
        to: NITROUS_END,
        beats: 1,
        fill: presented.nos,
        key: keys::NITROUS,
        heat,
        refilling: presented.nos_refilling,
        resting: false,
    })
}

/// The speedbreaker's beats.
pub fn speedbreaker(hud: &HudState, presented: &Presented) -> Charge {
    let heat = match hud.speedbreaker_active {
        true => 0.6,
        false => 0.0,
    };
    let from = match hud.has_nos {
        true => BEATS_START,
        false => INSET,
    };
    Charge {
        from,
        to: PANEL.0 - INSET,
        beats: BEATS,
        fill: hud.speedbreaker.clamp(0.0, 1.0),
        key: keys::SPEEDBREAKER,
        heat,
        refilling: presented.speedbreaker_refilling,
        resting: presented.speedbreaker_hidden,
    }
}

impl Charge {
    /// The two ends of every piece.
    fn pieces(&self) -> impl Iterator<Item = (f32, f32)> + use<> {
        let (from, count) = (self.from, self.beats);
        let long = (self.to - self.from - BEAT_GAP * (count - 1) as f32) / count as f32;
        (0..count).map(move |i| {
            let start = from + i as f32 * (long + BEAT_GAP);
            (start, start + long)
        })
    }
}

/// The part of the foot from `from` to `to`, `thick` high.
fn bar(frame: &Frame, (from, to): (f32, f32), thick: f32) -> Rect {
    frame.cell((from, MIDDLE - thick / 2.0), (to.max(from), MIDDLE + thick / 2.0))
}

/// Adds `charge`.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, charge: &Charge) {
    let colour = parts.colour(charge.key, 1.0);
    let hot = mix(colour, parts.colour(keys::TEXT, 1.0), 0.75 * charge.heat);
    let thick = THICK * (1.0 + (IN_USE - 1.0) * (2.0 * charge.heat).min(1.0));
    let end = charge.from + (charge.to - charge.from) * charge.fill;
    let still = charge.heat == 0.0;
    let body = match (still && charge.refilling, still && charge.resting) {
        (true, _) => parts.colour(charge.key, REFILL),
        (_, true) => parts.colour(charge.key, RESTING),
        _ => hot,
    };
    let track = parts.colour(keys::TEXT, TRACK);
    let lit = bar(frame, (charge.from, end), thick);
    let glow = parts.colour(charge.key, 0.6 * charge.heat);
    let mut shape = Shape::new().light((lit.x, lit.y), (0.62 * lit.w, 2.6 * lit.h), glow);
    for (from, to) in charge.pieces() {
        shape = shape
            .slab(bar(frame, (from.max(end.min(to)), to), THICK), track)
            .slab(bar(frame, (from, to.min(end)), thick), body);
    }
    if charge.refilling && still {
        shape = shape.slab(bar(frame, ((end - END).max(charge.from), end), THICK), colour);
    }
    parts.shape(shape);
}
