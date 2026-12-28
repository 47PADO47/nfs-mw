//! Cutting a quad to a clip region (`UiNode::clip`): the polygon left of it, with the picture's place and the tint at each
//! new corner taken from where the edge crosses. A straight side is cut exactly and a circle along [`ROUND`] short sides,
//! so a map tile that turns inside a round map ends on the map's edge at every angle.

use std::f32::consts::TAU;

use blackbox_ui::Clip;
use glam::Vec2;

/// One corner of the polygon: where it is, its place in the picture, and its tint (premultiplied, 0 to 255).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Corner {
    pub at: Vec2,
    pub uv: [f32; 2],
    pub colour: [f32; 4],
}

impl Corner {
    /// The corner `t` of the way from `self` to `to`.
    fn towards(self, to: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            at: self.at.lerp(to.at, t),
            uv: std::array::from_fn(|i| mix(self.uv[i], to.uv[i])),
            colour: std::array::from_fn(|i| mix(self.colour[i], to.colour[i])),
        }
    }
}

/// The straight sides a circle or an ellipse is cut along: at the minimap's size they stay within a fifth of a pixel of
/// the round edge at 4K.
const ROUND: usize = 64;

/// How many sides `clip` is cut along.
fn sides(clip: &Clip) -> usize {
    match clip {
        Clip::None => 0,
        Clip::Rect(_) | Clip::Leaning(_) => 4,
        Clip::Circle { .. } | Clip::Ellipse { .. } => ROUND,
    }
}

/// How far `p` lies inside side `side` of `clip`: negative outside it.
fn depth(clip: &Clip, side: usize, p: Vec2) -> f32 {
    let round = |centre: Vec2, radii: Vec2| {
        let way = Vec2::from_angle(side as f32 / ROUND as f32 * TAU);
        1.0 - ((p - centre) / radii).dot(way)
    };
    match *clip {
        Clip::None => f32::INFINITY,
        Clip::Circle { centre, radius } => round(centre, Vec2::splat(radius)),
        Clip::Ellipse { centre, radii } => round(centre, radii),
        Clip::Rect(rect) => [p.x - rect.min_x(), rect.max_x() - p.x, p.y - rect.min_y(), rect.max_y() - p.y][side],
        Clip::Leaning(shape) => shape.depths(p)[side],
    }
}

/// What is left of the convex polygon `corners` inside `clip`: its corners in the same order, fewer than three when
/// nothing is (Sutherland-Hodgman, one side after the other).
pub(super) fn cut(corners: [Corner; 4], clip: &Clip) -> Vec<Corner> {
    let mut left = corners.to_vec();
    for side in 0..sides(clip) {
        let depth = |corner: &Corner| depth(clip, side, corner.at);
        if left.iter().all(|corner| depth(corner) >= 0.0) {
            continue;
        }
        let mut kept = Vec::with_capacity(left.len() + 1);
        for (i, corner) in left.iter().enumerate() {
            let next = &left[(i + 1) % left.len()];
            let (here, there) = (depth(corner), depth(next));
            if here >= 0.0 {
                kept.push(*corner);
            }
            if (here >= 0.0) != (there >= 0.0) {
                kept.push(corner.towards(*next, here / (here - there)));
            }
        }
        left = kept;
    }
    left
}

#[cfg(test)]
mod tests {
    use blackbox_ui::{Leaning, Rect};

    use super::*;

    fn square(half: f32) -> [Corner; 4] {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Corner {
            at: Vec2::new(x * half, y * half),
            uv: [(x + 1.0) / 2.0, (y + 1.0) / 2.0],
            colour: [x * 100.0 + 100.0; 4],
        })
    }

    #[test]
    fn a_quad_inside_is_kept_and_one_outside_goes() {
        let far = square(10.0).map(|corner| Corner { at: corner.at + Vec2::X * 200.0, ..corner });
        for clip in [
            Clip::Leaning(Leaning::new(Rect::new(0.0, 0.0, 100.0, 60.0), 0.2)),
            Clip::Rect(Rect::new(0.0, 0.0, 100.0, 60.0)),
            Clip::Circle { centre: Vec2::ZERO, radius: 50.0 },
        ] {
            assert_eq!(cut(square(10.0), &clip), square(10.0), "{clip:?}");
            assert!(cut(far, &clip).len() < 3, "{clip:?}");
        }
        assert_eq!(cut(far, &Clip::None), far);
    }

    #[test]
    fn a_larger_quad_becomes_the_circle() {
        let centre = Vec2::new(12.0, -7.0);
        let left = cut(square(100.0), &Clip::Circle { centre, radius: 50.0 });
        assert_eq!(left.len(), ROUND);
        for corner in &left {
            assert!(((corner.at - centre).length() - 50.0).abs() < 0.1, "{corner:?}");
            assert!((Vec2::from(corner.uv) - (corner.at / 100.0 + Vec2::ONE) / 2.0).length() < 1e-4, "{corner:?}");
        }
    }

    #[test]
    fn a_larger_quad_becomes_the_shape_with_the_picture_in_place() {
        let shape = Leaning::new(Rect::new(0.0, 0.0, 40.0, 20.0), 0.5);
        let left = cut(square(100.0), &Clip::Leaning(shape));
        assert_eq!(left.len(), 4);
        for corner in &left {
            assert!(shape.depths(corner.at).iter().all(|depth| *depth > -1e-3), "{corner:?}");
            let expected = (corner.at / 100.0 + Vec2::ONE) / 2.0;
            assert!((Vec2::from(corner.uv) - expected).length() < 1e-4, "{corner:?}");
            assert!((corner.colour[0] - (corner.at.x + 100.0)).abs() < 1e-2, "{corner:?}");
        }
        assert!(left.iter().any(|corner| (corner.at - Vec2::new(25.0, -10.0)).length() < 1e-3), "the leaning corner");
    }
}
