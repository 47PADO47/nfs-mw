//! The Custom look's shapes: leaning slabs, smooth gradients, chevrons and tinted textures, as draw nodes.
//!
//! The look has one angle. Everything that is not type or a hairline leans by [`LEAN`], the same lean the display face
//! is drawn with, so a row, its label and the light that sweeps over it move as one piece.
//!
//! The presenter draws plain quads, without smoothing their edges, so a slab carries its own: a feather [`FEATHER`]
//! wide on each leaning side, fading to nothing. A gradient is one quad with a colour per corner, so it has no steps.
//!
//! Colours come in already faded (`tokens::fade`): a shape does not read the skin.

use blackbox_ui::{Component, DEFAULT_Z, DrawList, LayoutCx, NodeKind, Rect, UiNode};
use glam::{Mat4, Vec2, Vec3, Vec4};

use super::art;

/// How far a leaning shape's top is shifted right of its bottom, as a share of its height. The display face's lean.
pub const LEAN: f32 = 0.18;
/// The soft edge of a leaning side, canvas units: about a pixel at 1080 lines.
pub const FEATHER: f32 = 0.5;

/// A colour `[r, g, b, a]`.
pub type Rgba = [u8; 4];

/// The nodes of one or more shapes, laid out when they are made.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    nodes: Vec<UiNode>,
    z: f32,
    lean: f32,
}

impl Component for Shape {
    /// A shape is laid out as it is made, so there is nothing to place here.
    fn layout(&mut self, _cx: &LayoutCx<'_>, _bounds: Rect) {}

    fn build(&self, out: &mut DrawList) {
        out.reserve(self.nodes.len());
        for node in &self.nodes {
            out.push(node.clone());
        }
    }
}

impl Shape {
    /// An empty group of leaning shapes at the default depth.
    pub fn new() -> Self {
        Self { nodes: Vec::new(), z: DEFAULT_Z, lean: LEAN }
    }

    /// The shapes added after this stand upright.
    pub fn upright(self) -> Self {
        Self { lean: 0.0, ..self }
    }

    /// The shapes added after this lean by `lean` of their height: steeper than the look's own angle for a small bar.
    pub fn leaning(self, lean: f32) -> Self {
        Self { lean, ..self }
    }

    /// The shapes added after this are at depth `z`. A lower `z` draws on top.
    pub fn at_depth(self, z: f32) -> Self {
        Self { z, ..self }
    }

    /// Whether nothing was added.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// A slab over `rect` in one colour, leaning about its middle, with soft sides.
    pub fn slab(self, rect: Rect, colour: Rgba) -> Self {
        self.shaded(rect, [colour; 2])
    }

    /// A slab whose colour runs from `left` to `right`.
    pub fn shaded(mut self, rect: Rect, [left, right]: [Rgba; 2]) -> Self {
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return self;
        }
        if self.lean == 0.0 {
            self.gradient(rect, [left, right, right, left]);
            return self;
        }
        let feather = FEATHER.min(rect.w / 4.0);
        let core = Rect::new(rect.x, rect.y, rect.w - feather, rect.h);
        self.gradient(core, [left, right, right, left]);
        let side = |x: f32| Rect::new(rect.x + x * rect.w / 2.0, rect.y, feather, rect.h);
        self.piece(side(-1.0), [clear(left), left, left, clear(left)], 0, FULL);
        self.piece(side(1.0), [right, clear(right), clear(right), right], 0, FULL);
        self
    }

    /// A quad over `rect` with a colour per corner, clockwise from the top left.
    pub fn blend(mut self, rect: Rect, corners: [Rgba; 4]) -> Self {
        self.gradient(rect, corners);
        self
    }

    /// `rect` running from `from` at its left to `to` at its right.
    pub fn across(self, rect: Rect, from: Rgba, to: Rgba) -> Self {
        self.blend(rect, [from, to, to, from])
    }

    /// `rect` running from `from` at its top to `to` at its bottom.
    pub fn down(self, rect: Rect, from: Rgba, to: Rgba) -> Self {
        self.blend(rect, [from, from, to, to])
    }

    /// The texture `key` over `rect`, tinted.
    pub fn texture(self, key: u32, rect: Rect, tint: Rgba) -> Self {
        self.part_of(key, rect, FULL, [tint; 4])
    }

    /// The part `uv` of the texture `key` over `rect`, tinted by corner.
    pub fn part_of(mut self, key: u32, rect: Rect, uv: [f32; 4], corners: [Rgba; 4]) -> Self {
        self.piece(rect, corners, key, uv);
        self
    }

    /// A round light of `colour` centred on `at`, reaching `reach` canvas units each way.
    pub fn light(self, at: (f32, f32), reach: (f32, f32), colour: Rgba) -> Self {
        let lean = self.lean;
        let drawn = Self { lean: 0.0, ..self };
        let lit = drawn.texture(art::GLOW, Rect::new(at.0, at.1, 2.0 * reach.0, 2.0 * reach.1), colour);
        Self { lean, ..lit }
    }

    /// `rect` in `colour`, running out to nothing over `reach` canvas units at the sides and above and below: a ground with
    /// no edge. It is the round light in nine parts, its middle stretched over `rect`.
    pub fn soft(mut self, rect: Rect, reach: (f32, f32), colour: Rgba) -> Self {
        let columns = nine(rect.x, rect.w, reach.0);
        let rows = nine(rect.y, rect.h, reach.1);
        for (x, w, u) in columns {
            for (y, h, v) in rows {
                self.piece(Rect::new(x, y, w, h), [colour; 4], art::GLOW, [u[0], v[0], u[1], v[1]]);
            }
        }
        self
    }

    /// A chevron `height` high centred on `at`, its arms `stroke` thick, pointing right (`way` 1) or left (`way` -1).
    pub fn chevron(mut self, at: (f32, f32), height: f32, stroke: f32, way: f32, colour: Rgba) -> Self {
        let half = height / 2.0;
        let reach = half * 0.78 * way;
        // Two arms, each a parallelogram as wide as the stroke whose ends are level, meeting at the tip.
        for down in [-1.0_f32, 1.0] {
            let (from, to) = (Vec2::new(at.0 - reach / 2.0, at.1 + down * half), Vec2::new(at.0 + reach / 2.0, at.1));
            let middle = (from + to) / 2.0;
            let run = (to.x - from.x) * (to.y - from.y).signum();
            let arm = Rect::new(middle.x, middle.y, stroke, half);
            for (offset, width, corners) in feathered(stroke, colour) {
                let world = Mat4::from_cols(
                    Vec4::new(width, 0.0, 0.0, 0.0),
                    Vec4::new(run, half, 0.0, 0.0),
                    Vec4::Z,
                    Vec4::new(arm.x + offset, arm.y, self.z, 1.0),
                );
                self.nodes.push(node(world, self.z, corners, 0, FULL));
            }
        }
        self
    }

    /// A tile centred on `at`, `width` wide across `along` and as long as `along` is, with soft sides and ends whichever
    /// way it points: a tick of a dial.
    pub fn tile(mut self, at: Vec2, along: Vec2, width: f32, colour: Rgba) -> Self {
        let long = along.length();
        if long <= 0.0 || width <= 0.0 || colour[3] == 0 {
            return self;
        }
        let (down, across) = (along / long, Vec2::new(along.y, -along.x) / -long);
        let soft = FEATHER.min(width / 3.0).min(long / 3.0);
        let gone = clear(colour);
        let (w, l) = (width - soft, long - soft);
        let parts = [
            (Vec2::ZERO, w, l, [colour; 4]),
            (-across * width / 2.0, soft, l, [gone, colour, colour, gone]),
            (across * width / 2.0, soft, l, [colour, gone, gone, colour]),
            (-down * long / 2.0, w, soft, [gone, gone, colour, colour]),
            (down * long / 2.0, w, soft, [colour, colour, gone, gone]),
        ];
        for (offset, w, l, corners) in parts {
            let world = Mat4::from_cols(
                (across * w).extend(0.0).extend(0.0),
                (down * l).extend(0.0).extend(0.0),
                Vec4::Z,
                (at + offset).extend(self.z).extend(1.0),
            );
            self.nodes.push(node(world, self.z, corners, 0, FULL));
        }
        self
    }

    /// Everything added so far and everything in `other`, drawn after it.
    pub fn and(mut self, other: Shape) -> Self {
        self.nodes.extend(other.nodes);
        self
    }

    fn gradient(&mut self, rect: Rect, corners: [Rgba; 4]) {
        self.piece(rect, corners, 0, FULL);
    }

    /// One quad over `rect`, leaning about its own middle. `_pivot` is where the shape it belongs to is centred: every
    /// piece of a shape has the shape's height, so leaning each about its middle leans them all as one.
    fn piece(&mut self, rect: Rect, corners: [Rgba; 4], texture: u32, uv: [f32; 4]) {
        if rect.w <= 0.0 || rect.h <= 0.0 || corners.iter().all(|corner| corner[3] == 0) {
            return;
        }
        let world = Mat4::from_cols(
            Vec4::new(rect.w, 0.0, 0.0, 0.0),
            Vec4::new(-self.lean * rect.h, rect.h, 0.0, 0.0),
            Vec4::Z,
            Vec3::new(rect.x, rect.y, self.z).extend(1.0),
        );
        self.nodes.push(node(world, self.z, corners, texture, uv));
    }
}

/// A whole texture.
const FULL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// The three parts of a soft ground along one axis: each part's middle, its length, and where it is in the light. The
/// core is the light's very middle.
fn nine(middle: f32, length: f32, reach: f32) -> [(f32, f32, [f32; 2]); 3] {
    let out = (length + reach) / 2.0;
    [(middle - out, reach, [0.0, 0.5]), (middle, length, [0.5, 0.5]), (middle + out, reach, [0.5, 1.0])]
}

/// `colour` with no alpha: what an edge fades to, so the fade does not darken on its way out.
pub fn clear([r, g, b, _]: Rgba) -> Rgba {
    [r, g, b, 0]
}

/// The three strips of an upright-ended stroke `width` wide: the core and a soft edge each side. Each is its offset from
/// the stroke's middle, its width and its corner colours.
fn feathered(width: f32, colour: Rgba) -> [(f32, f32, [Rgba; 4]); 3] {
    let feather = FEATHER.min(width / 3.0);
    let gone = clear(colour);
    [
        (0.0, width - feather, [colour; 4]),
        (-width / 2.0, feather, [gone, colour, colour, gone]),
        (width / 2.0, feather, [colour, gone, gone, colour]),
    ]
}

fn node(world: Mat4, z: f32, corners: [Rgba; 4], texture: u32, uv: [f32; 4]) -> UiNode {
    let even = corners.iter().all(|corner| *corner == corners[0]);
    let (colour, corner_colours) = match even {
        true => (corners[0], None),
        false => ([255; 4], Some(corners)),
    };
    UiNode {
        kind: NodeKind::Image { texture, uv, mask: None, mask_rotation: [0.5, 0.5, 0.0], mask_uv: FULL },
        colour,
        world_colour: colour,
        corner_colours,
        world,
        z,
        visible: true,
        ..UiNode::default()
    }
}

/// `a` moved towards `b` by `t` (0 to 1), channel by channel, alpha included.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = match t.is_nan() {
        true => 0.0,
        false => t.clamp(0.0, 1.0),
    };
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8)
}

/// How a movement that starts `age` seconds ago and takes `duration` has gone, 0 to 1: fast at first, settling at the
/// end. A movement with no length is done.
pub fn ease_out(age: f32, duration: f32) -> f32 {
    1.0 - (1.0 - super::tokens::ramp(age, duration)).powi(3)
}

/// As [`ease_out`], but it passes its end by a little and comes back: something with weight arriving.
pub fn ease_back(age: f32, duration: f32) -> f32 {
    let t = super::tokens::ramp(age, duration) - 1.0;
    let over = 1.35;
    1.0 + (over + 1.0) * t.powi(3) + over * t * t
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = [255, 0, 0, 200];

    fn drawn(shape: &Shape) -> Vec<UiNode> {
        let mut out = DrawList::new();
        shape.build(&mut out);
        out.iter().cloned().collect()
    }

    #[test]
    fn a_slab_leans_and_fades_at_both_sides() {
        let nodes = drawn(&Shape::new().slab(Rect::new(10.0, 20.0, 100.0, 30.0), RED));
        assert_eq!(nodes.len(), 3, "the core and two soft sides");
        let corner = |n: &UiNode, x: f32, y: f32| (n.world * Vec4::new(x, y, 0.0, 1.0)).truncate();
        let core = &nodes[0];
        assert!((corner(core, 0.0, -0.5).x - corner(core, 0.0, 0.5).x - LEAN * 30.0).abs() < 1e-3, "the top is right");
        let ends = nodes[1].corner_colours.expect("a soft side");
        assert_eq!((ends[0][3], ends[1][3]), (0, 200));
    }

    #[test]
    fn an_upright_slab_is_one_quad_and_an_empty_or_clear_one_none() {
        assert_eq!(drawn(&Shape::new().upright().slab(Rect::new(0.0, 0.0, 9.0, 9.0), RED)).len(), 1);
        assert!(Shape::new().slab(Rect::new(0.0, 0.0, 0.0, 9.0), RED).is_empty());
        assert!(Shape::new().slab(Rect::new(0.0, 0.0, 9.0, 9.0), clear(RED)).is_empty());
    }

    #[test]
    fn a_soft_ground_covers_its_rectangle_and_runs_out_past_it() {
        let nodes = drawn(&Shape::new().soft(Rect::new(0.0, 0.0, 100.0, 20.0), (30.0, 10.0), [0, 0, 0, 90]));
        assert_eq!(nodes.len(), 9);
        let left = nodes.iter().map(|node| node.world.w_axis.x - node.world.x_axis.x / 2.0).fold(0.0, f32::min);
        assert_eq!(left, -80.0, "half the rectangle and the reach");
    }

    #[test]
    fn a_chevron_points_the_way_it_is_told() {
        let tip = |way: f32| {
            let nodes = drawn(&Shape::new().chevron((0.0, 0.0), 10.0, 2.0, way, RED));
            assert_eq!(nodes.len(), 6, "two arms of three strips");
            // The upper arm's lower end is the tip.
            (nodes[0].world * Vec4::new(0.0, 0.5, 0.0, 1.0)).x
        };
        assert!(tip(1.0) > 0.0 && tip(-1.0) < 0.0);
    }

    #[test]
    fn the_easings_start_at_nothing_and_arrive() {
        for ease in [ease_out, ease_back] {
            assert!(ease(0.0, 0.2).abs() < 1e-5);
            assert!((ease(0.2, 0.2) - 1.0).abs() < 1e-5 && (ease(9.0, 0.2) - 1.0).abs() < 1e-5);
            assert_eq!(ease(0.0, 0.0), 1.0, "no length: done");
        }
        assert!((1..10).any(|i| ease_back(i as f32 * 0.02, 0.2) > 1.0), "it passes its end");
    }
}
