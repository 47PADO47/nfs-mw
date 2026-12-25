//! What the player spends, on the dial's ring: the nitrous up its left side and the Speedbreaker up its right, each filling
//! from its sign at the foot to the top.
//!
//! - **At rest** an arc stands in its colour, filled to its charge. **In use** it burns white-hot, thicker, and throws a
//!   light; the start of a burn flares once (a static highlight with motion reduction). **Refilling** it is dimmed behind a
//!   bright end.
//! - A car without nitrous has no arc for it. In free roam the Speedbreaker dims once it has rested full and unused for
//!   `memory::SPEEDBREAKER_HIDE_S`, and is back as soon as it is used or drains; in races and pursuits it stays bright.

use blackbox_ui::DEFAULT_Z;

use super::super::dial::{RING, RING_AT, TRACK, arc};
use super::super::notify::icon::icon;
use super::super::parts::Parts;
use super::super::shape::{Shape, mix};
use super::super::tokens::keys;
use super::frame::Frame;
use super::memory::Presented;
use crate::hud::HudState;

/// Where an arc starts at the foot and ends near the top, degrees from the top on its own side.
const FOOT: f32 = 146.0;
const TOP: f32 = 7.0;
/// Where the sign under an arc stands and its size, in dial units.
const SIGN_AT: f32 = 157.0;
const SIGN: f32 = 9.0;
/// How much thicker an arc in use is.
const IN_USE: f32 = 1.55;
/// What is left of an arc's colour while it refills, and while it rests unused.
const REFILL: f32 = 0.55;
const RESTING: f32 = 0.55;
/// How long the bright end of a refilling arc is, degrees.
const END: f32 = 5.0;

/// One arc to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Charge {
    /// The side it is on: -1 the left, 1 the right.
    pub side: f32,
    pub sign: &'static str,
    /// How full it is, 0 to 1.
    pub fill: f32,
    pub key: &'static str,
    /// How strongly it burns, 0 to 1: nothing at rest.
    pub heat: f32,
    pub refilling: bool,
    /// It has rested full and unused for a while.
    pub resting: bool,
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
        key: keys::NITROUS,
        heat,
        refilling: presented.nos_refilling,
        resting: false,
    })
}

/// The Speedbreaker's arc.
pub fn speedbreaker(hud: &HudState, presented: &Presented) -> Charge {
    let heat = match hud.speedbreaker_active {
        true => 0.6,
        false => 0.0,
    };
    Charge {
        side: 1.0,
        sign: "timer",
        fill: hud.speedbreaker.clamp(0.0, 1.0),
        key: keys::SPEEDBREAKER,
        heat,
        refilling: presented.speedbreaker_refilling,
        resting: presented.speedbreaker_hidden,
    }
}

impl Charge {
    /// The angle the arc has reached at `fill`, degrees clockwise from the top.
    fn angle(&self, fill: f32) -> f32 {
        self.side * (FOOT + (TOP - FOOT) * fill.clamp(0.0, 1.0))
    }
}

/// Adds `charge`.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, charge: &Charge) {
    let (centre, u) = (frame.centre(), frame.unit());
    let (colour, white) = (parts.colour(charge.key, 1.0), parts.colour(keys::TEXT, 1.0));
    let still = charge.heat == 0.0;
    let body = match (still && charge.refilling, still && charge.resting) {
        (true, _) => parts.colour(charge.key, REFILL),
        (_, true) => parts.colour(charge.key, RESTING),
        _ => mix(colour, white, 0.75 * charge.heat),
    };
    let thick = RING * u * (1.0 + (IN_USE - 1.0) * (2.0 * charge.heat).min(1.0));
    let (foot, end, top) = (charge.angle(0.0), charge.angle(charge.fill), charge.angle(1.0));
    let mut add = |ends, width, colour| {
        if let Some(line) = arc(centre, RING_AT * u, ends, width, (colour, DEFAULT_Z)) {
            parts.push(line);
        }
    };
    add((foot, top), RING * u, [white[0], white[1], white[2], (f32::from(white[3]) * TRACK).round() as u8]);
    // In use the arc glows: the same arc once more, wide and faint, under it.
    let glow = |share: f32| [colour[0], colour[1], colour[2], (f32::from(colour[3]) * share * charge.heat) as u8];
    add((foot, end), 3.6 * thick, glow(0.22));
    add((foot, end), 2.2 * thick, glow(0.30));
    add((foot, end), thick, body);
    if charge.refilling && still {
        let back = (end + charge.side * END).abs().min(FOOT) * charge.side;
        add((back, end), thick, colour);
    }
    if !still {
        let (head, reach) = (frame.at(end, RING_AT), 9.0 * u);
        let flare = parts.colour(charge.key, charge.heat);
        parts.shape(Shape::new().light(head.into(), (reach, reach), flare));
    }
    let at = frame.at(charge.side * SIGN_AT, RING_AT - 1.0);
    let sign = blackbox_ui::Rect::new(at.x, at.y, SIGN * u, SIGN * u);
    let ink = match charge.fill > 0.0 || charge.refilling {
        true => mix(body, white, 0.15),
        false => parts.colour(keys::TEXT, 0.45),
    };
    parts.push(icon(charge.sign, sign, ink, DEFAULT_Z));
}
