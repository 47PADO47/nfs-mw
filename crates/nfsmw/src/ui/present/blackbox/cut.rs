//! Cutting a quad to a leaning rectangle (`UiNode::clip`): the polygon left of it, with the picture's place and the tint
//! at each new corner taken from where the side crosses. The cut is exact, so a map tile that turns inside a panel ends on
//! the panel's side at every angle.

use blackbox_ui::Leaning;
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

/// What is left of the convex polygon `corners` inside `shape`: its corners in the same order, fewer than three when
/// nothing is (Sutherland-Hodgman, one side after the other).
pub(super) fn cut(corners: [Corner; 4], shape: &Leaning) -> Vec<Corner> {
    let mut left = corners.to_vec();
    for side in 0..4 {
        let depth = |corner: &Corner| shape.depths(corner.at)[side];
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
    use blackbox_ui::Rect;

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
        let shape = Leaning::new(Rect::new(0.0, 0.0, 100.0, 60.0), 0.2);
        assert_eq!(cut(square(10.0), &shape), square(10.0));
        let far = square(10.0).map(|corner| Corner { at: corner.at + Vec2::X * 200.0, ..corner });
        assert!(cut(far, &shape).len() < 3);
    }

    #[test]
    fn a_larger_quad_becomes_the_shape_with_the_picture_in_place() {
        let shape = Leaning::new(Rect::new(0.0, 0.0, 40.0, 20.0), 0.5);
        let left = cut(square(100.0), &shape);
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
