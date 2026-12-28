//! Menu pictures that depend on the loaded theme textures. The GPU caches the result by key.
//! Coordinates use the stock 64-unit slot, regardless of the resolution of a replacement pack.

mod outline;
mod rank;

use super::assets::{Image, UiAssets};
use glam::{Vec2, vec2};

pub const ONLINE: u32 = 0x2056_3D30;
pub const DISCORD: u32 = 0xE0C0_0051;
pub const MODS: u32 = 0xE0C0_0052;
pub const GAMEPAD: u32 = 0xE0C0_0053;
pub const HUD: u32 = 0xE0C0_0054;
pub const TOP_15: u32 = 0x2C14_AC23;
const OPTIONS: u32 = 0x3058_FE37;
const CONTROLS: u32 = 0xA04A_7B26;
const LAN: u32 = 0xD13A_2E66;
const GAUGE: u32 = 0x028F_88BC;
const LARGE: u32 = 0xE0C0_0060;
const RANK: u32 = 0xE0C0_0070;
const SYMBOLS: [u32; 5] = [ONLINE, DISCORD, MODS, GAMEPAD, HUD];

/// Custom can draw a large picture even when the package strip uses a stock-sized one.
pub fn large(texture: u32) -> u32 {
    SYMBOLS.iter().position(|&id| id == texture).map_or(texture, |i| LARGE + i as u32)
}

pub fn blacklist(stage: u8, won: bool) -> u32 {
    match stage {
        1..=14 if !won => RANK + u32::from(stage),
        _ => TOP_15,
    }
}

pub(super) fn image(assets: &UiAssets, key: u32) -> Option<Image> {
    if let Some(stage @ 1..=14) = key.checked_sub(RANK) {
        return Some(rank::numbered(assets.image(TOP_15)?, stage as u8));
    }
    let large = key.checked_sub(LARGE).and_then(|i| SYMBOLS.get(i as usize));
    let symbol = large.copied().unwrap_or(key);
    if !SYMBOLS.contains(&symbol) {
        return None;
    }
    let base = match symbol {
        ONLINE => None,
        HUD => assets.image(CONTROLS),
        _ => assets.image(OPTIONS),
    };
    let gauge = (symbol == HUD).then(|| assets.image(GAUGE)).flatten();
    let neighbour = match symbol {
        ONLINE => LAN,
        _ => CONTROLS,
    };
    let width = assets.texture(neighbour).map_or(64, |t| t.width);
    Some(draw(symbol, side(width, large.is_some()), base.as_ref(), gauge.as_ref()))
}

fn side(neighbour: u32, large: bool) -> u32 {
    neighbour.clamp(if large { 256 } else { 64 }, 512)
}

fn draw(symbol: u32, side: u32, base: Option<&Image>, gauge: Option<&Image>) -> Image {
    let step = 64.0 / side as f32;
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let at = (vec2(x as f32, y as f32) + 0.5) * step;
            rgba.extend(pixel(symbol, at, step, base, gauge));
        }
    }
    Image { width: side, height: side, rgba, blend: 1 }
}

fn pixel(symbol: u32, at: Vec2, step: f32, base: Option<&Image>, gauge: Option<&Image>) -> [u8; 4] {
    let centre = vec2(39.0, 38.5);
    let radius = at.distance(centre);
    // Keep the installed gear pair and ring, replacing the shift pattern with the face of the gauge.
    if let (Some(base), Some(dial)) = (base, gauge) {
        if radius >= 15.6 {
            return sample(base, at);
        }
        let face = sample(dial, (at - centre) * 1.37 + vec2(31.5, 31.5));
        return ink(face[3] as f32 / 255.0, 1.0);
    }
    let distance = outline::distance(symbol, at);
    let softness = step.max(0.45) * 1.35;
    let coverage = |d: f32| (0.5 - d / softness).clamp(0.0, 1.0);
    let white = coverage(distance);
    if symbol == ONLINE {
        return ink(white, coverage(distance - 1.6) * 0.45);
    }
    // The full Options pair has no foreground to cut away. Scale it into the same corner
    // as the gears of Controls. Give both the gears and the subject a dark outer edge.
    let mut shadow = coverage(distance - 3.2);
    let offset = at - centre;
    let inside = match symbol {
        MODS => outline::rounded(offset - 1.5, 14.8, 14.8, 2.2),
        _ => outline::rounded(offset, 16.0, 9.0, 6.0),
    };
    shadow = shadow.max(coverage(inside));
    if let Some(pair) = base {
        let q = (at - vec2(23.0, 23.5)) / 0.66 + 32.0;
        let edge = q.distance(vec2(42.0, 21.5)).min(q.distance(vec2(22.0, 42.0)));
        if edge < 24.0 {
            let gear = sample(pair, q)[3] as f32 / 255.0;
            let visible = coverage(-inside - 0.5);
            return ink(white.max(gear * visible), shadow.max(coverage((edge - 22.0) * 0.66)));
        }
    }
    ink(white, shadow)
}

fn ink(white: f32, shadow: f32) -> [u8; 4] {
    let v = (white * 255.0).round() as u8;
    let a = (white * 255.0 + (1.0 - white) * shadow * 119.0).round() as u8;
    [v, v, v, a]
}

/// Bilinear sampling also keeps the installed picture soft when Custom enlarges stock controls.
fn sample(image: &Image, at: Vec2) -> [u8; 4] {
    let size = vec2(image.width as f32, image.height as f32);
    let p = (at / 64.0 * size - 0.5).clamp(Vec2::ZERO, size - 1.0);
    let (x, y) = (p.x as u32, p.y as u32);
    let (x1, y1) = ((x + 1).min(image.width - 1), (y + 1).min(image.height - 1));
    let (u, v) = (p.x.fract(), p.y.fract());
    std::array::from_fn(|c| {
        let get = |x, y| image.rgba[((y * image.width + x) * 4) as usize + c] as f32;
        let row = |y| get(x, y) * (1.0 - u) + get(x1, y) * u;
        (row(y) * (1.0 - v) + row(y1) * v).round() as u8
    })
}

#[cfg(test)]
mod tests;
