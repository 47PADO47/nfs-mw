//! A road made here: the line it follows, how wide it is, and what stands along it.

use std::ops::Range;

use super::line::{Line, Station, between};

/// A span is a model and a collision instance; it is cut into steps of a straight line.
const SPAN: f32 = 60.0;
const STEP: f32 = 5.0;

/// All ranges are metres along the line.
pub struct Road {
    /// Part of the names of its models.
    pub name: &'static str,
    pub line: Line,
    /// Places along it, and how far it is there from its middle to the foot of the parapet.
    pub halves: Vec<[f32; 2]>,
    /// The width of a lane, that of the roads it goes on from.
    pub lane: f32,
    /// Places along it, and its light there as a part of a road's by day: the canyon road is darker at the foot of its cliff.
    pub light: Vec<[f32; 2]>,
    /// Where a wall stands along the left and the right side.
    pub walls: [Range<f32>; 2],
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

    /// The spans with the places their steps begin and end at.
    pub fn spans(&self) -> impl Iterator<Item = (usize, Vec<Station>)> {
        let count = (self.line.length / SPAN).round().max(1.0) as usize;
        let steps = (SPAN / STEP).ceil() as usize + 1;
        let step = self.line.length / (count * steps) as f32;
        let along = move |i: usize| match i == count * steps {
            true => self.line.length,
            false => i as f32 * step,
        };
        // The step nearest to a mouth of the tunnel begins there.
        let mouths = [self.tunnel.start, self.tunnel.end];
        let snapped = move |along: f32| {
            let near = |mouth: &f32| !self.tunnel.is_empty() && (along - mouth).abs() <= step / 2.0;
            mouths.into_iter().find(near).unwrap_or(along)
        };
        (0..count)
            .map(move |span| (span, (0..=steps).map(|i| self.line.at(snapped(along(span * steps + i)))).collect()))
    }

    /// Whether a wall stands on the left (0) or the right (1) side at `along`: a parapet or the wall of the tunnel.
    pub fn is_walled(&self, side: usize, along: f32) -> bool {
        self.walls[side].contains(&along) || self.tunnel.contains(&along)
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
            assert!(ends[0].0 == 0.0 && (ends[ends.len() - 1].1 - road.line.length).abs() < 1e-3);
            assert!(road.spans().all(|(_, s)| s.windows(2).all(|w| w[1].along - w[0].along <= STEP * 1.5 + 0.01)));
            let mouths = [road.tunnel.start, road.tunnel.end].into_iter().filter(|_| !road.tunnel.is_empty());
            for mouth in mouths {
                assert!(road.spans().any(|(_, s)| s.iter().any(|s| s.along == mouth)));
            }
        }
    }
}
