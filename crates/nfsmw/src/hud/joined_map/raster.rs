//! The roads of the network painted into a picture, in the look of the game's own maps: its ground colour, and its road
//! colours for the main and the side roads, read off the game's picture so the two look alike (`Look::of`).

use blackbox_minimap::Calibration;

use crate::hud::{MapRoads, RoadClass};

/// A road's width on the picture, metres, by class.
pub const MAIN_M: f32 = 34.0;
pub const SIDE_M: f32 = 24.0;
pub const PATH_M: f32 = 12.0;
/// The least half width of a painted road, pixels, so a far zoom keeps the road a line.
const MIN_HALF_PX: f32 = 0.6;
/// A pixel this much brighter than the ground is a road's, when its colours differ by no more than this: the game's
/// roads are grey, and its lakes and rivers blue.
const ROAD_STEP: f32 = 24.0;
const GREY: u8 = 24;
/// The longest gap between the end of a road and the one it runs into that is closed, metres: the network ends a road at
/// the edge of the junction.
const GAP_M: f32 = 45.0;

/// The colours of a picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub ground: [u8; 4],
    pub main: [u8; 4],
    pub side: [u8; 4],
    pub path: [u8; 4],
}

impl Default for Look {
    fn default() -> Self {
        Self { ground: [0, 0, 0, 255], main: [150, 150, 150, 255], side: [100, 100, 100, 255], path: [60, 60, 60, 255] }
    }
}

fn is_grey(p: &[u8; 4]) -> bool {
    let [r, g, b, _] = *p;
    r.max(g).max(b) - r.min(g).min(b) <= GREY
}

/// The least brightness of a pixel that shows on an additive picture.
const SHOWN: f32 = 8.0;

fn luminance(p: &[u8; 4]) -> f32 {
    0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])
}

impl Look {
    /// The look of the pictures given (RGBA rows): the ground is their median brightness, and all roads that cars use
    /// have the median of the road pixels, as the game's do. Pictures with no road pixels keep the default roads.
    pub fn of<'a>(pictures: impl IntoIterator<Item = &'a [u8]>) -> Self {
        Self::of_pixels(pictures.into_iter().flat_map(|rgba| rgba.as_chunks::<4>().0).copied().collect())
    }

    /// As [`Look::of`], from the pixels of `rgba` that show: at least half opaque and not black. The world map's picture
    /// leaves the sea and its edges empty (clear, or black where it is drawn additively), which is not its ground.
    pub fn of_shown(rgba: &[u8]) -> Self {
        let shown: Vec<[u8; 4]> =
            rgba.as_chunks::<4>().0.iter().filter(|p| p[3] >= 128 && luminance(p) >= SHOWN).copied().collect();
        Self::of_pixels(shown)
    }

    fn of_pixels(pixels: Vec<[u8; 4]>) -> Self {
        let mut pixels: Vec<(f32, [u8; 4])> = pixels.into_iter().map(|p| (luminance(&p), p)).collect();
        if pixels.is_empty() {
            return Self::default();
        }
        pixels.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ground = pixels[pixels.len() / 2];
        let brighter = pixels[pixels.partition_point(|p| p.0 <= ground.0 + ROAD_STEP)..].iter();
        let roads: Vec<_> = brighter.filter(|(_, p)| is_grey(p)).collect();
        let mut look = Self { ground: ground.1, ..Self::default() };
        if roads.is_empty() {
            return look;
        }
        look.main = roads[roads.len() / 2].1;
        look.side = look.main;
        look.path = mix(look.ground, look.side, 0.5);
        look
    }

    fn of_class(&self, class: RoadClass) -> ([u8; 4], f32) {
        match class {
            RoadClass::Main => (self.main, MAIN_M),
            RoadClass::Side => (self.side, SIDE_M),
            RoadClass::Path => (self.path, PATH_M),
        }
    }
}

fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8)
}

/// A square RGBA picture of `pixels` a side over the world square `area`.
pub struct Canvas {
    pub area: Calibration,
    pub pixels: u32,
    pub rgba: Vec<u8>,
}

impl Canvas {
    /// The canvas filled with `ground`.
    pub fn new(area: Calibration, pixels: u32, ground: [u8; 4]) -> Self {
        Self { area, pixels, rgba: ground.repeat((pixels * pixels) as usize) }
    }

    /// Metres per pixel.
    fn metres(&self) -> f32 {
        self.area.width / self.pixels as f32
    }

    /// A world point in pixels from the top left.
    pub fn to_pixel(&self, p: [f32; 2]) -> [f32; 2] {
        let [u, v] = self.area.to_map(p);
        [u * self.pixels as f32, v * self.pixels as f32]
    }

    /// The world point at the middle of pixel (`x`, `y`).
    pub fn to_world(&self, x: u32, y: u32) -> [f32; 2] {
        let m = self.metres();
        [self.area.origin[0] + (x as f32 + 0.5) * m, self.area.origin[1] + self.area.width - (y as f32 + 0.5) * m]
    }

    /// Paints the roads with ids `ids` (all of them for `None`), side roads under main roads, wherever `open` lets a
    /// world point be painted.
    pub fn paint(&mut self, roads: &MapRoads, ids: Option<&[u32]>, look: &Look, open: &impl Fn([f32; 2]) -> bool) {
        let all: Vec<u32>;
        let ids = match ids {
            Some(ids) => ids,
            None => {
                all = (0..roads.roads().len() as u32).collect();
                &all
            }
        };
        for [from, to] in ids.iter().flat_map(|&id| gaps(roads, id)) {
            let half = (SIDE_M / 2.0 / self.metres()).max(MIN_HALF_PX);
            self.stroke(self.to_pixel(from), self.to_pixel(to), half, look.side, open);
        }
        for class in [RoadClass::Path, RoadClass::Side, RoadClass::Main] {
            let (colour, width) = look.of_class(class);
            let half = (width / 2.0 / self.metres()).max(MIN_HALF_PX);
            for road in ids.iter().filter_map(|&id| roads.roads().get(id as usize)).filter(|r| r.class == class) {
                for piece in road.points.windows(2) {
                    self.stroke(self.to_pixel(piece[0]), self.to_pixel(piece[1]), half, colour, open);
                }
            }
        }
    }

    /// One piece of road from `a` to `b` (pixels), `half` pixels to each side, with a pixel of soft edge.
    fn stroke(&mut self, a: [f32; 2], b: [f32; 2], half: f32, colour: [u8; 4], open: &impl Fn([f32; 2]) -> bool) {
        let reach = half + 1.0;
        let size = self.pixels as f32;
        let low = [a[0].min(b[0]) - reach, a[1].min(b[1]) - reach];
        let high = [a[0].max(b[0]) + reach, a[1].max(b[1]) + reach];
        if high[0] < 0.0 || high[1] < 0.0 || low[0] > size || low[1] > size {
            return;
        }
        let (x0, y0) = (low[0].max(0.0) as u32, low[1].max(0.0) as u32);
        let (x1, y1) = (high[0].min(size - 1.0) as u32, high[1].min(size - 1.0) as u32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let cover = (half + 0.5 - distance([x as f32 + 0.5, y as f32 + 0.5], a, b)).clamp(0.0, 1.0);
                if cover <= 0.0 || !open(self.to_world(x, y)) {
                    continue;
                }
                let at = ((y * self.pixels + x) * 4) as usize;
                let old = [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2], self.rgba[at + 3]];
                self.rgba[at..at + 4].copy_from_slice(&mix(old, colour, cover));
            }
        }
    }

    /// Whether every pixel is `colour`.
    pub fn is_plain(&self, colour: [u8; 4]) -> bool {
        self.rgba.as_chunks::<4>().0.iter().all(|p| *p == colour)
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
