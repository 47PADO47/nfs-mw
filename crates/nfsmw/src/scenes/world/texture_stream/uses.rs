//! Where the streamed textures are worn in a tile.

use std::collections::HashMap;

use blackbox_scene::Aabb;

use super::{TexelSpan, TextureStream};

/// Objects closer together than this, in metres, count as one place.
const CELL: f32 = 64.0;
/// Triangles of one material differ in how far they stretch its texture; this covers most that stretch it more than the mean.
const STRETCH: f32 = 1.3;

/// A place where a streamed texture is worn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Use {
    /// The texture, as its place in the stream.
    pub(super) item: usize,
    min: [f32; 2],
    max: [f32; 2],
    /// The metres a texel of the coarse texture covers here.
    pub(super) texel: f32,
}

impl Use {
    /// The metres on the map from the nearest of `centres`, 0 inside.
    pub(super) fn distance(&self, centres: &[[f32; 2]]) -> f32 {
        let outside = |at: f32, axis: usize| (self.min[axis] - at).max(at - self.max[axis]).max(0.0);
        centres.iter().map(|&[x, y]| outside(x, 0).hypot(outside(y, 1))).fold(f32::INFINITY, f32::min)
    }
}

/// The uses of the objects of a tile. Each object is its bounds, how much its placement enlarges it and its models; `spans_of` knows
/// the models' texture spans.
pub fn uses<'a, M: Iterator<Item = u32>>(
    stream: &TextureStream,
    objects: impl Iterator<Item = (Aabb, f32, M)>,
    spans_of: impl Fn(u32) -> Option<&'a [TexelSpan]>,
) -> Vec<Use> {
    let mut places: HashMap<(usize, [i32; 2]), Use> = HashMap::new();
    if stream.items.is_empty() {
        return Vec::new();
    }
    for (bounds, scale, models) in objects {
        let (min, max) = ([bounds.min.x, bounds.min.y], [bounds.max.x, bounds.max.y]);
        let cell = std::array::from_fn(|axis| ((min[axis] + max[axis]) * 0.5 / CELL).floor() as i32);
        for span in models.filter_map(&spans_of).flat_map(|spans| spans.iter()) {
            let Some((item, texel)) = stream.texel(span.texture, span.metres) else { continue };
            let here = Use { item, min, max, texel: texel * scale * STRETCH };
            let place = places.entry((item, cell)).or_insert(here);
            for axis in 0..2 {
                place.min[axis] = place.min[axis].min(min[axis]);
                place.max[axis] = place.max[axis].max(max[axis]);
            }
            place.texel = place.texel.max(here.texel);
        }
    }
    places.into_values().collect()
}
