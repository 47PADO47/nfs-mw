//! The enhanced falling rain: streaks around the camera in three layers of depth, and sheets of rain behind them
//! (`docs/rain.md`). It replaces the original's camera-bound drops (`drops.rs`) while the enhanced wet surfaces are on.
//!
//! A drop has a place in a box that repeats in every direction, so the camera moves through the rain and none of it is
//! made or thrown away. A streak is the path of a drop, as the moving camera sees it, over the time a shutter is open.
//!
//! At its real pace a fast car would only meet rain from straight ahead. The rain is therefore met at [`met`] of the
//! camera's speed: the rest carries it along, so that streaks and their motion agree and it still comes from above.
use blackbox_roads::TrackZone;
use glam::Vec3;

use super::drops::random;

/// How fast drops of each size fall, metres a second.
const FALLS: [f32; 4] = [7.0, 8.2, 9.4, 10.6];
/// How fast a sheet falls: as most of its drops do.
const SHEET_FALL: f32 = 8.5;
/// Seconds the shutter is open in the lightest and in the heaviest rain. An eye holds a falling drop for about this long: a line
/// of half a metre. With a camera's shorter time the streaks are dashes, and a sky full of dashes is snow.
const SHUTTER: [f32; 2] = [1.0 / 21.0, 1.0 / 15.0];
/// The speed that rain is never met at, however fast the camera goes, metres a second.
const FASTEST: f32 = 10.0;
/// How fast the camera's speed can change, metres a second squared. A crash stays below it; a cut takes effect slowly.
const CHANGE: f32 = 60.0;
/// Motion blur draws the picture out over about this many seconds. In a turn that makes flakes of streaks that are not long.
const BLUR: f32 = 0.005;
/// Half the width of the widest streak that is still clear, as a share of its distance. A distant layer's drop that comes
/// closer would be a bright bar.
const CLEAR_WIDTH: f32 = 0.0016;

struct Layer {
    /// Drops in the heaviest rain.
    drops: usize,
    /// Sides of the box they fall in, metres.
    size: Vec3,
    half_width: f32,
    opacity: f32,
    /// How fast the layer fills with the rain: a low power has most of its drops in light rain already.
    fill: f32,
}

/// Close drops are few and clear, distant ones many and faint. Light rain is mostly the distant ones.
const LAYERS: [Layer; 3] = [
    Layer { drops: 900, size: Vec3::new(17.0, 17.0, 11.0), half_width: 0.0026, opacity: 0.7, fill: 1.0 },
    Layer { drops: 5000, size: Vec3::new(42.0, 42.0, 22.0), half_width: 0.0060, opacity: 1.0, fill: 0.5 },
    Layer { drops: 7000, size: Vec3::new(96.0, 96.0, 40.0), half_width: 0.0135, opacity: 1.0, fill: 0.4 },
];

/// Sheets of distant rain in the heaviest rain, the square they are in, and their height above and below its middle.
const SHEETS: usize = 48;
const SHEET_AREA: Vec3 = Vec3::new(170.0, 170.0, 1.0);
const SHEET_HALF_HEIGHT: f32 = 11.0;
/// The pattern of a sheet (`body_rain.wgsl`) has this many rows in half its height, and repeats after so many.
const SHEET_ROWS: f32 = 5.0;
const SHEET_PERIOD: f32 = 64.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// One drop, with a number from 0 to 1 that makes it differ from others.
    Drop(f32),
    /// Many, with how far they have fallen in rows, a whole number that makes the sheet differ from others, and how far
    /// its lines have run together, 0 to 1.
    Sheet { fallen: f32, seed: f32, blur: f32 },
}

pub struct Streak {
    /// The upper end last; for a sheet, too.
    pub corners: [Vec3; 4],
    pub middle: Vec3,
    /// 0 to 1, before the light on it.
    pub opacity: f32,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Drop {
    /// Its place in its box, as shares of the sides.
    place: Vec3,
    /// Which of [`FALLS`] it falls at. The first drops of a layer, those of light rain, are mostly small.
    size: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shower {
    /// Layer after layer.
    drops: Vec<Drop>,
    sheets: Vec<Vec3>,
    /// How far each size of each layer has moved, wrapped to the layer's box.
    moved: [[Vec3; FALLS.len()]; LAYERS.len()],
    sheets_moved: Vec3,
    sheets_fallen: f32,
    velocity: Vec3,
    /// How fast the view turns, radians a second.
    turn: f32,
    wind: Vec3,
    amount: f32,
}

impl Default for Shower {
    fn default() -> Self {
        let mut seed = 0x51F1_5EED;
        let mut place = || Vec3::from_array([(); 3].map(|()| random(&mut seed)));
        let sheets = (0..SHEETS).map(|_| place()).collect();
        let drops = LAYERS
            .iter()
            .flat_map(|layer| (0..layer.drops).map(move |i| i as f32 / layer.drops as f32))
            .map(|rank| {
                let size = 0.75 * rank + 0.45 * place().x - 0.1;
                Drop { place: place(), size: (size.clamp(0.0, 0.999) * FALLS.len() as f32) as u8 }
            })
            .collect();
        Self {
            drops,
            sheets,
            moved: Default::default(),
            sheets_moved: Vec3::ZERO,
            sheets_fallen: 0.0,
            velocity: Vec3::ZERO,
            turn: 0.0,
            wind: Vec3::ZERO,
            amount: 0.0,
        }
    }
}

/// The velocity at which a camera with `velocity` meets the rain: its own at a walking pace, levelling off above that.
fn met(velocity: Vec3) -> Vec3 {
    velocity * (FASTEST / (FASTEST + velocity.length()))
}

impl Shower {
    /// `moved` is how far the camera went in this step, `wind` how fast the air moves.
    pub fn update(&mut self, dt: f32, moved: Vec3, amount: f32, wind: Vec3) {
        self.amount = amount.clamp(0.0, 1.0);
        self.wind = wind;
        self.velocity += (moved / dt - self.velocity).clamp_length_max(CHANGE * dt);
        let drift = wind + self.velocity - met(self.velocity);
        for (sizes, layer) in self.moved.iter_mut().zip(&LAYERS) {
            for (moved, fall) in sizes.iter_mut().zip(FALLS) {
                *moved = (*moved + (drift - Vec3::Z * fall) * dt).rem_euclid(layer.size);
            }
        }
        self.sheets_moved = (self.sheets_moved + drift * dt).rem_euclid(SHEET_AREA);
        let rows = SHEET_FALL * SHEET_ROWS / SHEET_HALF_HEIGHT;
        self.sheets_fallen = (self.sheets_fallen + rows * dt).rem_euclid(SHEET_PERIOD);
    }

    /// The view turned by `angle` in this step.
    pub fn turn(&mut self, dt: f32, angle: f32) {
        // A look back is a cut.
        let turn = if angle < 0.5 { angle / dt } else { 0.0 };
        self.turn += (turn - self.turn) * (dt * 10.0).min(1.0);
    }

    /// How fast the camera goes, without its cuts.
    pub fn camera_velocity(&self) -> Vec3 {
        self.velocity
    }

    /// The streaks around `camera`, but none under the roofs in `shelters`. `pixel` is the width of a pixel one metre away.
    pub fn streaks(&self, camera: Vec3, pixel: f32, shelters: &[&TrackZone], mut out: impl FnMut(Streak)) {
        if self.amount <= 0.0 {
            return;
        }
        self.sheets(camera, shelters, &mut out);
        let drift = self.wind - met(self.velocity);
        let shutter = SHUTTER[0] + (SHUTTER[1] - SHUTTER[0]) * self.amount;
        let paths = FALLS.map(|fall| {
            let path = (drift - Vec3::Z * fall) * shutter;
            // A drop that is drawn out covers each place for a shorter time.
            (path, (fall * shutter / path.length()).min(1.0).powf(0.15))
        });
        // How wide the narrowest streak ends up, in pixels.
        let wide = 1.5 + self.turn * BLUR / pixel;
        // Even small drops can be seen in light rain; in heavy rain there are so many that each may be fainter.
        let clear = 1.3 - 0.3 * self.amount;
        let mut drops = self.drops.as_slice();
        for (layer, moved) in LAYERS.iter().zip(&self.moved) {
            let (own, rest) = drops.split_at(layer.drops);
            drops = rest;
            let half = layer.size * 0.5;
            for drop in own.iter().take((self.amount.powf(layer.fill) * layer.drops as f32) as usize) {
                let size = usize::from(drop.size);
                let offset = (drop.place * layer.size + moved[size] - camera).rem_euclid(layer.size) - half;
                let at = camera + offset;
                // Drops leave and enter the box unseen.
                let rim = (Vec3::ONE - offset.abs() / half).min_element();
                let distance = offset.length();
                // One right before the camera would be a bar across the picture.
                let near = ((distance - 2.2) / 4.0).clamp(0.0, 1.0);
                let shown = (rim * 4.0).min(1.0) * near;
                if shown <= 0.0 || shelters.iter().any(|zone| covers(zone, at)) {
                    continue;
                }
                let (path, smear) = paths[size];
                let vary = [drop.place.x, drop.place.y, drop.place.z].map(|share| (share * 91.7).fract());
                let width = layer.half_width * (0.72 + 0.2 * size as f32);
                let drawn = width.max(distance * pixel * 0.75);
                let axis = path * (0.42 + 0.42 * vary[0]);
                let across = axis.cross(offset);
                let Some(side) = across.try_normalize() else { continue };
                // A streak that points at the camera is a dot, one far away a dash of a few pixels, and both are snow.
                let long = across.length() / (axis.length() * distance);
                let pixels = 2.0 * across.length() / (distance * distance * pixel);
                let shown =
                    shown * ((long - 0.2) / 0.4).clamp(0.0, 1.0) * ((pixels / wide - 8.0) / 8.0).clamp(0.0, 1.0);
                let side = side * drawn;
                let shown = shown * (CLEAR_WIDTH * distance / width).min(1.0).powf(1.5);
                let share = shown * smear * (width / drawn) * (0.45 + 0.55 * vary[1]);
                out(Streak {
                    corners: [at + axis - side, at + axis + side, at - axis + side, at - axis - side],
                    middle: at,
                    opacity: (layer.opacity * clear * share).min(1.0),
                    kind: Kind::Drop(vary[2]),
                });
            }
        }
    }

    /// Distant rain, too fine to draw drop by drop: upright pictures of many, that hang and drift with the wind.
    fn sheets(&self, camera: Vec3, shelters: &[&TrackZone], out: &mut impl FnMut(Streak)) {
        let much = 0.38 + 0.62 * ((self.amount - 0.2) / 0.8).max(0.0).powf(1.3);
        let much = much * (self.amount * 8.0).min(1.0);
        let up = Vec3::Z * SHEET_FALL - self.wind + met(self.velocity);
        let up = up / up.z.max(1.0);
        let shown = (SHEETS as f32 * (0.5 + 0.5 * much)) as usize;
        for (index, place) in self.sheets.iter().take(shown).enumerate() {
            let half = SHEET_AREA.x * 0.5;
            let offset = (*place * SHEET_AREA + self.sheets_moved - camera).rem_euclid(SHEET_AREA) - Vec3::splat(half);
            let offset = Vec3::new(offset.x, offset.y, 2.0 + 5.0 * place.z);
            let distance = offset.truncate().length();
            let fade = ((half - distance) / 25.0).clamp(0.0, 1.0) * ((distance - 20.0) / 24.0).clamp(0.0, 1.0);
            let Some(side) = up.cross(offset).with_z(0.0).try_normalize() else { continue };
            let side = side * (7.0 + 5.0 * place.z);
            let at = camera + offset;
            // A roof over any part of it would have rain inside.
            let covered = |zone: &TrackZone| [at - side, at, at + side].iter().any(|at| covers(zone, *at));
            if fade <= 0.0 || shelters.iter().any(|zone| covered(zone)) {
                continue;
            }
            // What is behind it goes past this fast, radians a second. Motion blur would tear fine lines into grains there.
            let past = self.velocity.truncate().perp_dot(offset.truncate() / distance).abs() / distance + self.turn;
            let blur = ((past - 0.12) / 0.35).clamp(0.0, 1.0);
            // It leans as its drops fall, but not so far that it would lie down.
            let up = up.with_z(0.0).clamp_length_max(0.7).with_z(1.0) * SHEET_HALF_HEIGHT;
            out(Streak {
                corners: [at - up - side, at - up + side, at + up + side, at + up - side],
                middle: at,
                opacity: fade * much * (1.0 - 0.35 * blur),
                kind: Kind::Sheet { fallen: self.sheets_fallen, seed: index as f32, blur },
            });
        }
    }
}

/// Whether `zone` is a roof over `at`.
fn covers(zone: &TrackZone, at: Vec3) -> bool {
    (zone.elevation == 0.0 || zone.elevation >= at.z) && zone.contains(at.truncate())
}

#[cfg(test)]
#[path = "shower_tests.rs"]
mod tests;
