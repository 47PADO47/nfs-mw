//! What the map lies on. The minimap has a panel of its own, as the rest of the HUD does: near-black behind the map, a
//! fine line round it and the accent's slash at its outer side. The on-screen map lies on the world itself; only high
//! contrast puts a soft shadow under it. The full-screen map's backdrop (`full_map/chrome.rs`) dims the whole scene.

use blackbox_ui::{Clip, Component, LayoutCx, LineCap, LineJoin, Polyline, Rect, token_keys};
use glam::Vec2;

use super::draw::colour;
use super::modes::Spot;
use super::place::Area;
use crate::settings::hud::HudSettings;
use crate::ui::theme::custom::layout::HudBox;
use crate::ui::theme::custom::parts::Parts;
use crate::ui::theme::custom::shape::Shape;
use crate::ui::theme::custom::tokens::{fade, keys};

/// The share of the theme's scrim behind the on-screen map with high contrast. The full map draws the scrim at 1.
const CONTRAST_SHARE: f32 = 0.98;
/// The depths of the ground, just behind the roads (`map::ROAD_Z`), and of the line round the panel, over the route.
pub const PLATE_Z: f32 = 61.0;
const FRAME_Z: f32 = 58.6;
/// How far the light the on-screen ground is painted with reaches, over the map's half size.
const REACH: f32 = 1.3;
/// How far the panel reaches past the map at scale 1, and the line round the map: its width and its share of the theme's
/// line colour.
const RIM: f32 = 1.6;
const FRAME: f32 = 0.9;
const FRAME_SHARE: f32 = 0.3;

/// Pushes what lies under `area` at `alpha` onto `out`.
pub fn ground(
    area: &Area,
    (spot, alpha): (Spot, f32),
    (frame, settings): (HudBox, &HudSettings),
    cx: &LayoutCx<'_>,
    out: &mut Vec<Box<dyn Component>>,
) {
    if let Clip::Leaning(shape) = area.clip {
        let s = frame.scale();
        let mut parts = Parts::new(cx, frame, settings);
        parts.fade(alpha);
        parts.panel_at(shape.rect.inset(-RIM * s, -RIM * s), PLATE_Z);
        parts.slash(shape.rect, -1.0, keys::ACCENT, PLATE_Z);
        out.push(Box::new(parts.finish()));
        let line = fade(colour(cx, token_keys::LINE), FRAME_SHARE * alpha);
        out.push(Box::new(outline(shape.rect, shape.lean, FRAME * s, line)));
        return;
    }
    if spot == Spot::Screen && settings.high_contrast {
        let reach = area.half * REACH;
        let tint = fade(colour(cx, token_keys::SCRIM), CONTRAST_SHARE * alpha);
        out.push(Box::new(Shape::new().at_depth(PLATE_Z).light(area.centre.into(), reach.into(), tint)));
    }
}

/// A line `width` wide round `rect`, leaning by `lean`.
fn outline(rect: Rect, lean: f32, width: f32, colour: [u8; 4]) -> Polyline {
    let push = lean * rect.h / 2.0;
    let points = vec![
        Vec2::new(rect.min_x() + push, rect.min_y()),
        Vec2::new(rect.max_x() + push, rect.min_y()),
        Vec2::new(rect.max_x() - push, rect.max_y()),
        Vec2::new(rect.min_x() - push, rect.max_y()),
        Vec2::new(rect.min_x() + push, rect.min_y()),
    ];
    Polyline::new(points, width, colour)
        .with_join(LineJoin::Mitre { limit: 2.0 })
        .with_cap(LineCap::Square)
        .with_z(FRAME_Z)
}
