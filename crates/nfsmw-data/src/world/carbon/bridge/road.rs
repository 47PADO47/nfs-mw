//! A road made here: the line it follows, how wide it is, and what stands along it.

use std::ops::Range;

use super::line::{Line, Station, between};
use super::surface::Surface;

/// A span is a model and a collision instance; it is cut into steps of a straight line.
const SPAN: f32 = 60.0;
const STEP: f32 = 5.0;
/// How long the sloping end of a parapet is, and the part of its height it begins with.
const TAPER: f32 = 4.0;
const LOWEST: f32 = 0.18;

/// A parapet along one side of a road.
pub struct Wall {
    pub range: Range<f32>,
    /// Whether it slopes down where it begins and where it ends. It does not where it meets another wall or a cliff.
    pub sloped: [bool; 2],
}

/// All ranges are metres along the line.
pub struct Road {
    /// Part of the names of its models.
    pub name: &'static str,
    pub line: Line,
    /// Places along it, and how far it is there from its middle to the foot of the parapet.
    pub halves: Vec<[f32; 2]>,
    /// What it is paved with, in order, each from its place on.
    pub surfaces: Vec<(f32, &'static Surface)>,
    /// Places along it, and its light there as a part of a road's by day: the canyon road is darker at the foot of its cliff.
    pub light: Vec<[f32; 2]>,
    /// What stands along the left and the right side.
    pub walls: [Wall; 2],
    /// Where the steel rail of the road it leaves goes on along the right side.
    pub rail: Range<f32>,
    /// Where a cliff stands along the right side that a car would drive through: Carbon left it without anything to touch.
    pub rock: Range<f32>,
    /// Where it stands free, on piers.
    pub raised: Range<f32>,
    pub tunnel: Range<f32>,
    /// The tops of the walls that hold the hill back on the left and the right: places along the line, and the height there.
    pub cutting: [&'static [[f32; 2]]; 2],
}

impl Road {
    pub fn half_width(&self, along: f32) -> f32 {
        between(&self.halves, along).unwrap_or(0.0)
    }

    /// The narrowest and the widest it is to one side.
    pub fn half_widths(&self) -> [f32; 2] {
        let fold = |start: f32, pick: fn(f32, f32) -> f32| self.halves.iter().map(|h| h[1]).fold(start, pick);
        [fold(f32::INFINITY, f32::min), fold(0.0, f32::max)]
    }

    /// `color` in the light there is `along`.
    pub fn lit(&self, along: f32, [b, g, r, a]: [u8; 4]) -> [u8; 4] {
        let light = between(&self.light, along).unwrap_or(1.0);
        let [b, g, r] = [b, g, r].map(|v| (f32::from(v) * light).round() as u8);
        [b, g, r, a]
    }

    /// What it is paved with `along`.
    pub fn surface(&self, along: f32) -> &'static Surface {
        let next = self.surfaces.partition_point(|(from, _)| *from <= along);
        self.surfaces[next.max(1) - 1].1
    }

    /// The spans with the places their steps begin and end at. A step ends wherever something along the road does, or
    /// its light changes.
    pub fn spans(&self) -> impl Iterator<Item = (usize, Vec<Station>)> {
        let places = self.places();
        let count = (self.line.length / SPAN).round().max(1.0) as usize;
        let last = places.len() - 1;
        (0..count).map(move |span| {
            let steps = span * last / count..=(span + 1) * last / count;
            (span, places[steps].iter().map(|&along| self.line.at(along)).collect())
        })
    }

    /// The ends of all steps, in order.
    fn places(&self) -> Vec<f32> {
        let length = self.line.length;
        let ends = |range: &Range<f32>| if range.is_empty() { Vec::new() } else { vec![range.start, range.end] };
        let mut marks: Vec<f32> =
            [&self.tunnel, &self.raised, &self.rail, &self.rock].into_iter().flat_map(ends).collect();
        for Wall { range, sloped } in &self.walls {
            marks.extend(ends(range));
            marks.extend(sloped[0].then_some(range.start + TAPER));
            marks.extend(sloped[1].then_some(range.end - TAPER));
        }
        marks.extend(self.surfaces.iter().map(|surface| surface.0));
        marks.extend(self.light.iter().map(|light| light[0]));
        marks.retain(|mark| (STEP / 4.0..length - STEP / 4.0).contains(mark));
        marks.extend([0.0, length]);
        marks.sort_by(f32::total_cmp);
        marks.dedup_by(|b, a| *b - *a < 0.01);
        let mut all = Vec::new();
        for pair in marks.windows(2) {
            let parts = ((pair[1] - pair[0]) / STEP).ceil().max(1.0);
            all.extend((0..parts as usize).map(|i| pair[0] + (pair[1] - pair[0]) * i as f32 / parts));
        }
        all.push(length);
        all
    }

    /// Whether anything a car cannot pass stands on the left (0) or the right (1) side at `along`: a parapet, the rail, a
    /// cliff or the wall of the tunnel.
    pub fn is_walled(&self, side: usize, along: f32) -> bool {
        self.walls[side].range.contains(&along)
            || self.tunnel.contains(&along)
            || side == 1 && [&self.rail, &self.rock].into_iter().any(|range| range.contains(&along))
    }

    /// The part of its height the parapet of a side has `along`.
    pub fn parapet(&self, side: usize, along: f32) -> f32 {
        let Wall { range, sloped } = &self.walls[side];
        let from = |distance: f32, slopes: bool| if slopes { distance / TAPER } else { 1.0 };
        let part = from(along - range.start, sloped[0]).min(from(range.end - along, sloped[1]));
        LOWEST + (1.0 - LOWEST) * part.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::super::roads;
    use super::*;

    #[test]
    fn neighbouring_spans_meet() {
        for road in roads() {
            let ends: Vec<_> = road.spans().map(|(_, s)| (s[0].along, s[s.len() - 1].along)).collect();
            assert!(ends.windows(2).all(|w| w[0].1 == w[1].0));
            assert!(ends[0].0 == 0.0 && ends[ends.len() - 1].1 == road.line.length);
            assert!(road.spans().all(|(_, s)| s.windows(2).all(|w| w[1].along - w[0].along <= STEP + 0.01)));
        }
    }

    #[test]
    fn a_step_ends_where_a_wall_the_tunnel_or_a_surface_does() {
        for road in roads() {
            let ends_at = |along: f32| road.spans().any(|(_, s)| s.iter().any(|s| s.along == along));
            let walls = road.walls.iter().flat_map(|wall| [wall.range.start, wall.range.end]);
            let tunnel = [road.tunnel.start, road.tunnel.end].into_iter().filter(|_| !road.tunnel.is_empty());
            assert!(walls.chain(tunnel).chain(road.surfaces.iter().map(|s| s.0)).all(ends_at), "{}", road.name);
        }
    }

    #[test]
    fn a_parapet_slopes_only_where_it_is_said_to() {
        for road in roads() {
            for (side, wall) in road.walls.iter().enumerate() {
                let ends = [wall.range.start, wall.range.end].map(|along| road.parapet(side, along));
                assert_eq!(ends, wall.sloped.map(|slopes| if slopes { LOWEST } else { 1.0 }));
                assert_eq!(road.parapet(side, (wall.range.start + wall.range.end) / 2.0), 1.0);
            }
        }
    }
}
