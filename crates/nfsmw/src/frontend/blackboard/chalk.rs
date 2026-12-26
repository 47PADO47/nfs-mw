//! Chalk on a rough wall: strokes laid down as coverage, with the wall's grain deciding where the chalk catches. [ours]
//!
//! Every stroke runs through its points in a smooth curve. Its pressure wanders and fades at both ends, and a soft chalk
//! leaves a wide, uneven line. The coverage of all strokes is kept in one [`Layer`] per colour of chalk; [`Layer::over`]
//! turns it into chalk on the wall: broken up by the grain, with a haze of dust round it.

use super::rows::rows;

/// A repeatable source of small differences.
#[derive(Clone, Copy)]
pub struct Hand(u32);

impl Hand {
    pub fn new(seed: u32) -> Self {
        Self(scramble(seed ^ 0x5bd1_e995))
    }

    /// A number from 0 to 1.
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        (scramble(self.0) >> 8) as f32 / 16_777_216.0
    }

    /// A number from `-reach` to `reach`, more often near 0.
    pub fn sway(&mut self, reach: f32) -> f32 {
        (self.next() + self.next() - 1.0) * reach
    }
}

fn scramble(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x85eb_ca6b);
    n ^= n >> 13;
    n = n.wrapping_mul(0xc2b2_ae35);
    n ^ (n >> 16)
}

/// Smooth noise from 0 to 1 at `(x, y)`, in cells of one unit.
pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (cx, cy) = (x.floor(), y.floor());
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (smooth(x - cx), smooth(y - cy));
    let cell = |dx: i32, dy: i32| {
        let n = (cx as i32 + dx).wrapping_mul(0x1f1f_1f1f) ^ (cy as i32 + dy).wrapping_mul(0x3779_884d_u32 as i32);
        (scramble(n as u32 ^ seed) >> 8) as f32 / 16_777_216.0
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(cell(0, 0), cell(1, 0), fx), mix(cell(0, 1), cell(1, 1), fx), fy)
}

/// How a stroke is made: the chalk's half width in pixels and how hard it presses, 0 to 1.
#[derive(Clone, Copy)]
pub struct Touch {
    pub half: f32,
    pub press: f32,
}

/// One colour of chalk on the wall, as coverage from 0 to 1.
pub struct Layer {
    width: usize,
    height: usize,
    cover: Vec<f32>,
}

impl Layer {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, cover: vec![0.0; width * height] }
    }

    #[cfg(test)]
    pub fn cover(&self) -> &[f32] {
        &self.cover
    }

    /// Draws one stroke through `points` (pixels).
    pub fn stroke(&mut self, points: &[[f32; 2]], touch: Touch, hand: &mut Hand) {
        let path = curve(points);
        let length: f32 = path.windows(2).map(|w| distance(w[0], w[1])).sum();
        let seed = (hand.next() * 1.0e6) as u32;
        // The chalk lands and lifts over this much of the line.
        let ends = (3.0 * touch.half).min(0.3 * length).max(1.0);
        let mut at = 0.0;
        for pair in path.windows(2) {
            let step = distance(pair[0], pair[1]);
            let parts = step.ceil().max(1.0) as usize;
            for k in 0..parts {
                let t = k as f32 / parts as f32;
                let spot = [pair[0][0] + (pair[1][0] - pair[0][0]) * t, pair[0][1] + (pair[1][1] - pair[0][1]) * t];
                let along = at + step * t;
                let lift = (along / ends).min((length - along) / ends).clamp(0.0, 1.0);
                let wander = 0.72 + 0.5 * noise(along / (9.0 * touch.half), 0.5, seed);
                self.dab(
                    spot,
                    touch.half * (0.75 + 0.25 * lift) * wander.min(1.1),
                    touch.press * wander * (0.55 + 0.45 * lift),
                );
            }
            at += step;
        }
    }

    /// One touch of the chalk: whole in its middle, soft at its rim.
    fn dab(&mut self, at: [f32; 2], half: f32, press: f32) {
        let reach = half + 1.5;
        let span = |centre: f32, end: usize| {
            let from = (centre - reach).floor().max(0.0) as usize;
            (from, ((centre + reach).ceil().max(0.0) as usize).min(end))
        };
        let ((x0, x1), (y0, y1)) = (span(at[0], self.width), span(at[1], self.height));
        for y in y0..y1 {
            for x in x0..x1 {
                let off = distance([x as f32 + 0.5, y as f32 + 0.5], at) / half;
                let part = press * (1.0 - off * off * off).clamp(0.0, 1.0);
                let cover = &mut self.cover[y * self.width + x];
                *cover = cover.max(part);
            }
        }
    }

    /// Lays the chalk of `colour` (0 to 1) on the wall `rgb` (0 to 1, a pixel a triple).
    pub fn over(&self, wall: &mut [[f32; 3]], colour: [f32; 3], seed: u32) {
        let dust = blurred(&self.cover, self.width, self.height, 12);
        rows(wall, self.width, |y, row| {
            let from = y * self.width;
            for (x, pixel) in row.iter_mut().enumerate().filter(|(x, _)| dust[from + x] > 0.002) {
                self.chalked(pixel, (x, y), dust[from + x], (colour, seed));
            }
        });
    }

    /// One pixel of the wall with the chalk and the `haze` of its dust on it.
    fn chalked(&self, pixel: &mut [f32; 3], (x, y): (usize, usize), haze: f32, (colour, seed): ([f32; 3], u32)) {
        let cover = self.cover[y * self.width + x];
        let (x, y) = (x as f32, y as f32);
        // The wall's high spots take the chalk first; hard pressing fills the low ones too.
        let grain =
            0.5 * noise(x / 2.3, y / 2.3, seed) + 0.3 * noise(x / 6.0, y / 6.0, !seed) + 0.2 * noise(x, y, seed ^ 7);
        let caught = ((cover * 1.25 + grain - 0.92) / 0.34).clamp(0.0, 1.0) * cover.sqrt();
        let film = (haze * (0.16 + 0.3 * grain)).min(0.3);
        let alpha = (caught * 0.9 + film * (1.0 - caught)).min(0.93);
        for (c, chalk) in pixel.iter_mut().zip(colour) {
            *c += (chalk - *c) * alpha;
        }
    }
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The smooth line through `points`: straight between two, a curve that passes through each of more.
fn curve(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    const STEPS: usize = 10;
    if points.len() < 3 {
        return points.to_vec();
    }
    let at = |i: isize| points[i.clamp(0, points.len() as isize - 1) as usize];
    let mut out = Vec::with_capacity(points.len() * STEPS);
    for i in 0..points.len() as isize - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..STEPS {
            let t = k as f32 / STEPS as f32;
            let axis = |n: usize| {
                let (a, b, c, d) = (a[n], b[n], c[n], d[n]);
                b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
            };
            out.push([axis(0), axis(1)]);
        }
    }
    out.push(at(points.len() as isize - 1));
    out
}

/// `values` averaged over a square of `reach` pixels to every side, twice, so that no square shows.
pub fn blurred(values: &[f32], width: usize, height: usize, reach: usize) -> Vec<f32> {
    let mut out = values.to_vec();
    for _ in 0..2 {
        out = turned(&averaged(&out, width, reach), width, height);
        out = turned(&averaged(&out, height, reach), height, width);
    }
    out
}

/// Every row of `values` averaged over `reach` to both sides.
fn averaged(values: &[f32], width: usize, reach: usize) -> Vec<f32> {
    let mut out = vec![0.0; values.len()];
    rows(&mut out, width, |y, row| average(&values[y * width..][..width], reach, |i, v| row[i] = v));
    out
}

/// The picture `values` with its rows as columns.
fn turned(values: &[f32], width: usize, height: usize) -> Vec<f32> {
    let mut out = vec![0.0; values.len()];
    rows(&mut out, height, |x, row| row.iter_mut().enumerate().for_each(|(y, v)| *v = values[y * width + x]));
    out
}

fn average(line: &[f32], reach: usize, mut put: impl FnMut(usize, f32)) {
    let share = 1.0 / (2 * reach + 1) as f32;
    let at = |i: isize| line[i.clamp(0, line.len() as isize - 1) as usize];
    let mut sum: f32 = (-(reach as isize)..=reach as isize).map(at).sum();
    for i in 0..line.len() {
        put(i, sum * share);
        sum += at((i + reach + 1) as isize) - at(i as isize - reach as isize);
    }
}
