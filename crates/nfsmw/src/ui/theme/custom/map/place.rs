//! Where the map sits and what shape it has ([`Area`]).
//!
//! - **On the screen** (`Spot::Screen`): a wide field at the top centre with soft edges, over the road ahead. It starts
//!   on the safe area's top and is held back at the sides where the top columns need the room ([`SIDE_RESERVE`]), down
//!   to [`MIN_HALF_WIDTH`]. The world shows through it, so nothing makes room for it.
//! - **In the corner** (`Spot::Corner`): a round map in the bottom-left corner of the safe area, as large as the gauge in the
//!   other corner (`dial.rs`), with a ring round it (`backdrop.rs`). Its edge is sharp. The other bottom-left elements stack
//!   above it ([`cleared`]).
//!
//! **The car's place.** North-up, and always in the corner, the car is in the middle. On the screen with the heading up it
//! sits towards the bottom, so most of the map is what lies ahead; how far down is the overlay's (`Overlay::car_drop`).

use blackbox_ui::{Clip, Rect};
use glam::Vec2;

use super::modes::{Overlay, Spot};
use super::route::ROUTE_WIDTH;
use crate::settings::hud::HudSettings;
use crate::ui::theme::custom::dial::RADIUS;
use crate::ui::theme::custom::layout::{Anchor, HudBox};

/// The widest of the top-left and top-right columns at scale 1, canvas units, and the room between them and the map.
pub const SIDE_RESERVE: f32 = 178.0;
pub const SIDE_GAP: f32 = 6.0;
/// The room between the corner map and what stacks over it, canvas units.
pub const CORNER_GAP: f32 = 8.0;
/// The narrowest half-width the on-screen map is squeezed to, canvas units.
pub const MIN_HALF_WIDTH: f32 = 90.0;
/// The soft edge of the open field, as a share of the smaller half-size, and the route's as a share of that: the route
/// stays bright almost to the edge, and starts bright at the car.
const FIELD_FADE: f32 = 0.42;
const ROUTE_FADE: f32 = 0.35;
/// How far inside the corner map's edge its lines and marks begin to go, canvas units at scale 1.
const CORNER_FADE: f32 = 3.0;
/// How far inside the edge a mark that must stay in view is held, as a share of the smaller half-size: on the field, and in
/// the corner, where its icon has to fit.
const FIELD_PIN: f32 = 0.1;
const CORNER_PIN: f32 = 0.13;

/// The map's place on the canvas for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub centre: Vec2,
    /// Half the width and half the height.
    pub half: Vec2,
    /// Where the car is drawn.
    pub car: Vec2,
    /// The map's shape, what a stroke's middle stays inside so its width does not reach past that, and the width of the
    /// soft edge of the roads and marks and of the route.
    pub clip: Clip,
    pub lines: Clip,
    pub band: f32,
    pub route_band: f32,
    /// Where a pinned mark is held.
    pub inner: Clip,
}

impl Area {
    /// The place of `overlay` in `frame`, with the car low in it when the map is `heading_up`.
    pub fn of(overlay: &Overlay, frame: &HudBox, heading_up: bool) -> Self {
        let half = half_size(overlay, frame);
        let centre = match overlay.spot {
            Spot::Screen => Vec2::new(frame.content().x, frame.safe().min_y() + half.y),
            Spot::Corner => {
                let (x, y) = frame.point(Anchor::BottomLeft);
                Vec2::new(x, y) + Vec2::new(RADIUS, -RADIUS) * frame.scale()
            }
        };
        let drop = match heading_up {
            true => overlay.car_drop * half.y,
            false => 0.0,
        };
        let small = half.min_element();
        let (clip, stroke, band, route_band, pin) = match overlay.spot {
            Spot::Screen => {
                let rect = Rect::new(centre.x, centre.y, 2.0 * half.x, 2.0 * half.y);
                (Clip::Rect(rect), 0.0, FIELD_FADE * small, ROUTE_FADE * FIELD_FADE * small, FIELD_PIN)
            }
            Spot::Corner => {
                let (stroke, fade) = (ROUTE_WIDTH / 2.0 * frame.scale(), CORNER_FADE * frame.scale());
                (Clip::Circle { centre, radius: small }, stroke, fade, fade, CORNER_PIN)
            }
        };
        Self {
            centre,
            half,
            car: centre + Vec2::Y * drop,
            clip,
            lines: clip.inset(stroke).unwrap_or(clip),
            band,
            route_band,
            inner: clip.inset(pin * small).unwrap_or(clip),
        }
    }

    /// The farthest the map reaches from the car, canvas units: the roads within it are all it can show.
    pub fn reach(&self) -> f32 {
        let off = (self.car - self.centre).abs();
        match self.clip {
            Clip::Circle { radius, .. } => off.length() + radius,
            _ => (off + self.half).length(),
        }
    }
}

/// Half the overlay's width and height in canvas units: its fractions of the content box's height, the field held back to
/// clear the top columns, the corner map at the HUD's scale.
fn half_size(overlay: &Overlay, frame: &HudBox) -> Vec2 {
    let wanted = Vec2::from(overlay.half) * frame.content().h;
    if overlay.spot == Spot::Corner {
        return wanted * frame.scale();
    }
    let inset = frame.safe().min_x() - frame.content().min_x();
    let room = frame.content().w / 2.0 - inset - SIDE_RESERVE * frame.scale() - SIDE_GAP;
    Vec2::new(wanted.x.min(room.max(MIN_HALF_WIDTH)), wanted.y)
}

/// `frame` with the bottom-left corner cleared for the map `settings` choose: the corner map's height and the gap over
/// it, or nothing for a map elsewhere.
pub fn cleared(frame: HudBox, settings: &HudSettings) -> HudBox {
    let overlay = Overlay::of(settings.map_mode, settings.map_opacity);
    if overlay.shown <= 0.0 || overlay.spot != Spot::Corner {
        return frame;
    }
    frame.with_corner_clearance(2.0 * RADIUS * frame.scale() + CORNER_GAP)
}
