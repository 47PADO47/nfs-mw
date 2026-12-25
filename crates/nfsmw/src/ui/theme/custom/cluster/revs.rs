//! The revs: [`SEGMENTS`] ticks round the dial from its lower left over the top to its lower right, from 0 to `max_rpm`, and
//! when the shift cue shows. A car with forced induction has its boost as a thin arc inside them.
//!
//! - **Shape.** A tick reaches further in towards the red line, so the row swells the way the engine does, and the part past
//!   the shift point (`shift_up_rpm`, or [`HOT_OF_RED_LINE`] of the red line when the gearbox reports none) steps out once
//!   more, in the accent. Past the red line a tick is in `danger`. So the bands read by shape, not by colour alone.
//! - **The head.** The last lit tick carries a small light, which is what the eye follows.
//! - **Shift cue:** when the gearbox wants the next gear (`shift_light`), or the player drives a manual box and the revs
//!   reached `shift_up_rpm`. The gear shows it (`speed.rs`); the row flashes white once as it starts.

use blackbox_ui::DEFAULT_Z;

use super::super::dial::{TRACK, arc};
use super::super::parts::Parts;
use super::super::shape::{Shape, mix};
use super::super::tokens::keys;
use super::frame::Frame;
use super::memory::Presented;
use crate::hud::HudState;
use crate::settings::Transmission;

/// The ticks of the row, and where it starts and ends, degrees clockwise from the top.
pub const SEGMENTS: usize = 48;
const ENDS: (f32, f32) = (-128.0, 128.0);
/// A tick, in dial units: how far out it starts, its width, the first one's length and what the last one adds; the growth
/// is held back to the end of the row.
const OUTER: f32 = 51.5;
pub const TICK: f32 = 2.3;
const SHORT: f32 = 4.6;
const GROWS: f32 = 5.4;
const GROWTH: f32 = 1.8;
/// Where the longer band starts without a shift point, as a share of the red line.
pub const HOT_OF_RED_LINE: f32 = 0.85;
/// How much longer the ticks past the shift point are.
pub const TALL: f32 = 1.2;
/// An unlit tick's share of its colour: an ordinary one's, and one's past the red line, which marks where it starts.
const UNLIT: f32 = 0.26;
const UNLIT_RED: f32 = 0.55;
/// The light on the last lit tick: how far it reaches in dial units, and its share.
const HEAD: f32 = 8.0;
const HEAD_LIGHT: f32 = 0.5;
/// The boost's arc: its radius, its ends, its width, and the boost in psi that fills it (the original's gauge ends there).
const BOOST_AT: f32 = 38.5;
const BOOST_ENDS: (f32, f32) = (-46.0, 46.0);
const BOOST_WIDTH: f32 = 1.5;
const BOOST_PSI: f32 = 20.0;

/// The band a rev segment is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Normal,
    Hot,
    Red,
}

impl Band {
    /// The tick's length over an ordinary one's.
    pub fn length(self) -> f32 {
        match self {
            Band::Normal => 1.0,
            Band::Hot | Band::Red => TALL,
        }
    }
}

/// Where the tall band starts for `hud`: the shift point, or [`HOT_OF_RED_LINE`] of the red line without one.
pub fn hot_start(hud: &HudState) -> f32 {
    hud.telemetry.shift_up_rpm.unwrap_or(HOT_OF_RED_LINE * hud.red_line)
}

/// The band of a segment whose top end is at `top` rpm: red when it reaches past the red line, hot when it reaches past
/// the shift point, normal otherwise.
pub fn band(top: f32, hot: f32, red_line: f32) -> Band {
    if top > red_line {
        return Band::Red;
    }
    if top > hot {
        return Band::Hot;
    }
    Band::Normal
}

/// The band of rev segment `index` for `hud`.
pub fn segment_band(index: usize, hud: &HudState) -> Band {
    let top = (index + 1) as f32 / SEGMENTS as f32 * hud.max_rpm;
    band(top, hot_start(hud), hud.red_line)
}

/// The share of the bar the revs fill, 0 to 1. An engine with no maximum fills none of it.
pub fn rev_fraction(hud: &HudState) -> f32 {
    if hud.max_rpm.is_nan() || hud.max_rpm <= 0.0 || hud.rpm.is_nan() {
        return 0.0;
    }
    (hud.rpm / hud.max_rpm).clamp(0.0, 1.0)
}

/// How much of segment `index` (of `count`) a fill of `fraction` (0 to 1) covers: 1 for a full one, 0 for an empty
/// one, and the part in between for the segment under the fill's end.
pub fn lit(index: usize, count: usize, fraction: f32) -> f32 {
    if fraction.is_nan() {
        return 0.0;
    }
    let filled = fraction.clamp(0.0, 1.0) * count as f32;
    (filled - index as f32).clamp(0.0, 1.0)
}

/// Whether the shift cue shows: the gearbox wants the next gear, or the player drives a manual box and the revs reached
/// the shift point.
pub fn shift_cue(hud: &HudState, transmission: Transmission) -> bool {
    if hud.shift_light {
        return true;
    }
    if transmission != Transmission::Manual {
        return false;
    }
    hud.telemetry.shift_up_rpm.is_some_and(|up| hud.rpm >= up)
}

/// The length of tick `index` for `hud`, in dial units.
fn length(index: usize, hud: &HudState) -> f32 {
    let along = (index as f32 + 0.5) / SEGMENTS as f32;
    (SHORT + GROWS * along.powf(GROWTH)) * segment_band(index, hud).length()
}

/// The place `along` the row (0 to 1), degrees clockwise from the top.
fn angle(along: f32) -> f32 {
    ENDS.0 + (ENDS.1 - ENDS.0) * along
}

/// Adds the row for the presented revs.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState, presented: &Presented) {
    let [white, hot, red] = [keys::TEXT, keys::ACCENT, keys::DANGER].map(|key| parts.colour(key, 1.0));
    let (off, off_red) = (parts.colour(keys::TEXT, UNLIT), parts.colour(keys::DANGER, UNLIT_RED));
    let u = frame.unit();
    let mut shape = Shape::new().upright();
    for index in 0..SEGMENTS {
        let (on, off) = match segment_band(index, hud) {
            Band::Red => (red, off_red),
            Band::Hot => (hot, off),
            Band::Normal => (white, off),
        };
        let on = mix(on, white, presented.cue_pulse);
        let at = angle((index as f32 + 0.5) / SEGMENTS as f32);
        let long = length(index, hud);
        let (outer, inner) = (frame.at(at, OUTER), frame.at(at, OUTER - long));
        let colour = mix(off, on, lit(index, SEGMENTS, presented.revs));
        shape = shape.tile((outer + inner) / 2.0, outer - inner, TICK * u, colour);
    }
    let head = frame.at(angle(presented.revs), OUTER - 0.5 * SHORT);
    let key = match band(presented.revs * hud.max_rpm, hot_start(hud), hud.red_line) {
        Band::Red => keys::DANGER,
        Band::Hot => keys::ACCENT,
        Band::Normal => keys::TEXT,
    };
    let light = parts.colour(key, HEAD_LIGHT * (4.0 * presented.revs).min(1.0));
    parts.shape(shape.light(head.into(), (HEAD * u, HEAD * u), light));
}

/// The share of the boost's arc that `psi` fills, 0 to 1: nothing in vacuum.
pub fn boost_fraction(psi: f32) -> f32 {
    match psi.is_finite() {
        true => (psi / BOOST_PSI).clamp(0.0, 1.0),
        false => 0.0,
    }
}

/// Adds the boost's arc over the digits, for a car that has any.
pub fn boost(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState) {
    if !hud.has_turbo {
        return;
    }
    let u = frame.unit();
    let (from, to) = BOOST_ENDS;
    let end = from + (to - from) * boost_fraction(hud.boost_psi);
    for (ends, key, share) in [((from, to), keys::TEXT, TRACK), ((from, end), keys::ACCENT, 1.0)] {
        let colour = parts.colour(key, share);
        if let Some(line) = arc(frame.centre(), BOOST_AT * u, ends, BOOST_WIDTH * u, (colour, DEFAULT_Z)) {
            parts.push(line);
        }
    }
}
