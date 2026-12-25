//! Where the cluster sits: a leaning panel in the bottom-right corner of the content box, closed by a slash at its outer
//! side. Its parts are placed on it as if it stood upright, in panel units from its top left, and lean with it. The panel
//! grows as one piece with the HUD scale and `[custom_hud] text_size`, so its parts never drift apart.

use blackbox_ui::Rect;

use super::super::layout::{Anchor, HudBox};
use super::super::parts::{SLASH_ROOM, edges};
use super::super::shape::{LEAN, leaned};

/// The panel's width and height, in panel units.
pub const PANEL: (f32, f32) = (164.0, 86.0);
/// The advanced row at text size 1: the most it may take across, its height, its text, and the room under it.
pub const ADVANCED_WIDTH: f32 = 214.0;
pub const ADVANCED_ROW: f32 = 15.0;
pub const ADVANCED_TEXT: f32 = 11.0;
const ADVANCED_GAP: f32 = 4.0;

/// `text_size`, or 1 when it is not a positive number.
fn sane(text_size: f32) -> f32 {
    match text_size.is_finite() && text_size > 0.0 {
        true => text_size,
        false => 1.0,
    }
}

/// The cluster's height at scale 1 without the advanced row or with it, for what stacks over it.
pub fn height(text_size: f32, advanced: bool) -> f32 {
    let rows = match advanced {
        true => PANEL.1 + ADVANCED_GAP + ADVANCED_ROW,
        false => PANEL.1,
    };
    rows * sane(text_size)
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

    /// A panel unit in canvas units.
    pub fn unit(&self) -> f32 {
        self.hud.scale() * self.text_size
    }

    /// The panel, in canvas units: its slash ends on the safe area's edge.
    pub fn panel(&self) -> Rect {
        let (right, bottom) = self.hud.point(Anchor::BottomRight);
        let (w, h) = (PANEL.0 * self.unit(), PANEL.1 * self.unit());
        let right = right - SLASH_ROOM * self.hud.scale() - LEAN * h / 2.0;
        Rect::new(right - w / 2.0, bottom - h / 2.0, w, h)
    }

    /// The rectangle from `(x0, y0)` to `(x1, y1)` on the upright panel, moved to where it is on the leaning one.
    pub fn cell(&self, (x0, y0): (f32, f32), (x1, y1): (f32, f32)) -> Rect {
        let (panel, u) = (self.panel(), self.unit());
        let (left, top) = (panel.min_x(), panel.min_y());
        leaned(edges(left + x0 * u, top + y0 * u, left + x1 * u, top + y1 * u), panel.y)
    }

    /// The advanced row's cell from `x` (at scale 1, from the row's left edge), `w` wide.
    pub fn advanced(&self, x: f32, w: f32) -> Rect {
        let up = (PANEL.1 + ADVANCED_GAP) * self.text_size;
        let size = (w, ADVANCED_ROW * self.text_size);
        self.hud.place(Anchor::BottomRight, (x + w - ADVANCED_WIDTH, -up), size)
    }
}
