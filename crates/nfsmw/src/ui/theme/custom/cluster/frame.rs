//! Where the gauge sits: a round dial in the bottom-right corner of the content box, as large as the minimap in the other
//! corner (`dial.rs`). Its parts are placed on it in dial units from its middle, x right and y down. The dial grows as
//! one piece with the HUD scale and `[custom_hud] text_size`, so its parts never drift apart.

use blackbox_ui::Rect;
use glam::Vec2;

use super::super::dial::{RADIUS, way};
use super::super::layout::{Anchor, HudBox};

/// The advanced row at text size 1: the most it may take across, its height, its text, and the room under it.
pub const ADVANCED_WIDTH: f32 = 214.0;
pub const ADVANCED_ROW: f32 = 13.0;
pub const ADVANCED_TEXT: f32 = 11.0;
const ADVANCED_GAP: f32 = 7.0;

/// `text_size`, or 1 when it is not a positive number.
fn sane(text_size: f32) -> f32 {
    match text_size.is_finite() && text_size > 0.0 {
        true => text_size,
        false => 1.0,
    }
}

/// The gauge's height at scale 1 without the advanced row or with it, for what stacks over it.
pub fn height(text_size: f32, advanced: bool) -> f32 {
    let rows = match advanced {
        true => 2.0 * RADIUS + ADVANCED_GAP + ADVANCED_ROW,
        false => 2.0 * RADIUS,
    };
    rows * sane(text_size)
}

/// The gauge placed for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    hud: HudBox,
    pub text_size: f32,
}

impl Frame {
    /// The gauge in `hud` at `[custom_hud] text_size` `text_size`.
    pub fn new(hud: HudBox, text_size: f32) -> Self {
        Self { hud, text_size: sane(text_size) }
    }

    /// A dial unit in canvas units.
    pub fn unit(&self) -> f32 {
        self.hud.scale() * self.text_size
    }

    /// The dial's middle, in canvas units: its ring touches the safe area's right and bottom.
    pub fn centre(&self) -> Vec2 {
        let (right, bottom) = self.hud.point(Anchor::BottomRight);
        Vec2::new(right, bottom) - Vec2::splat(RADIUS * self.unit())
    }

    /// The point `radius` dial units out at `degrees` (clockwise from the top), in canvas units.
    pub fn at(&self, degrees: f32, radius: f32) -> Vec2 {
        self.centre() + way(degrees) * radius * self.unit()
    }

    /// The rectangle `size` dial units large round the place `(x, y)` from the dial's middle.
    pub fn cell(&self, (x, y): (f32, f32), (w, h): (f32, f32)) -> Rect {
        let (at, u) = (self.centre(), self.unit());
        Rect::new(at.x + x * u, at.y + y * u, w * u, h * u)
    }

    /// The advanced row's cell from `x` (at scale 1, from the row's left edge), `w` wide.
    pub fn advanced(&self, x: f32, w: f32) -> Rect {
        let up = (2.0 * RADIUS + ADVANCED_GAP) * self.text_size;
        let size = (w, ADVANCED_ROW * self.text_size);
        self.hud.place(Anchor::BottomRight, (x + w - ADVANCED_WIDTH, -up), size)
    }
}
