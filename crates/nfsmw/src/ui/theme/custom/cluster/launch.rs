//! The perfect start on the rev row: where the revs have to be as the race starts, shown from the moment the car stands on
//! the line until it leaves (`HudTelemetry::launch_band`).
//!
//! - **The zone** is an arc behind the ticks. Its ends are the real ones of the band, not those of whole ticks, and each has a
//!   bright line.
//! - **The needle** is a thin line at the revs themselves, over the ticks.
//! - **Inside** (`HudState::perfect_launch_range`) the zone turns from a faint tint to a solid, thicker band that shines, with
//!   its ticks dark on it. So it reads by its brightness and its shape, whatever the player sees of the colour.
//!
//! The drag strip's shift window stays off the row until the car has left the line (`revs.rs`).

use blackbox_ui::DEFAULT_Z;
use blackbox_vehicle::drivetrain::DragShift;

use super::super::dial::{arc, way};
use super::super::drag::verdict_key;
use super::super::parts::Parts;
use super::super::shape::Shape;
use super::super::tokens::keys;
use super::frame::Frame;
use super::revs::{angle, rev_fraction};
use crate::hud::HudState;

/// The zone from its inner to its outer edge in dial units, waiting and with the revs in it, and its share of the colour
/// while it waits.
const WAITING: (f32, f32) = (41.5, 52.5);
const INSIDE: (f32, f32) = (39.0, 54.0);
const TINT: f32 = 0.34;
/// The line at each end of the zone, in dial units.
const EDGE: f32 = 1.3;
/// How wide the light round the solid zone is over the zone itself, and its share.
const GLOW: f32 = 9.0;
const GLOW_SHARE: f32 = 0.28;
/// The needle: from and to, its width, and what its dark edge adds.
const NEEDLE: (f32, f32) = (36.5, 54.5);
const NEEDLE_WIDTH: f32 = 1.7;
const NEEDLE_EDGE: f32 = 1.6;

/// The zone's two ends for `hud`, degrees clockwise from the top; `None` unless the car waits on the line.
pub fn zone(hud: &HudState) -> Option<(f32, f32)> {
    let (from, to) = hud.telemetry.launch_band?;
    let place = |rpm: f32| angle((rpm / hud.max_rpm).clamp(0.0, 1.0));
    (hud.max_rpm > 0.0 && to > from).then(|| (place(from), place(to)))
}

/// Whether the tick at `at` degrees lies on the solid zone, where it is dark.
pub fn covers(hud: &HudState, at: f32) -> bool {
    hud.perfect_launch_range && zone(hud).is_some_and(|(from, to)| (from..=to).contains(&at))
}

/// Adds the zone, under the ticks.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState) {
    let Some(ends) = zone(hud) else { return };
    let key = verdict_key(DragShift::Perfect);
    let ((inner, outer), share) = match hud.perfect_launch_range {
        true => (INSIDE, 1.0),
        false => (WAITING, TINT),
    };
    let (middle, thick) = ((inner + outer) / 2.0, outer - inner);
    let u = frame.unit();
    let mut band = |ends, thick: f32, share| {
        let colour = parts.colour(key, share);
        if let Some(line) = arc(frame.centre(), middle * u, ends, thick * u, (colour, DEFAULT_Z)) {
            parts.push(line);
        }
    };
    if hud.perfect_launch_range {
        band(ends, thick + GLOW, GLOW_SHARE);
    }
    band(ends, thick, share);
    // Each line lies inside the zone, its outer side on the band's real end.
    let half = (EDGE / 2.0 / middle).to_degrees();
    let colour = parts.colour(key, 1.0);
    let lines = [ends.0 + half, ends.1 - half].into_iter().fold(Shape::new().upright(), |shape, at| {
        shape.tile(frame.at(at, middle), way(at) * thick * u, EDGE * u, colour)
    });
    parts.shape(lines);
}

/// Adds the needle, over the ticks.
pub fn needle(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState) {
    if zone(hud).is_none() {
        return;
    }
    let at = angle(rev_fraction(hud));
    let u = frame.unit();
    let (middle, long) = ((NEEDLE.0 + NEEDLE.1) / 2.0, NEEDLE.1 - NEEDLE.0);
    let (ink, white) = (parts.colour(keys::INK, 0.85), parts.colour(keys::TEXT, 1.0));
    let middle = frame.at(at, middle);
    let line = Shape::new()
        .upright()
        .tile(middle, way(at) * (long + NEEDLE_EDGE) * u, (NEEDLE_WIDTH + NEEDLE_EDGE) * u, ink)
        .tile(middle, way(at) * long * u, NEEDLE_WIDTH * u, white);
    parts.shape(line);
}
