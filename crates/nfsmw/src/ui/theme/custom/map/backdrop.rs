//! The ground behind the map: a faint, soft shadow in the theme's scrim colour, strongest in the middle and gone before
//! the edge, so thin lines stay readable over a bright sky without a plate to be seen. High contrast deepens it. It is
//! far lighter than the full-screen map's backdrop (`full_map/chrome.rs`), which dims the whole scene.

use blackbox_ui::{LayoutCx, token_keys};

use super::draw::colour;
use super::modes::Spot;
use super::place::Area;
use crate::ui::theme::custom::shape::Shape;
use crate::ui::theme::custom::tokens::fade;

/// The ground's share of the theme's scrim alpha, and with high contrast. The full map draws the scrim at 1.
pub const PLATE_SHARE: f32 = 0.92;
/// And on the screen: the map is over the road there, and a ground would stain it.
pub const SCREEN_SHARE: f32 = 0.04;
pub const CONTRAST_SHARE: f32 = 0.98;
/// The ground's depth: just behind the roads (`map::ROAD_Z`).
pub const PLATE_Z: f32 = 61.0;
/// How far the light the ground is painted with reaches, over the map's half size.
const REACH: f32 = 1.3;

/// The ground's colour at `alpha` (the overlay's fade times the zoom's): `share` of the theme's scrim.
pub fn plate_colour(cx: &LayoutCx<'_>, share: f32, alpha: f32) -> [u8; 4] {
    fade(colour(cx, token_keys::SCRIM), share * alpha)
}

/// The ground behind `area` at `alpha`.
pub fn ground(area: &Area, spot: Spot, high_contrast: bool, alpha: f32, cx: &LayoutCx<'_>) -> Shape {
    let share = match (high_contrast, spot) {
        (true, _) => CONTRAST_SHARE,
        (false, Spot::Screen) => SCREEN_SHARE,
        (false, _) => PLATE_SHARE,
    };
    let reach = area.half * REACH;
    let tint = plate_colour(cx, share, alpha);
    Shape::new().at_depth(PLATE_Z).light((area.centre.x, area.centre.y), (reach.x, reach.y), tint)
}
