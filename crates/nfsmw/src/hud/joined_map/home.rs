//! Rockport's own picture as a part of a larger one: its pixels where it lies, and what goes on past its edges.

use blackbox_minimap::Calibration;

use super::field::waves;
use super::layout;
use super::look::{Colour, Look, mix};

/// The land west of the picture goes on as that along its west edge does, the middle one of the land so many metres each way,
/// as far out as the shore there reaches, metres.
const ALONG: f32 = 45.0;
const LAND_WEST: f32 = 1200.0;
/// The edges between its greys wind: how long the waves of that are and how far they reach once that far from the picture.
const WINDS: [f32; 3] = [520.0, 130.0, 400.0];
/// How far the picture goes on over its north, east and south edges, as in a mirror, until it is gone, metres.
const FADE: f32 = 280.0;

/// A decoded picture: straight RGBA rows.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    fn pixel(&self, x: i32, y: i32) -> Colour {
        let x = x.clamp(0, self.width as i32 - 1) as usize;
        let y = y.clamp(0, self.height as i32 - 1) as usize;
        let at = (y * self.width as usize + x) * 4;
        [0, 1, 2].map(|i| f32::from(self.rgba[at + i]))
    }

    /// Metres a pixel is wide on a picture placed by `at`.
    pub fn grain(&self, at: &Calibration) -> f32 {
        at.width / self.width.max(1) as f32
    }

    /// The picture at picture units `at`, between its four nearest pixels. Its outermost pixels are a frame round it and not
    /// shown.
    pub fn sample(&self, [u, v]: [f32; 2]) -> Colour {
        let shown = |at: f32, size: u32| (at * size as f32 - 0.5).min(size as f32 - 3.0).max(2.0);
        let (x, y) = (shown(u, self.width), shown(v, self.height));
        let (left, top) = (x.floor(), y.floor());
        let row = |y: i32| mix(self.pixel(left as i32, y), self.pixel(left as i32 + 1, y), x - left);
        mix(row(top as i32), row(top as i32 + 1), y - top)
    }
}

/// Rockport's picture and where it lies.
pub struct Home<'a> {
    picture: &'a Picture,
    at: Calibration,
    /// The land along the west edge, a colour for each row.
    west: Vec<Colour>,
    deep: Colour,
}

impl<'a> Home<'a> {
    /// `None` for a picture with no pixels.
    pub fn new(picture: &'a Picture, at: Calibration, look: &Look) -> Option<Self> {
        if picture.width == 0 || picture.height == 0 {
            return None;
        }
        let reach = (ALONG * picture.height as f32 / at.width).ceil().max(1.0) as i32;
        let west = (0..picture.height as i32).map(|y| {
            let near = (y - reach..=y + reach).flat_map(|y| (0..=reach).map(move |x| (x, y)));
            let mut lands: Vec<Colour> = near.map(|(x, y)| look.land_in(picture.pixel(x, y))).collect();
            lands.sort_by(|a, b| a[1].total_cmp(&b[1]));
            lands[lands.len() / 2]
        });
        let west = west.collect();
        Some(Self { picture, at, west, deep: look.deep })
    }

    /// The colour at `p` when it is on the picture.
    pub fn at(&self, p: [f32; 2]) -> Option<Colour> {
        layout::covers(&self.at, p).then(|| self.picture.sample(self.at.to_map(p)))
    }

    /// The land west of the picture at `p`, as far out as that goes on.
    pub fn west_of(&self, p: [f32; 2]) -> Option<Colour> {
        let out = self.at.origin[0] - p[0];
        if out > LAND_WEST {
            return None;
        }
        let [size, by, from] = WINDS;
        let winds = waves(p, size) * by * (out / from).clamp(0.0, 1.0);
        let [_, v] = self.at.to_map([p[0], p[1] + winds]);
        let row = (v * self.west.len() as f32).clamp(0.0, self.west.len() as f32 - 1.0) as usize;
        Some(self.west[row])
    }

    /// `drawn`, the colour of a place off the picture, past its north, east and south edges: there the picture goes
    /// on as in a mirror and sinks into the sea.
    pub fn past(&self, p: [f32; 2], drawn: impl FnOnce() -> Colour) -> Colour {
        let [west, south] = self.at.origin;
        let (east, north) = (west + self.at.width, south + self.at.width);
        let out = (p[1] - north).max(south - p[1]).max(p[0] - east);
        let gone = soft(out / FADE);
        if gone >= 1.0 {
            return self.deep;
        }
        if p[0] < west {
            return mix(drawn(), self.deep, gone);
        }
        let back = |v: f32, low: f32, high: f32| v + 2.0 * ((low - v).max(0.0) - (v - high).max(0.0));
        let on = [back(p[0], west, east), back(p[1], south, north)];
        mix(self.picture.sample(self.at.to_map(on)), self.deep, gone)
    }
}

fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Calibration = Calibration { origin: [0.0, 0.0], width: 1000.0 };

    /// The left half one grey, the right half another.
    fn halves(left: u8, right: u8) -> Picture {
        let row = [[left, left, left, 255].repeat(20), [right, right, right, 255].repeat(20)].concat();
        Picture { width: 40, height: 40, rgba: row.repeat(40) }
    }

    #[test]
    fn a_picture_is_sampled_between_its_pixels() {
        let row: Vec<u8> = (0..8).flat_map(|x| [x * 10, x * 10, x * 20, 255]).collect();
        let picture = Picture { width: 8, height: 8, rgba: row.repeat(8) };
        assert_eq!(picture.sample([0.5, 0.5]), [35.0, 35.0, 70.0]);
        let ends = [0.0, 1.0].map(|u| picture.sample([u, 0.0])[0]);
        assert_eq!(ends, [20.0, 50.0], "the outermost pixels are not shown");
    }

    #[test]
    fn the_land_goes_on_west_of_the_picture() {
        let picture = halves(63, 51);
        let home = Home::new(&picture, AT, &Look::default()).unwrap();
        assert_eq!(home.at([100.0, 500.0]), Some([63.0; 3]));
        assert_eq!(home.at([-1.0, 500.0]), None);
        assert_eq!(home.west_of([-10.0, 500.0]), Some([63.0; 3]));
        assert_eq!(home.west_of([-900.0, 500.0]), Some([63.0; 3]));
        assert_eq!(home.west_of([-1300.0, 500.0]), None);
    }

    #[test]
    fn the_other_edges_sink_into_the_sea() {
        let picture = halves(63, 51);
        let home = Home::new(&picture, AT, &Look::default()).unwrap();
        assert_eq!(home.past([900.0, 1000.0], || unreachable!()), [51.0; 3]);
        assert_eq!(home.past([500.0, 1000.0], || unreachable!()), home.at([500.0, 999.9]).unwrap(), "no edge");
        assert_eq!(home.past([900.0, 1600.0], || unreachable!()), Look::default().deep);
        assert_eq!(home.past([-200.0, 500.0], || [7.0; 3]), [7.0; 3], "west of it the land is drawn");
    }
}
