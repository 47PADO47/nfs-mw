//! The Custom look's own textures, painted in code: a soft light, a disc, a dry brush
//! stroke and grit. Nothing here is read from a file or from the game, so the look has its worn, street-painted edge
//! without shipping a picture.
//!
//! Every texture is white with its shape in the alpha channel, so a component tints it like a solid colour. The host
//! asks [`image`] for a key it does not know (`UiAssets::image`), as it does for the input prompts' atlas.

use std::sync::OnceLock;

use glam::Vec2;

use super::mirror;
use crate::ui::assets::Image;

/// A round light: bright in the middle, gone at the edge.
pub const GLOW: u32 = 0xE0C0_0010;
/// A stroke of a dry, wide brush, left to right: a rough start, streaks that open up, a torn end.
pub const BRUSH: u32 = 0xE0C0_0011;
/// Grit: sparse specks and fine horizontal scratches, to break up a flat fill.
pub const GRIT: u32 = 0xE0C0_0012;
/// A disc with a smooth edge.
pub const DISC: u32 = 0xE0C0_0013;
/// A ring with smooth edges, [`RING_WIDTH`] of its radius thick.
pub const RING: u32 = 0xE0C0_0014;
/// The thin ring of a light that goes out from a dial, [`WAVE_WIDTH`] of its radius thick.
pub const WAVE: u32 = 0xE0C0_001E;
/// A stroke's cross-section: full in the middle, clear at the top and the bottom (`Polyline::with_texture`).
pub const LINE: u32 = 0xE0C0_0015;
/// A solid arrowhead pointing up, notched at the back.
pub const CHEVRON: u32 = 0xE0C0_0016;

/// A check mark in one piece, round at its ends and its corner.
pub const CHECK: u32 = 0xE0C0_0018;
/// [`CHECK`] made wider all round: the outline to draw under it, over the same rectangle.
pub const CHECK_EDGE: u32 = 0xE0C0_0019;

/// A dial's shade: even over the dial's face, then fading smoothly to nothing at the edge (`dial.rs`).
pub const SHADE: u32 = 0xE0C0_0017;

/// The top left quarter of the rear-view mirror's rim with its shadows, and of the light line on it (`mirror.rs`).
pub const MIRROR_RIM: u32 = 0xE0C0_001B;
pub const MIRROR_LINE: u32 = 0xE0C0_001C;
/// A small rounded lamp and a wide camera strip for the police detector.
pub const RADAR_LAMP: u32 = 0xE0C0_001D;
pub const RADAR_STRIP: u32 = 0xE0C0_001F;

/// The ring's thickness as a share of its radius.
pub const RING_WIDTH: f32 = 0.11;
/// The same of [`WAVE`].
pub const WAVE_WIDTH: f32 = 0.06;
/// The share of [`LINE`]'s height that reads as the stroke's width: its edges are half clear there.
pub const LINE_BODY: f32 = 0.75;

/// The first race banner can arrive well into a drive. Paint its deterministic noise on the HUD loader while
/// the UI packs are being read. A switch to Custom later can still make the same picture on demand.
pub(crate) fn grit_image() -> &'static Image {
    static PICTURE: OnceLock<Image> = OnceLock::new();
    PICTURE.get_or_init(|| paint(512, 512, grit))
}

/// The texture `key` names, one of the icons (`notify/icon/`) among them, or `None` for a key that is not one of the
/// look's.
pub fn image(key: u32) -> Option<Image> {
    match key {
        GLOW => Some(paint(128, 128, |u, v| glow(radius(u, v)))),
        BRUSH => Some(paint(1024, 96, brush)),
        GRIT => Some(grit_image().clone()),
        DISC => Some(paint(128, 128, |u, v| edge(1.0 - radius(u, v), 0.03))),
        RING => Some(paint(256, 256, |u, v| ring(radius(u, v), RING_WIDTH))),
        WAVE => Some(paint(512, 512, |u, v| ring(radius(u, v), WAVE_WIDTH))),
        LINE => Some(paint(4, 32, |_, v| smooth(((1.0 - (2.0 * v - 1.0).abs()) * 2.0).min(1.0)))),
        CHEVRON => Some(paint(128, 128, chevron)),
        CHECK => Some(paint(64, 64, |u, v| check(u, v, 0.15))),
        CHECK_EDGE => Some(paint(64, 64, |u, v| check(u, v, 0.31))),
        SHADE => Some(paint(256, 256, |u, v| shade(radius(u, v)))),
        MIRROR_RIM => Some(paint(mirror::ART.0, mirror::ART.1, mirror::rim_at)),
        MIRROR_LINE => Some(paint(mirror::ART.0, mirror::ART.1, mirror::line_at)),
        RADAR_LAMP => Some(paint(64, 48, |u, v| lamp(u, v, 1.3))),
        RADAR_STRIP => Some(paint(256, 32, |u, v| lamp(u, v, 12.0))),
        _ => super::notify::icon::image(key),
    }
}

/// A white picture `width` by `height` whose alpha is `alpha` at each pixel's place (0 to 1 both ways).
pub(super) fn paint(width: u32, height: u32, alpha: impl Fn(f32, f32) -> f32) -> Image {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (u, v) = ((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32);
            let a = (alpha(u, v).clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba.extend_from_slice(&[255, 255, 255, a]);
        }
    }
    Image { width, height, rgba, blend: 1 }
}

/// How far a place is from the picture's middle: 1 at the middle of an edge.
fn radius(u: f32, v: f32) -> f32 {
    ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0
}

/// Rounded corners in units of half the height, so a long strip still has short ends.
fn lamp(u: f32, v: f32, aspect: f32) -> f32 {
    let edge_distance = Vec2::new(u.min(1.0 - u) * aspect, v.min(1.0 - v)) * 2.0;
    let corner = (Vec2::splat(0.54) - edge_distance).max(Vec2::ZERO);
    edge(0.54 - corner.length(), 0.12)
}

fn glow(r: f32) -> f32 {
    let t = (1.0 - r).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t) * t
}

/// Full to over half way out, then down to nothing with no visible edge.
fn shade(r: f32) -> f32 {
    let out = ((r - 0.50) / 0.50).clamp(0.0, 1.0);
    (1.0 - smooth(out)).powf(1.25)
}

fn ring(r: f32, width: f32) -> f32 {
    let soft = 0.018;
    edge(1.0 - r, soft) * edge(r - (1.0 - width), soft)
}

/// The arrowhead: between two straight edges from the tip to the back corners and the two of the notch.
fn chevron(u: f32, v: f32) -> f32 {
    let (x, y) = (((u - 0.5) * 2.1).abs(), (v - 0.5) * 2.1);
    // How far (x, y) is above or right of the edge from (0, `from`) to the back corner at (0.92, 0.95).
    let beyond = |from: f32| {
        let (run, drop) = (0.92, 0.95 - from);
        (x * drop - (y - from) * run) / (run * run + drop * drop).sqrt()
    };
    edge((-beyond(-0.98)).min(beyond(0.42)), 0.05)
}

/// The check mark: every place nearer than `half` to its two arms, so the corner and the ends are round.
fn check(u: f32, v: f32, half: f32) -> f32 {
    let at = Vec2::new(u, v) * 2.0 - 1.0;
    let [start, corner, end] = [Vec2::new(-0.60, 0.05), Vec2::new(-0.19, 0.46), Vec2::new(0.60, -0.44)];
    let away = |from: Vec2, to: Vec2| {
        let arm = to - from;
        let along = ((at - from).dot(arm) / arm.length_squared()).clamp(0.0, 1.0);
        at.distance(from + along * arm)
    };
    edge(half - away(start, corner).min(away(corner, end)) + 0.03, 0.06)
}

/// 0 below nothing, 1 past `soft`, smooth between.
fn edge(depth: f32, soft: f32) -> f32 {
    smooth((depth / soft).clamp(0.0, 1.0))
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// The brush stroke's coverage: a body with uneven long edges, a short rough start, and bristle streaks that run dry
/// towards the end.
fn brush(u: f32, v: f32) -> f32 {
    let bristle = noise(u * 5.0, v * 46.0, 11);
    let fine = noise(u * 26.0, v * 90.0, 12);
    let across = (v - 0.5).abs() * 2.0;
    let wobble = 0.80 + 0.13 * noise(u * 9.0, v.round() * 7.0, 13) - 0.10 * (1.0 - bristle);
    let long_edges = edge(wobble - across, 0.07);
    let start = edge(u - 0.004 - 0.022 * bristle, 0.008);
    // The paint runs out from two thirds along: a streak ends where its bristle's load does.
    let load = 0.70 + 0.30 * (0.75 * bristle + 0.25 * fine);
    let end = edge(load - u, 0.03);
    let dry = 1.0 - 0.55 * smooth(((u - 0.25) / 0.75).clamp(0.0, 1.0)) * smooth(1.0 - bristle);
    long_edges * start * end * dry
}

/// Specks, and scratches much longer than they are high.
fn grit(u: f32, v: f32) -> f32 {
    let speck = (noise(u * 170.0, v * 170.0, 21) - 0.80).max(0.0) * 3.4;
    let scratch = (noise(u * 9.0, v * 210.0, 22) - 0.76).max(0.0) * 1.9;
    let cloud = 0.45 + 0.55 * noise(u * 5.0, v * 5.0, 23);
    (speck + scratch) * cloud
}

/// Smooth value noise at `(x, y)`, 0 to 1. `seed` picks one of many unrelated fields.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (smooth(x - x0), smooth(y - y0));
    let at = |dx: i32, dy: i32| lattice(x0 as i32 + dx, y0 as i32 + dy, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
    top + (bottom - top) * ty
}

/// The noise's value at a lattice point: a hash of the point, 0 to 1.
fn lattice(x: i32, y: i32, seed: u32) -> f32 {
    let mut h =
        (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(image: &Image, u: f32, v: f32) -> u8 {
        let x = (u * image.width as f32) as u32;
        let y = (v * image.height as f32) as u32;
        image.rgba[((y * image.width + x) * 4 + 3) as usize]
    }

    #[test]
    fn prepainted_grit_matches_the_original_pixels_and_survives_upload_edits() {
        let expected = paint(512, 512, grit);
        let mut upload = image(GRIT).unwrap();
        assert_eq!((upload.width, upload.height, upload.blend), (512, 512, 1));
        assert_eq!(upload.rgba, expected.rgba);
        upload.rgba.fill(0);
        assert_eq!(image(GRIT).unwrap().rgba, expected.rgba);
    }

    #[test]
    fn every_key_paints_a_picture_and_no_other_key_does() {
        for key in [GLOW, BRUSH, GRIT, DISC, RING, LINE, CHEVRON, CHECK, CHECK_EDGE, SHADE, RADAR_LAMP, RADAR_STRIP] {
            let image = image(key).expect("one of the look's textures");
            assert_eq!(image.rgba.len(), (image.width * image.height * 4) as usize);
            assert!(image.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0), "{key:#x} shows something");
        }
        assert!(image(crate::ui::input_icons::ATLAS).is_none());
    }

    #[test]
    fn the_light_and_the_disc_are_full_in_the_middle_and_gone_at_the_corner() {
        for key in [GLOW, DISC, SHADE] {
            let image = image(key).expect("a texture");
            assert!(alpha(&image, 0.5, 0.5) > 220 && alpha(&image, 0.01, 0.01) == 0);
        }
        let ring = image(RING).expect("a texture");
        assert!(alpha(&ring, 0.5, 0.5) == 0 && alpha(&ring, 0.97, 0.5) > 200);
    }

    #[test]
    fn the_arrowhead_is_solid_under_its_tip_and_notched_at_the_back() {
        let image = image(CHEVRON).expect("a texture");
        assert!(alpha(&image, 0.5, 0.4) > 250, "the body");
        assert_eq!((alpha(&image, 0.5, 0.9), alpha(&image, 0.1, 0.2)), (0, 0), "the notch and beside the tip");
        assert!(alpha(&image, 0.15, 0.86) > 200, "a back corner");
    }

    #[test]
    fn the_check_mark_is_solid_at_its_corner_and_its_outline_goes_round_it() {
        let [mark, outline] = [CHECK, CHECK_EDGE].map(|key| image(key).expect("a texture"));
        for (u, v) in [(0.2, 0.525), (0.405, 0.73), (0.8, 0.28)] {
            assert_eq!((alpha(&mark, u, v), alpha(&outline, u, v)), (255, 255), "an end or the corner");
        }
        assert_eq!((alpha(&mark, 0.405, 0.85), alpha(&outline, 0.405, 0.85)), (0, 255), "under the corner");
        assert!((0..64).all(|i| [outline.rgba[i * 4 + 3], outline.rgba[(63 * 64 + i) * 4 + 3]] == [0, 0]), "not cut");
    }

    #[test]
    fn the_stroke_is_solid_where_it_starts_and_torn_where_it_ends() {
        let image = image(BRUSH).expect("a texture");
        let mean = |u: f32| (10..90).map(|v| f32::from(alpha(&image, u, v as f32 / 100.0))).sum::<f32>() / 80.0;
        assert!(mean(0.2) > 170.0, "the body: {}", mean(0.2));
        assert!(mean(0.9) < 0.6 * mean(0.2), "the end: {}", mean(0.9));
    }
}
