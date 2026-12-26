//! The places of the indicators of a traffic car that states none: an amber lens in the art beside a head or tail lamp, or
//! else the red of the tail lamp itself, which signals on many cars. A front without an amber lens gets nothing.

use glam::{Vec2, Vec3};
use nfsmw_data::car::CarModel;
use nfsmw_data::car::indicators::{Colour, End, Paint, Place, Shape};

use super::super::{Kind, Lamp};
use super::lens::{Art, passes, triangles};

/// How far from the marker of the lamp a lens may be, metres: along the car, across it and up.
const SEARCH: Vec3 = Vec3::new(0.70, 0.55, 0.42);
/// The smallest coloured area that is a lens (m²), and the largest extent (m): a yellow car body is not one.
const LEAST_AREA: f32 = 0.0020;
const MOST_EXTENT: f32 = 0.45;
/// Triangles are sampled at points about this far apart, at most this many along an edge.
const SAMPLE: f32 = 0.02;
const MOST_SAMPLES: usize = 12;
/// Added to the extent of the samples to take in the whole lens, metres.
const MARGIN: f32 = 0.02;
/// Two lenses nearer than this are one, found from two lamp markers.
const SAME: f32 = 0.08;

#[derive(Clone, Copy)]
struct Patch {
    area: f32,
    low: Vec3,
    high: Vec3,
}

impl Patch {
    const EMPTY: Self = Self { area: 0.0, low: Vec3::INFINITY, high: Vec3::NEG_INFINITY };

    fn add(&mut self, at: Vec3, area: f32) {
        self.area += area;
        self.low = self.low.min(at);
        self.high = self.high.max(at);
    }

    /// The middle and the size of the patch when it can be a lens.
    fn lens(&self) -> Option<(Vec3, Vec3)> {
        let span = self.high - self.low;
        let is_lens = self.area >= LEAST_AREA && span.max_element() <= MOST_EXTENT;
        is_lens.then_some(((self.low + self.high) * 0.5, span + MARGIN))
    }
}

pub(super) fn places(model: &CarModel, lamps: &[Lamp], art: &mut Art) -> Vec<Place> {
    let hosts: Vec<&Lamp> =
        lamps.iter().filter(|l| matches!(l.kind, Kind::Head | Kind::Tail) && l.at.y.abs() > 0.2).collect();
    let mut found: Vec<Place> = Vec::new();
    for (host, [amber, red]) in hosts.iter().zip(patches(model, &hosts, art)) {
        let rear = host.kind == Kind::Tail;
        let (patch, colour, paint) = match (amber.lens(), red.lens()) {
            (Some(patch), _) => (patch, Colour::Amber, Paint::Amber),
            (None, Some(patch)) if rear => (patch, Colour::Red, Paint::Red),
            _ => continue,
        };
        let (at, size) = patch;
        let left = host.at.y > 0.0;
        if found.iter().any(|other| other.left == left && Vec3::from_array(other.at).distance(at) < SAME) {
            continue;
        }
        let end = if rear { End::Rear } else { End::Front };
        found.push(Place { left, end, at: at.to_array(), size: size.to_array(), colour, paint, shape: Shape::Box });
    }
    found
}

/// The amber and the red patch beside each host, on the host's side of the car.
fn patches(model: &CarModel, hosts: &[&Lamp], art: &mut Art) -> Vec<[Patch; 2]> {
    let mut patches = vec![[Patch::EMPTY; 2]; hosts.len()];
    triangles(model, |corners, uv, texture| {
        let Some(texture) = texture else { return };
        if !hosts.iter().any(|host| near(host, corners)) {
            return;
        }
        samples(corners, uv, |at, uv, area| {
            let Some(colour) = art.colour(texture, uv) else { return };
            let kind = match (passes(Paint::Amber, &colour), passes(Paint::Red, &colour)) {
                (true, _) => 0,
                (_, true) => 1,
                _ => return,
            };
            for (host, patches) in hosts.iter().zip(&mut patches) {
                if at.y * host.at.y > 0.0 && ((at - host.at).abs() / SEARCH).length_squared() < 1.0 {
                    patches[kind].add(at, area);
                }
            }
        });
    });
    patches
}

/// Whether the box round a triangle comes within reach of the lamp.
fn near(host: &Lamp, corners: [Vec3; 3]) -> bool {
    let [a, b, c] = corners;
    let (low, high) = (a.min(b).min(c), a.max(b).max(c));
    (low - SEARCH).cmple(host.at).all() && (high + SEARCH).cmpge(host.at).all()
}

/// Visits points spread over a triangle, each with its texture coordinate and its share of the area.
fn samples(corners: [Vec3; 3], uv: [Vec2; 3], mut visit: impl FnMut(Vec3, Vec2, f32)) {
    let [a, b, c] = corners;
    let area = (b - a).cross(c - a).length() * 0.5;
    if !area.is_finite() || area <= 0.0 {
        return;
    }
    let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
    let steps = ((longest / SAMPLE).ceil() as usize).clamp(1, MOST_SAMPLES);
    let share = area / (steps * (steps + 1) / 2) as f32;
    for i in 0..steps {
        for j in 0..steps - i {
            let (u, v) = ((i as f32 + 1.0 / 3.0) / steps as f32, (j as f32 + 1.0 / 3.0) / steps as f32);
            let w = 1.0 - u - v;
            visit(a * w + b * u + c * v, uv[0] * w + uv[1] * u + uv[2] * v, share);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_samples_cover_the_area_of_a_triangle() {
        let mut total = 0.0;
        let corners = [Vec3::ZERO, Vec3::new(0.2, 0.0, 0.0), Vec3::new(0.0, 0.1, 0.0)];
        samples(corners, [Vec2::ZERO; 3], |at, _, area| {
            assert!(at.min_element() >= 0.0);
            total += area;
        });
        assert!((total - 0.01).abs() < 1e-5, "{total}");
    }

    #[test]
    fn a_patch_as_large_as_a_body_panel_is_not_a_lens() {
        let mut patch = Patch::EMPTY;
        patch.add(Vec3::new(2.0, 0.7, 0.6), 0.002);
        patch.add(Vec3::new(2.0, 0.8, 0.6), 0.002);
        assert!(patch.lens().is_some_and(|(at, _)| (at.y - 0.75).abs() < 1e-5));
        patch.add(Vec3::new(1.4, 0.8, 0.6), 0.01);
        assert_eq!(patch.lens(), None);
    }
}
