//! The lens of an indicator, cut out of the car's own surface: the painted lens lights up, in its own shape.

use std::collections::HashMap;

use blackbox_tpk::Texture;
use glam::{Vec2, Vec3};
use nfsmw_data::car::CarModel;
use nfsmw_data::car::indicators::{End, Paint, Place, Shape};

/// The surface is cut into pieces of at most this size (metres), so that the paint decides point by point.
const PIECE: f32 = 0.013;
/// How often a triangle is halved at most.
const MOST_CUTS: u32 = 8;
/// The light fades out over the last metres of the box.
const EDGE: f32 = 0.008;
/// Lit area (m²) below which there is no lens at the place.
const LEAST_AREA: f32 = 0.0002;
/// A lens with more pieces than this is a wrong box.
const MOST_PIECES: usize = 4000;

/// A point of the lens in the car model's frame, and how much light comes through the paint there, 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub at: Vec3,
    pub level: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lens {
    /// Three points a piece. They lie on the car's surface.
    pub points: Vec<Point>,
    pub centre: Vec3,
    /// The way the lens faces, on average.
    pub direction: Vec3,
    /// Half the size of the lit part, metres.
    pub radius: f32,
}

#[derive(Clone, Copy)]
struct Corner {
    at: Vec3,
    uv: Vec2,
}

impl Corner {
    fn between(self, other: Self) -> Self {
        Self { at: (self.at + other.at) * 0.5, uv: (self.uv + other.uv) * 0.5 }
    }
}

fn axis(place: &Place) -> Vec3 {
    let out = match place.left {
        true => Vec3::Y,
        false => Vec3::NEG_Y,
    };
    match place.end {
        End::Front => (Vec3::X + out * 0.6).normalize(),
        End::Rear => (Vec3::NEG_X + out * 0.6).normalize(),
        End::Side => out,
    }
}

/// How much of the paint `p` is the lens that was asked for.
pub(super) fn passes(paint: Paint, p: &[u8]) -> bool {
    let [r, g, b] = [p[0], p[1], p[2]].map(|c| f32::from(c) / 255.0);
    match paint {
        Paint::Any => true,
        // Amber lens art, not the red or the clear part beside it.
        Paint::Amber => r > 0.38 && g > 0.28 * r && g < 0.72 * r && b < 0.45 * g + 0.03,
        // A bright amber is much redder than it is green, too.
        Paint::Red => r > 0.20 && r > 1.8 * g.max(b) && !passes(Paint::Amber, p),
        Paint::Clear => r.max(g).max(b) - r.min(g).min(b) < 0.18 && r > 0.22,
    }
}

struct Block {
    key: (u32, u32, u32),
    pixels: [[u8; 4]; 16],
}

/// Nearby samples of a lamp tend to hit the same few blocks. Keep a small cache for
/// this car so a few points on its body don't require decoding a full paint sheet.
#[derive(Default)]
pub(super) struct Art {
    blocks: [Option<Block>; 32],
    plain: HashMap<u32, Option<Vec<u8>>>,
}

impl Art {
    /// The picture's colour at `uv`; `None` for one that cannot be read.
    pub fn colour(&mut self, texture: &Texture, uv: Vec2) -> Option<[u8; 4]> {
        let (w, h) = (texture.width as usize, texture.height as usize);
        if w == 0 || h == 0 {
            return None;
        }
        let x = ((uv.x.rem_euclid(1.0) * w as f32) as usize).min(w - 1);
        let y = ((uv.y.rem_euclid(1.0) * h as f32) as usize).min(h - 1);
        if texture.format.block_bytes().is_some() {
            let (bx, by) = (x / 4, y / 4);
            let key = (texture.name_hash, bx as u32, by as u32);
            // An odd row stride spreads adjacent rows over different slots. Only a full key match can hit.
            let index = (bx + 7 * by) % self.blocks.len();
            let slot = &mut self.blocks[index];
            if slot.as_ref().is_none_or(|block| block.key != key) {
                let pixels = blackbox_tpk::decode_dxt_block(texture, bx as u32, by as u32)?;
                *slot = Some(Block { key, pixels });
            }
            return Some(slot.as_ref()?.pixels[(y % 4) * 4 + x % 4]);
        }
        let pixels =
            self.plain.entry(texture.name_hash).or_insert_with(|| blackbox_tpk::decode_rgba8(texture)).as_ref()?;
        pixels.get((y * w + x) * 4..)?.get(..4)?.try_into().ok()
    }
}

/// Visits the triangles of every placed solid in the car model's frame, each with its picture. `None` is a lamp
/// whose picture the car does not bring.
pub(super) fn triangles<'a>(model: &'a CarModel, mut visit: impl FnMut([Vec3; 3], [Vec2; 3], Option<&'a Texture>)) {
    for placement in &model.placements {
        let Some(solid) = model.solids.get(&placement.solid) else { continue };
        for group in &solid.groups {
            let art = group
                .diffuse_texture(solid)
                .and_then(|hash| model.textures.get(&model.swaps.resolve(hash)).or_else(|| model.textures.get(&hash)));
            let start = group.first_index as usize;
            let Some(indices) = solid.indices.get(start..start + group.num_indices as usize) else { continue };
            for tri in indices.as_chunks::<3>().0 {
                let vertex = |i: u16| solid.vertices.get(group.base_vertex as usize + usize::from(i));
                let [Some(a), Some(b), Some(c)] = tri.map(vertex) else { continue };
                let at = [a, b, c].map(|v| placement.transform.transform_point3(Vec3::from_array(v.position)));
                visit(at, [a, b, c].map(|v| Vec2::from_array(v.uv)), art);
            }
        }
    }
}

/// The lens at `place`; `None` when the car has no such paint there.
pub(super) fn cut(model: &CarModel, art: &mut Art, place: &Place) -> Option<Lens> {
    let (centre, half) = (Vec3::from_array(place.at), Vec3::from_array(place.size) * 0.5);
    let axis = axis(place);
    let mut lens = Lens::default();
    let mut area = 0.0;
    triangles(model, |at, uv, texture| {
        let [a, b, c] = at;
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let outside = (a.min(b).min(c) - centre).cmpgt(half).any() || (a.max(b).max(c) - centre).cmplt(-half).any();
        if outside || normal.dot(axis).abs() < 0.12 {
            return;
        }
        // A lens may be wound either way; the light goes out of the car.
        let normal = normal * normal.dot(axis).signum();
        let mut level = |corner: Corner| {
            let inside = depth(place, corner.at - centre, half);
            let edge = (inside / EDGE + 0.5).clamp(0.0, 1.0);
            if edge == 0.0 {
                return 0.0;
            }
            match texture.and_then(|texture| art.colour(texture, corner.uv)) {
                None if place.paint == Paint::Any => edge,
                Some(colour) if passes(place.paint, &colour) => {
                    let bright = colour[..3].iter().map(|c| f32::from(*c)).fold(0.0, f32::max) / 255.0;
                    edge * (0.55 + 0.45 * bright)
                }
                _ => 0.0,
            }
        };
        let mut open = vec![(std::array::from_fn::<_, 3, _>(|i| Corner { at: at[i], uv: uv[i] }), 0)];
        while let Some((corners, cuts)) = open.pop() {
            let [a, b, c] = corners;
            let sides = [a.at.distance(b.at), b.at.distance(c.at), c.at.distance(a.at)];
            let longest = sides[0].max(sides[1]).max(sides[2]);
            if longest > PIECE && cuts < MOST_CUTS * 2 {
                // Halve the longest side.
                let (p, q, r) = match sides.iter().position(|side| *side == longest) {
                    Some(0) => (a, b, c),
                    Some(1) => (b, c, a),
                    _ => (c, a, b),
                };
                let middle = p.between(q);
                for half_corners in [[p, middle, r], [middle, q, r]] {
                    if near(&half_corners, centre, half) {
                        open.push((half_corners, cuts + 1));
                    }
                }
                continue;
            }
            let levels = corners.map(&mut level);
            let lit = levels.iter().sum::<f32>() / 3.0;
            if lit <= 0.0 {
                continue;
            }
            let share = (b.at - a.at).cross(c.at - a.at).length() * 0.5 * lit;
            area += share;
            lens.centre += (a.at + b.at + c.at) / 3.0 * share;
            lens.direction += normal * share;
            lens.points.extend(corners.iter().zip(levels).map(|(corner, level)| Point { at: corner.at, level }));
        }
    });
    if area < LEAST_AREA || lens.points.len() > MOST_PIECES * 3 {
        return None;
    }
    lens.centre /= area;
    lens.direction = lens.direction.normalize_or(axis);
    lens.radius = (area / std::f32::consts::PI).sqrt();
    Some(lens)
}

/// How far inside the outline of the lens a point is, metres; below 0 outside it. `from` is the point as seen from the middle.
fn depth(place: &Place, from: Vec3, half: Vec3) -> f32 {
    let inside = (half - from.abs()).min_element();
    if place.shape == Shape::Box {
        return inside;
    }
    let share = from / half;
    let (across, width) = match place.end {
        End::Side => (share.x, half.x),
        End::Front | End::Rear => (share.y, half.y),
    };
    inside.min((1.0 - across.hypot(share.z)) * width.min(half.z))
}

/// Whether the box round a triangle touches the box of the place.
fn near(corners: &[Corner; 3], centre: Vec3, half: Vec3) -> bool {
    let [a, b, c] = corners.map(|corner| corner.at - centre);
    a.min(b).min(c).cmple(half).all() && a.max(b).max(c).cmpge(-half).all()
}

#[cfg(test)]
mod tests {
    use nfsmw_data::car::indicators::Colour;

    use super::*;

    #[test]
    fn wrapped_lamp_samples_match_full_decodes_across_cache_collisions() {
        let make = |name_hash, seed| Texture {
            name: String::new(),
            name_hash,
            width: 16,
            height: 8,
            mip_levels: 1,
            format: blackbox_tpk::PixelFormat::Dxt5,
            compression_type: 0,
            alpha_usage: blackbox_tpk::AlphaUsage::None,
            alpha_sorting: false,
            alpha_blend: 0,
            flags: 0,
            tilable_uv: 0,
            data: (0..128).map(|i| (i * 13 + seed) as u8).collect(),
            palette: Vec::new(),
        };
        let textures = [make(1, 23), make(2, 87)];
        let pixels = textures.each_ref().map(|t| blackbox_tpk::decode_rgba8(t).unwrap());
        let mut art = Art::default();
        for y in 0..8 {
            for x in 0..16 {
                let uv = Vec2::new(x as f32 / 16.0 - 1.0, y as f32 / 8.0 + 1.0);
                let start = (y * 16 + x) * 4;
                for i in [0, 0, 1, 0] {
                    assert_eq!(art.colour(&textures[i], uv).unwrap(), pixels[i][start..start + 4]);
                }
            }
        }
    }

    #[test]
    fn a_round_lens_leaves_the_corners_of_its_box_dark() {
        let place = |end, shape| Place {
            left: true,
            end,
            at: [0.0; 3],
            size: [0.2; 3],
            colour: Colour::Amber,
            paint: Paint::Any,
            shape,
        };
        let half = Vec3::splat(0.1);
        let corner = Vec3::new(0.0, 0.09, 0.09);
        assert!(depth(&place(End::Front, Shape::Box), corner, half) > 0.0);
        assert!(depth(&place(End::Front, Shape::Round), corner, half) < 0.0);
        assert!(depth(&place(End::Side, Shape::Round), corner, half) > 0.0, "seen from the side it is at the top");
        assert!(depth(&place(End::Rear, Shape::Round), Vec3::ZERO, half) > 0.09);
    }

    #[test]
    fn the_paints_are_told_apart() {
        let all = [
            (Paint::Amber, vec![[230, 120, 20, 255], [150, 80, 10, 255]]),
            (Paint::Red, vec![[200, 20, 20, 255], [90, 12, 14, 255]]),
            (Paint::Clear, vec![[240, 240, 235, 255], [120, 118, 110, 255]]),
        ];
        for (paint, own) in &all {
            for (other, colours) in &all {
                for colour in colours {
                    assert_eq!(passes(*paint, colour), paint == other, "{paint:?} {colour:?}");
                }
            }
            assert!(own.iter().all(|colour| passes(Paint::Any, colour)));
        }
        assert!(!passes(Paint::Amber, &[240, 200, 20, 255]), "a yellow body is not a lens");
    }
}
