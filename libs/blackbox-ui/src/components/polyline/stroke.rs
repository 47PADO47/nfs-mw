//! The walk that turns one polyline into nodes. It reads the points once, looking one point ahead so each segment knows
//! the joint at its end before it is drawn: a mitre there runs the segment on, a bevel adds one rectangle after it.
//!
//! Every node is an image of the line's texture (0 unless it has one, which the presenter fills with its solid white) in
//! the line's colour. A piece in the fade band runs from the opacity at its start to the opacity at its end (its corner
//! colours, which the presenter multiplies into the line's), so the fade has no steps.

use glam::{Mat4, Vec2};

use super::clip::{Clip, positive};
use super::geometry::{Joint, distinct, joint, pieces, quad};
use super::{LineCap, Polyline};
use crate::components::{FULL_UV, UNROTATED, node_at};
use crate::draw::DrawList;
use crate::tree::NodeKind;

/// How many pieces a fade band is cut into across its width. Each is shaded along its length, so a few follow the curve
/// of a round region's edge.
const BAND_STEPS: f32 = 3.0;

/// A polyline's clip, worked out once per line: the region, the part of it at full opacity, and the fade band.
struct Region {
    clip: Clip,
    /// The region less the band, or `None` when the band covers all of it. Unused without a band.
    inner: Option<Clip>,
    /// The band width; 0 for a hard edge or no clip.
    band: f32,
}

impl Region {
    fn new(clip: Clip, band: f32) -> Self {
        if !positive(band) || clip == Clip::None {
            return Self { clip, inner: None, band: 0.0 };
        }
        Self { clip, inner: clip.inset(band), band }
    }

    /// The longest band piece of a segment `length` units long, as a fraction of it; `None` without a band.
    fn step(&self, length: f32) -> Option<f32> {
        positive(self.band).then_some(self.band / BAND_STEPS / length)
    }

    /// The opacity at `p`.
    fn fade_at(&self, p: Vec2) -> f32 {
        self.clip.fade(p, self.band)
    }
}

/// Pushes the nodes of `line` onto `out`.
pub(super) fn emit(line: &Polyline, out: &mut DrawList) {
    if !positive(line.width) || line.colour[3] == 0 {
        return;
    }
    let region = Region::new(line.clip, line.fade);
    let half = line.width / 2.0;
    let cap = match line.cap {
        LineCap::Butt => 0.0,
        LineCap::Square => half,
    };
    let mut points = distinct(&line.points);
    let (Some(mut from), Some(mut to)) = (points.next(), points.next()) else { return };
    let mut start = cap;
    loop {
        let direction = (to - from).normalize();
        let next = points.next();
        let corner = next.map_or(Joint::None, |n| joint(direction, (n - to).normalize(), half, line.join));
        let end = match (next, corner) {
            (None, _) => cap,
            (Some(_), Joint::Extend(by)) => by,
            (Some(_), _) => 0.0,
        };
        segment(line, &region, (from, to), (start, end), out);
        if let Joint::Bevel { offset, along, across } = corner {
            bevel(line, &region, to, quad(to + offset, along, across, line.z), out);
        }
        let Some(after) = next else { return };
        start = match corner {
            Joint::Extend(by) => by,
            _ => 0.0,
        };
        (from, to) = (to, after);
    }
}

/// The segment from `a` to `b`, clipped, cut into pieces across the fade band, and run on by `start` before `a` and
/// `end` past `b` (a cap or a mitre) where those ends are not clipped away.
fn segment(line: &Polyline, region: &Region, (a, b): (Vec2, Vec2), (start, end): (f32, f32), out: &mut DrawList) {
    let Some(span) = region.clip.interval(a, b) else { return };
    let d = b - a;
    let length = d.length();
    let direction = d / length;
    let across = direction.perp() * line.width;
    let full = region.inner.and_then(|inner| inner.interval(a, b));
    for piece in pieces(span, full, region.step(length)) {
        let (p0, p1) = (a + d * piece.t0, a + d * piece.t1);
        let s0 = p0 - direction * extension(piece.first && span.0 <= 0.0, start);
        let s1 = p1 + direction * extension(piece.last && span.1 >= 1.0, end);
        push(out, quad((s0 + s1) / 2.0, s1 - s0, across, line.z), line, [p0, p1].map(|p| region.fade_at(p)));
    }
}

/// The bevel fill `world` of the joint at `at`, when the joint is inside the clip.
fn bevel(line: &Polyline, region: &Region, at: Vec2, world: Mat4, out: &mut DrawList) {
    if !region.clip.contains(at) {
        return;
    }
    push(out, world, line, [region.fade_at(at); 2]);
}

/// `by` where an end is run on, 0 where it is not.
fn extension(applies: bool, by: f32) -> f32 {
    if !applies {
        return 0.0;
    }
    by
}

/// `colour` with its alpha scaled by `opacity`.
fn faded([r, g, b, a]: [u8; 4], opacity: f32) -> [u8; 4] {
    [r, g, b, (f32::from(a) * opacity).round().clamp(0.0, 255.0) as u8]
}

/// Pushes one quad of `line`, running from the opacity `start` to `end` along it. Nothing when neither shows.
fn push(out: &mut DrawList, world: Mat4, line: &Polyline, [start, end]: [f32; 2]) {
    let even = (start - end).abs() < 1.0 / 255.0;
    let colour = match even {
        true => faded(line.colour, start),
        false => line.colour,
    };
    if colour[3] == 0 {
        return;
    }
    let kind =
        NodeKind::Image { texture: line.texture, uv: FULL_UV, mask: None, mask_rotation: UNROTATED, mask_uv: FULL_UV };
    let mut node = node_at(world, line.z, colour, kind);
    if !even {
        let [from, to] = [start, end].map(|opacity| faded([u8::MAX; 4], opacity));
        node.corner_colours = Some([from, to, to, from]);
    }
    out.push(node);
}
