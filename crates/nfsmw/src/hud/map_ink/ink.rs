//! One tile redrawn: the road's coverage from how bright the game drew it, a dark edge round it, and the water. The result
//! is one byte a pixel into a palette, so a whole city takes 16 MiB.

use blackbox_feng::fe_hash_upper;
use blackbox_tpk::{AlphaUsage, PixelFormat, Texture, TextureSource};

use super::plates::Plates;

/// The pixels of a redrawn tile along a side: the finest tiles there are, and what a panel on a 4K screen shows.
pub const PIXELS: usize = 512;
/// A road starts at this share of the roads' brightness and is whole a little above: the ground's lightest hills are under
/// it.
const ROAD_FROM: f32 = 0.74;
const ROAD_FULL: f32 = 0.91;
/// The game draws every road on a black edge. A bright patch without anything this dark (a share of the roads' brightness)
/// within this many cells is a hilltop.
const EDGE_DARK: f32 = 0.45;
const EDGE_CELLS: i32 = 3;
/// How far the redrawn road's dark edge reaches, metres.
const EDGE_M: f32 = 13.0;

/// The palette: the dark edge from clear to full, the road from that edge to its own colour, and the water from clear to full.
const EDGE_FULL: u8 = 127;
const ROAD_WHITE: u8 = 223;
const WATER_FULL: u8 = 255;
const EDGE_ALPHA: f32 = 0.78;
/// The roads are a shade under white, so that the player's arrow and the route on them stand out.
const ROAD_COLOUR: [f32; 3] = [186.0, 194.0, 204.0];
const WATER_COLOUR: [f32; 3] = [58.0, 104.0, 138.0];
const WATER_ALPHA: f32 = 0.6;

/// The tile at `at` as palette bytes, `PIXELS` along a side. `None` when nothing shows on it. `road` is the brightness of
/// the map's roads and `metres` the tile's width in the world.
pub fn tile(plates: &Plates, at: (i32, i32), road: f32, metres: f32) -> Option<Vec<u8>> {
    if !plates.has(at) {
        return None;
    }
    let edge = (EDGE_M * PIXELS as f32 / metres).round() as usize;
    let step = PIXELS as f32 / plates.fine() as f32;
    // A coarse picture's stairs are smoothed over half a pixel of its own.
    let smooth = match step > 1.0 {
        true => (step / 2.0).round() as usize,
        false => 0,
    };
    let margin = 2 * edge + smooth;
    let wide = PIXELS + 2 * margin;
    let mut grey = Vec::with_capacity(wide * wide);
    let mut water = Vec::with_capacity(wide * wide);
    let place = |tile: i32, pixel: usize| tile as f32 + (pixel as f32 + 0.5 - margin as f32) / PIXELS as f32;
    for y in 0..wide {
        for x in 0..wide {
            let [g, w] = plates.at(place(at.0, x), place(at.1, y));
            grey.push(g);
            water.push(w);
        }
    }
    blur(&mut grey, wide, smooth);
    let (darkest, cells) = plates.darkest(at, EDGE_CELLS);
    let edged = |x: usize, y: usize| {
        let cell = |v: usize| v.saturating_sub(margin).min(PIXELS - 1) * cells / PIXELS;
        f32::from(darkest[cell(y) * cells + cell(x)]) < EDGE_DARK * road
    };
    let cover: Vec<f32> = grey
        .iter()
        .enumerate()
        .map(|(i, g)| ramp((g / road - ROAD_FROM) / (ROAD_FULL - ROAD_FROM)) * f32::from(edged(i % wide, i / wide)))
        .collect();
    let mut dark = widened(&cover, wide, edge);
    blur(&mut dark, wide, edge / 2);
    let mut bytes = Vec::with_capacity(PIXELS * PIXELS);
    for y in margin..margin + PIXELS {
        let row = y * wide + margin..y * wide + margin + PIXELS;
        bytes.extend(row.map(|i| shade(cover[i], dark[i], water[i])));
    }
    bytes.iter().any(|byte| *byte != 0).then_some(bytes)
}

/// The palette byte of a pixel with this much road, edge and water.
fn shade(road: f32, dark: f32, water: f32) -> u8 {
    let part = |from: u8, to: u8, share: f32| from + (f32::from(to - from) * share.clamp(0.0, 1.0)).round() as u8;
    if road > 0.01 {
        return part(EDGE_FULL, ROAD_WHITE, road);
    }
    if dark < 0.5 && water > 0.02 {
        return part(ROAD_WHITE, WATER_FULL, water);
    }
    part(0, EDGE_FULL, dark)
}

/// A redrawn tile as the UI texture `name`.
pub fn texture(name: &str, bytes: Vec<u8>) -> Texture {
    let side = PIXELS as u32;
    let mut source = TextureSource::new(name, side, side, PixelFormat::P8, 1, bytes);
    source.palette = (0..=u8::MAX).flat_map(palette).collect();
    source.alpha_usage = AlphaUsage::Modulated;
    source.alpha_blend = 1;
    let mut texture = source.into_texture();
    texture.name_hash = fe_hash_upper(name);
    texture
}

/// The palette's entry `byte`, blue first as the format has it.
fn palette(byte: u8) -> [u8; 4] {
    let share = |from: u8, to: u8| f32::from(byte - from) / f32::from(to - from);
    let entry = |[r, g, b]: [f32; 3], alpha: f32| [b, g, r, 255.0 * alpha].map(|c| c.round() as u8);
    if byte <= EDGE_FULL {
        return entry([0.0; 3], EDGE_ALPHA * share(0, EDGE_FULL));
    }
    match byte {
        0..=ROAD_WHITE => {
            let road = share(EDGE_FULL, ROAD_WHITE);
            entry(ROAD_COLOUR.map(|c| c * road), EDGE_ALPHA + (1.0 - EDGE_ALPHA) * road)
        }
        _ => entry(WATER_COLOUR, WATER_ALPHA * share(ROAD_WHITE, WATER_FULL)),
    }
}

/// 0 below nothing, 1 past one, smooth between.
fn ramp(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Each pixel's average over `reach` pixels each way, along the rows and then the columns.
fn blur(field: &mut Vec<f32>, wide: usize, reach: usize) {
    if reach == 0 {
        return;
    }
    let share = 1.0 / (2 * reach + 1) as f32;
    for _ in 0..2 {
        let mut out = vec![0.0; field.len()];
        for (y, row) in field.chunks_exact(wide).enumerate() {
            let at = |x: isize| row[x.clamp(0, wide as isize - 1) as usize];
            let reach = reach as isize;
            let mut sum: f32 = (-reach..=reach).map(at).sum();
            for x in 0..wide {
                // Written turned over, so the second pass runs along the columns and turns it back.
                out[x * wide + y] = sum * share;
                let x = x as isize;
                sum += at(x + reach + 1) - at(x - reach);
            }
        }
        *field = out;
    }
}

/// Each pixel's highest value within `reach` pixels each way.
fn widened(field: &[f32], wide: usize, reach: usize) -> Vec<f32> {
    let mut field = field.to_vec();
    for _ in 0..2 {
        let mut out = vec![0.0; field.len()];
        for (y, row) in field.chunks_exact(wide).enumerate() {
            for x in 0..wide {
                let around = &row[x.saturating_sub(reach)..(x + reach + 1).min(wide)];
                out[x * wide + y] = around.iter().copied().fold(0.0, f32::max);
            }
        }
        field = out;
    }
    field
}
