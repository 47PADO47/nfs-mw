//! The round pieces the minimap and the gauge share, so the two corners read as one family: a soft shade that fades out
//! round them instead of a plate, and a ring of the same size with arcs that fill along it. Nothing here leans.
//!
//! Angles are clockwise from straight up, in degrees: 0 is the top, 90 the right, -90 the left.

use blackbox_ui::{LineCap, LineJoin, Polyline};
use glam::Vec2;

use super::art;
use super::parts::Parts;
use super::shape::{Rgba, Shape};
use super::tokens::keys;

/// From the middle to the outer edge of the ring, at scale 1.
pub const RADIUS: f32 = 58.0;
/// The ring's thickness, and the radius of its middle.
pub const RING: f32 = 3.4;
pub const RING_AT: f32 = RADIUS - RING / 2.0;
/// The radius of the face inside the ring.
pub const FACE: f32 = RADIUS - RING - 1.4;
/// How far the shade reaches over the ring's edge, and how dark it is.
const SHADE_REACH: f32 = 1.27;
const SHADE: f32 = 0.68;
/// The share of the white an unfilled arc has.
pub const TRACK: f32 = 0.2;
/// The longest straight piece of an arc, degrees.
const STEP: f32 = 4.0;

/// The way `degrees` points on the canvas, one unit long.
pub fn way(degrees: f32) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Vec2::new(sin, -cos)
}

/// The shade behind a dial round `centre`, `unit` canvas units to one of its own, at depth `z`: dark in the middle and
/// gone just past the ring. A solid disc with high contrast.
pub fn shade(parts: &mut Parts<'_>, centre: Vec2, unit: f32, z: f32) {
    let (key, reach, share) = match parts.high_contrast() {
        true => (art::DISC, RADIUS + 2.0, 1.0),
        false => (art::SHADE, SHADE_REACH * RADIUS, SHADE),
    };
    let ink = parts.colour(keys::INK, share);
    let side = 2.0 * reach * unit;
    let rect = blackbox_ui::Rect::new(centre.x, centre.y, side, side);
    parts.shape(Shape::new().upright().at_depth(z).texture(key, rect, ink));
}

/// The arc `radius` round `centre` between the angles `from` and `to`, `width` wide in `colour` at depth `z`; `None`
/// for one with no length.
pub fn arc(
    centre: Vec2,
    radius: f32,
    (from, to): (f32, f32),
    width: f32,
    (colour, z): (Rgba, f32),
) -> Option<Polyline> {
    let sweep = to - from;
    if !sweep.is_finite() || sweep.abs() < 0.05 || colour[3] == 0 {
        return None;
    }
    let pieces = (sweep.abs() / STEP).ceil().max(1.0) as usize;
    let points = (0..=pieces).map(|i| centre + way(from + sweep * i as f32 / pieces as f32) * radius).collect();
    let line = Polyline::new(points, width / art::LINE_BODY, colour)
        .with_join(LineJoin::Mitre { limit: 2.0 })
        .with_cap(LineCap::Butt)
        .with_texture(art::LINE)
        .with_z(z);
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_angles_run_clockwise_from_the_top() {
        for (degrees, expected) in [(0.0, Vec2::NEG_Y), (90.0, Vec2::X), (180.0, Vec2::Y), (-90.0, Vec2::NEG_X)] {
            assert!((way(degrees) - expected).length() < 1e-5, "{degrees}");
        }
    }

    #[test]
    fn an_arc_with_no_length_or_no_colour_is_none() {
        let arc = |ends, alpha| arc(Vec2::ZERO, 50.0, ends, 3.0, ([255, 255, 255, alpha], 0.0));
        assert!(arc((-90.0, 90.0), 255).is_some() && arc((90.0, -90.0), 255).is_some(), "either way round");
        assert!(arc((20.0, 20.0), 255).is_none() && arc((0.0, 90.0), 0).is_none());
        assert!(arc((0.0, f32::NAN), 255).is_none());
    }
}
