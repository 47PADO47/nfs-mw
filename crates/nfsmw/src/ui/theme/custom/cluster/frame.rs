//! Where the cluster's dial sits: a round instrument in the bottom-right corner of the content box, with the gear's tag on
//! its open lower right. The dial is measured in dial units (its rev ring is [`RING`] of them in radius) and grows as
//! one piece with the HUD scale and `[custom_hud] text_size`, so its parts never drift apart.

use blackbox_ui::Rect;
use glam::Vec2;

use super::super::layout::{Anchor, HudBox};

/// The outer radius of the rev ring, and of the arcs round it.
pub const RING: f32 = 46.0;
pub const OUTER: f32 = 55.0;
/// The room under the dial's middle: the arcs are open at the foot, so only the face reaches down there.
const FOOT: f32 = RING + 2.0;
/// The advanced row at text size 1: its width, height, text, and the room between it and the dial.
pub const ADVANCED_WIDTH: f32 = 198.0;
pub const ADVANCED_ROW: f32 = 12.0;
pub const ADVANCED_TEXT: f32 = 11.0;
const ADVANCED_GAP: f32 = 7.0;

/// `text_size`, or 1 when it is not a positive number.
fn sane(text_size: f32) -> f32 {
    match text_size.is_finite() && text_size > 0.0 {
        true => text_size,
        false => 1.0,
    }
}

/// The dial's height at HUD scale 1.
fn dial_height(text_size: f32) -> f32 {
    (OUTER + FOOT) * sane(text_size)
}

/// The cluster's height at scale 1 without the advanced row or with it, for what stacks over it.
pub fn height(text_size: f32, advanced: bool) -> f32 {
    match advanced {
        true => dial_height(text_size) + ADVANCED_GAP + ADVANCED_ROW * sane(text_size),
        false => dial_height(text_size),
    }
}

/// The cluster placed for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    hud: HudBox,
    pub text_size: f32,
}

impl Frame {
    /// The cluster in `hud` at `[custom_hud] text_size` `text_size`.
    pub fn new(hud: HudBox, text_size: f32) -> Self {
        Self { hud, text_size: sane(text_size) }
    }

    /// A dial unit in canvas units.
    pub fn unit(&self) -> f32 {
        self.hud.scale() * self.text_size
    }

    /// The dial's middle, in canvas units.
    pub fn middle(&self) -> Vec2 {
        let (right, bottom) = self.hud.point(Anchor::BottomRight);
        Vec2::new(right - OUTER * self.unit(), bottom - FOOT * self.unit())
    }

    /// The point `radius` dial units from the middle at `degrees`, clockwise from three o'clock.
    pub fn around(&self, degrees: f32, radius: f32) -> Vec2 {
        self.middle() + Vec2::from_angle(degrees.to_radians()) * radius * self.unit()
    }

    /// The rectangle `w` by `h` whose middle is `(x, y)` from the dial's, all in dial units.
    pub fn rect(&self, (x, y): (f32, f32), (w, h): (f32, f32)) -> Rect {
        let (middle, u) = (self.middle(), self.unit());
        Rect::new(middle.x + x * u, middle.y + y * u, w * u, h * u)
    }

    /// The square `side` dial units wide round the canvas point `at`.
    pub fn square(&self, at: Vec2, side: f32) -> Rect {
        Rect::new(at.x, at.y, side * self.unit(), side * self.unit())
    }

    /// The advanced row's cell from `x` (at scale 1, from the row's left edge), `w` wide.
    pub fn advanced(&self, x: f32, w: f32) -> Rect {
        let up = dial_height(self.text_size) + ADVANCED_GAP;
        let size = (w, ADVANCED_ROW * self.text_size);
        self.hud.place(Anchor::BottomRight, (x + w - ADVANCED_WIDTH, -up), size)
    }
}
