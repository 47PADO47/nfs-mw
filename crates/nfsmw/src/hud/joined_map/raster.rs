//! The roads of the network drawn into a picture: how much of each pixel is a road.

use std::ops::Range;

use blackbox_minimap::Calibration;

use crate::hud::{MapRoads, RoadClass};

/// A road's width on the picture, metres, by class.
pub const MAIN_M: f32 = 34.0;
const SIDE_M: f32 = 24.0;
const PATH_M: f32 = 12.0;
/// The least half width of a road, pixels, so a far zoom keeps the road a line.
const MIN_HALF_PX: f32 = 0.6;
/// The longest gap between the end of a road and the one it runs into that is closed, metres: the network ends a road at
/// the edge of the junction.
const GAP_M: f32 = 45.0;

fn width_of(class: RoadClass) -> f32 {
    match class {
        RoadClass::Main => MAIN_M,
        RoadClass::Side => SIDE_M,
        RoadClass::Path => PATH_M,
    }
}

/// How much of each pixel is a road, 0 to 1: some rows of a square picture and a margin round them.
pub struct Cover {
    /// Metres per pixel.
    pub metres: f32,
    pub across: u32,
    pub down: u32,
    /// The west and the north edge, with the margin.
    corner: [f32; 2],
    pub shown: Vec<f32>,
}

impl Cover {
    /// The rows `rows`, from the top, of the picture of the world square `area` that is `pixels` a side, with `margin` more
    /// pixels on each side.
    pub fn new(area: Calibration, pixels: u32, rows: Range<u32>, margin: u32) -> Self {
        let metres = area.width / pixels as f32;
        let (across, down) = (pixels + margin * 2, rows.len() as u32 + margin * 2);
        let west = area.origin[0] - margin as f32 * metres;
        let north = area.origin[1] + area.width - (rows.start as f32 - margin as f32) * metres;
        Self { metres, across, down, corner: [west, north], shown: vec![0.0; (across * down) as usize] }
    }

    /// A world point in pixels from the top left.
    fn to_pixel(&self, p: [f32; 2]) -> [f32; 2] {
        [(p[0] - self.corner[0]) / self.metres, (self.corner[1] - p[1]) / self.metres]
    }

    /// The world point at the middle of pixel (`x`, `y`).
    pub fn to_world(&self, x: u32, y: u32) -> [f32; 2] {
        [self.corner[0] + (x as f32 + 0.5) * self.metres, self.corner[1] - (y as f32 + 0.5) * self.metres]
    }

    /// Draws the roads with ids `ids`, each up to the one it runs into.
    pub fn draw(&mut self, roads: &MapRoads, ids: &[u32]) {
        for [from, to] in ids.iter().flat_map(|&id| gaps(roads, id)) {
            self.stroke(from, to, SIDE_M);
        }
        for road in ids.iter().filter_map(|&id| roads.roads().get(id as usize)) {
            for piece in road.points.windows(2) {
                self.stroke(piece[0], piece[1], width_of(road.class));
            }
        }
    }

    /// One piece of road, `width` metres wide, with a pixel of soft edge.
    fn stroke(&mut self, from: [f32; 2], to: [f32; 2], width: f32) {
        let (a, b) = (self.to_pixel(from), self.to_pixel(to));
        let half = (width / 2.0 / self.metres).max(MIN_HALF_PX);
        let reach = half + 1.0;
        let size = [self.across as f32, self.down as f32];
        let low = [a[0].min(b[0]) - reach, a[1].min(b[1]) - reach];
        let high = [a[0].max(b[0]) + reach, a[1].max(b[1]) + reach];
        if high[0] < 0.0 || high[1] < 0.0 || low[0] > size[0] || low[1] > size[1] {
            return;
        }
        let (x0, y0) = (low[0].max(0.0) as u32, low[1].max(0.0) as u32);
        let (x1, y1) = (high[0].min(size[0] - 1.0) as u32, high[1].min(size[1] - 1.0) as u32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let cover = (half + 0.5 - distance([x as f32 + 0.5, y as f32 + 0.5], a, b)).clamp(0.0, 1.0);
                let shown = &mut self.shown[(y * self.across + x) as usize];
                *shown = shown.max(cover);
            }
        }
    }

    /// The cover spread softly over `metres` round each pixel.
    pub fn spread(&self, metres: f32) -> Vec<f32> {
        let sigma = metres / self.metres;
        let reach = (sigma * 2.0).ceil() as i32;
        let weights: Vec<f32> = (-reach..=reach).map(|i| (-(i as f32 / sigma).powi(2) / 2.0).exp()).collect();
        let whole: f32 = weights.iter().sum();
        let (across, down) = (self.across as i32, self.down as i32);
        let pass = |from: &[f32], step: [i32; 2]| -> Vec<f32> {
            let at = |x: i32, y: i32| from[(y.clamp(0, down - 1) * across + x.clamp(0, across - 1)) as usize];
            let soft = |x: i32, y: i32| -> f32 {
                let near = (-reach..=reach).zip(&weights);
                near.map(|(i, weight)| at(x + step[0] * i, y + step[1] * i) * weight).sum::<f32>() / whole
            };
            (0..across * down).map(|i| soft(i % across, i / across)).collect()
        };
        pass(&pass(&self.shown, [1, 0]), [0, 1])
    }
}

/// From each end of road `id` that touches no other road to the nearest place on one, if that is near.
fn gaps(roads: &MapRoads, id: u32) -> Vec<[[f32; 2]; 2]> {
    let Some(road) = roads.roads().get(id as usize).filter(|road| road.class != RoadClass::Path) else {
        return Vec::new();
    };
    let ends = [road.points.first(), road.points.last()];
    ends.into_iter().flatten().filter_map(|&end| Some([end, nearest(roads, id, end)?])).collect()
}

/// The place nearest to `end` on another road than `id`, within [`GAP_M`]; none when a road is right there.
fn nearest(roads: &MapRoads, id: u32, end: [f32; 2]) -> Option<[f32; 2]> {
    let others = roads.near(end, GAP_M).into_iter().filter(|&other| other != id);
    let pieces = others.filter_map(|other| roads.roads().get(other as usize)).filter(|r| r.class != RoadClass::Path);
    let (gap, place) = pieces
        .flat_map(|road| road.points.windows(2))
        .map(|piece| {
            let place = closest(end, piece[0], piece[1]);
            ((end[0] - place[0]).hypot(end[1] - place[1]), place)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    (1.0..GAP_M).contains(&gap).then_some(place)
}

/// The distance from `p` to the piece from `a` to `b`.
fn distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let place = closest(p, a, b);
    (p[0] - place[0]).hypot(p[1] - place[1])
}

/// The place on the piece from `a` to `b` that is nearest to `p`.
fn closest(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = match length > 0.0 {
        true => (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0),
        false => 0.0,
    };
    [a[0] + t * dx, a[1] + t * dy]
}

#[cfg(test)]
#[path = "raster_tests.rs"]
mod tests;
