//! The wall under the list: the install's own picture of it with the old chalk wiped off, enlarged, with fresh grain in
//! the enlarged concrete. The picture is read from the player's game and never leaves it. [ours]

use super::chalk::noise;
use super::rows::rows;

/// The side the game's picture has; an install's larger one is wiped with wider steps.
const STOCK_SIDE: f32 = 256.0;
/// The old chalk is this much lighter than the wall round it (0 to 1), and the wall is looked up this far off, stock pixels.
const CHALK_LIGHTER: f32 = 0.035;
const REACH: f32 = 7.0;

/// A picture as colours from 0 to 1.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<[f32; 3]>,
}

impl Picture {
    pub fn from_rgba(width: usize, height: usize, rgba: &[u8]) -> Option<Self> {
        if width == 0 || height == 0 || rgba.len() < width * height * 4 {
            return None;
        }
        let rgb = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .take(width * height)
            .map(|p| [p[0], p[1], p[2]].map(|c| f32::from(c) / 255.0));
        Some(Self { width, height, rgb: rgb.collect() })
    }

    pub fn into_rgba(self) -> Vec<u8> {
        let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut rgba = vec![[255; 4]; self.rgb.len()];
        rows(&mut rgba, self.width, |y, row| {
            for (out, p) in row.iter_mut().zip(&self.rgb[y * self.width..]) {
                *out = [byte(p[0]), byte(p[1]), byte(p[2]), 255];
            }
        });
        rgba.into_flattened()
    }

    /// The picture without the writing on it: what is lighter than the middle of its surroundings becomes that middle.
    /// A little of the old chalk stays, as on a wall that has been wiped.
    pub fn wiped(&self) -> Self {
        let reach = (REACH * self.width as f32 / STOCK_SIDE).round().max(2.0) as isize;
        let step = (reach / 5).max(1);
        let mut rgb = vec![[0.0; 3]; self.rgb.len()];
        rows(&mut rgb, self.width, |y, row| {
            let mut near: Vec<(f32, [f32; 3])> = Vec::new();
            for (x, out) in row.iter_mut().enumerate() {
                let (x, y) = (x as isize, y as isize);
                near.clear();
                for dy in (-reach..=reach).step_by(step as usize) {
                    for dx in (-reach..=reach).step_by(step as usize) {
                        let colour = self.at(x + dx, y + dy);
                        near.push((light(colour), colour));
                    }
                }
                // Under the middle, because the writing itself is among the lighter half.
                let rank = near.len() * 2 / 5;
                let (_, (middle, wall), _) = near.select_nth_unstable_by(rank, |a, b| a.0.total_cmp(&b.0));
                let here = self.at(x, y);
                let over = light(here) - *middle;
                let old = ((over - CHALK_LIGHTER) / CHALK_LIGHTER).clamp(0.0, 1.0) * 0.96;
                *out = std::array::from_fn(|n| here[n] + (wall[n] - here[n]) * old);
            }
        });
        Self { width: self.width, height: self.height, rgb }
    }

    /// The picture at another size, smooth between its pixels, with a concrete's fine grain and pores on top.
    pub fn enlarged(&self, width: usize, height: usize) -> Self {
        let (sx, sy) = (self.width as f32 / width as f32, self.height as f32 / height as f32);
        let mut rgb = vec![[0.0; 3]; width * height];
        rows(&mut rgb, width, |y, row| {
            for (x, out) in row.iter_mut().enumerate() {
                let base = self.smooth((x as f32 + 0.5) * sx - 0.5, (y as f32 + 0.5) * sy - 0.5);
                let (fx, fy) = (x as f32, y as f32);
                let grain = noise(fx / 1.6, fy / 1.6, 11) * 0.5
                    + noise(fx / 5.0, fy / 5.0, 12) * 0.3
                    + noise(fx / 19.0, fy / 19.0, 13) * 0.2;
                let shade = 0.84 + 0.32 * grain;
                *out = base.map(|c| c * shade);
            }
        });
        pores(&mut rgb, width, height);
        Self { width, height, rgb }
    }

    /// The wall darkened where `share` of it is written on, as dust and hands leave it: the chalk stands out, and the
    /// edges still meet the walls beside it.
    pub fn slated(mut self, share: f32) -> Self {
        let edge = |at: usize, end: usize| {
            let near = (at.min(end - 1 - at) as f32 / (0.16 * end as f32)).min(1.0);
            near * near * (3.0 - 2.0 * near)
        };
        let (width, height) = (self.width, self.height);
        rows(&mut self.rgb, width, |y, row| {
            for (x, pixel) in row.iter_mut().enumerate() {
                let uneven = 0.75 + 0.5 * noise(x as f32 / 210.0, y as f32 / 170.0, 31);
                let shade = 1.0 - share * (edge(x, width) * edge(y, height) * uneven).min(1.0);
                *pixel = pixel.map(|c| c * shade);
            }
        });
        self
    }

    fn at(&self, x: isize, y: isize) -> [f32; 3] {
        let clamp = |v: isize, end: usize| v.clamp(0, end as isize - 1) as usize;
        self.rgb[clamp(y, self.height) * self.width + clamp(x, self.width)]
    }

    /// The colour between the pixels, by a cubic of the four nearest each way.
    fn smooth(&self, x: f32, y: f32) -> [f32; 3] {
        let (cx, cy) = (x.floor(), y.floor());
        let (wx, wy) = (weights(x - cx), weights(y - cy));
        let mut out = [0.0; 3];
        for (j, wy) in wy.iter().enumerate() {
            for (i, wx) in wx.iter().enumerate() {
                let colour = self.at(cx as isize + i as isize - 1, cy as isize + j as isize - 1);
                for (o, c) in out.iter_mut().zip(colour) {
                    *o += c * wx * wy;
                }
            }
        }
        out
    }
}

/// The wall's pores: small round holes of all sizes, most of them tiny.
fn pores(rgb: &mut [[f32; 3]], width: usize, height: usize) {
    const CELL: f32 = 26.0;
    for (cy, cx) in (0..height / 26 + 1).flat_map(|y| (0..width / 26 + 1).map(move |x| (y as f32, x as f32))) {
        // The noise at whole places is the cell's own number.
        let own = |seed: u32| noise(cx, cy, seed);
        let (half, flat, deep) = (0.7 + 5.5 * own(21).powi(6), 0.8 + 0.5 * own(24), 0.14 + 0.26 * own(25));
        let (px, py, reach) = ((cx + own(22)) * CELL, (cy + own(23)) * CELL, 1.7 * half);
        let span =
            |centre: f32, end: usize| (centre - reach).max(0.0) as usize..((centre + reach).ceil() as usize).min(end);
        for (y, x) in span(py, height).flat_map(|y| span(px, width).map(move |x| (y, x))) {
            let off = (x as f32 - px).hypot((y as f32 - py) * flat) / half;
            let shade = 1.0 - deep * (1.3 - off).clamp(0.0, 1.0);
            rgb[y * width + x] = rgb[y * width + x].map(|c| c * shade);
        }
    }
}

/// The B-spline's weights of the four pixels round a place `t` past the second.
fn weights(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        (1.0 - 3.0 * t + 3.0 * t2 - t3) / 6.0,
        (4.0 - 6.0 * t2 + 3.0 * t3) / 6.0,
        (1.0 + 3.0 * t + 3.0 * t2 - 3.0 * t3) / 6.0,
        t3 / 6.0,
    ]
}

fn light(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}
