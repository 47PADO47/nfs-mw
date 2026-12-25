//! The revs: [`SEGMENTS`] ticks along the panel's top, from 0 to `max_rpm`, and when the shift cue shows.
//!
//! - **Shape.** A tick grows taller towards the red line, so the row swells the way the engine does, and the part past the
//!   shift point (`shift_up_rpm`, or [`HOT_OF_RED_LINE`] of the red line when the gearbox reports none) steps out once
//!   more, in the accent. Past the red line a tick is in `danger`. So the bands read by shape, not by colour alone.
//! - **Shift cue:** when the gearbox wants the next gear (`shift_light`), or the player drives a manual box and the revs
//!   reached `shift_up_rpm`. The gear shows it (`speed.rs`); the row flashes white once as it starts.

use super::super::parts::Parts;
use super::super::shape::{Shape, mix};
use super::super::tokens::keys;
use super::frame::{Frame, PANEL};
use super::memory::Presented;
use crate::hud::HudState;
use crate::settings::Transmission;

/// The ticks of the row, the room at both its ends, and how much of its place a tick fills.
pub const SEGMENTS: usize = 32;
const INSET: f32 = 7.0;
const TICK: f32 = 0.7;
/// The height all ticks stand on, from the panel's top, the first tick's height and what the last one adds, in panel units;
/// the growth is held back to the end of the row.
const FOOT: f32 = 22.0;
const SHORT: f32 = 4.5;
const GROWS: f32 = 10.0;
const GROWTH: f32 = 1.6;
/// Where the longer band starts without a shift point, as a share of the red line.
pub const HOT_OF_RED_LINE: f32 = 0.85;
/// How much taller the ticks past the shift point are.
pub const TALL: f32 = 1.2;
/// An unlit tick's share of its colour: an ordinary one's, and one's past the red line, which marks where it starts.
const UNLIT: f32 = 0.20;
const UNLIT_RED: f32 = 0.5;

/// The band a rev segment is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Normal,
    Hot,
    Red,
}

impl Band {
    /// The tick's height over an ordinary one's.
    pub fn height(self) -> f32 {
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

/// The height of tick `index` for `hud`, in panel units.
fn length(index: usize, hud: &HudState) -> f32 {
    let along = (index as f32 + 0.5) / SEGMENTS as f32;
    (SHORT + GROWS * along.powf(GROWTH)) * segment_band(index, hud).height()
}

/// Adds the row for the presented revs.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState, presented: &Presented) {
    let [white, hot, red] = [keys::TEXT, keys::ACCENT, keys::DANGER].map(|key| parts.colour(key, 1.0));
    let (off, off_red) = (parts.colour(keys::TEXT, UNLIT), parts.colour(keys::DANGER, UNLIT_RED));
    let pitch = (PANEL.0 - 2.0 * INSET) / SEGMENTS as f32;
    let mut shape = Shape::new();
    for index in 0..SEGMENTS {
        let (on, off) = match segment_band(index, hud) {
            Band::Red => (red, off_red),
            Band::Hot => (hot, off),
            Band::Normal => (white, off),
        };
        let on = mix(on, white, presented.cue_pulse);
        let left = INSET + pitch * (index as f32 + (1.0 - TICK) / 2.0);
        let tick = frame.cell((left, FOOT - length(index, hud)), (left + pitch * TICK, FOOT));
        shape = shape.slab(tick, mix(off, on, lit(index, SEGMENTS, presented.revs)));
    }
    parts.shape(shape);
}
