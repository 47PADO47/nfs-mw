//! The route's line at the top left, while a GPS route is set: a small leaning tab with an arrow for the next turn, the
//! distance to it, and under it how far the route's end is. It is one of the free-roam extras (`free_roam_extras`): the
//! original draws the route on the map only. It shows with every map mode, Off included.
//!
//! The distance to the turn follows `speed_units`: rounded to 10 m in metric; in imperial to 50 ft below 1000 ft and to
//! 0.1 mi above.

use blackbox_ui::{DEFAULT_Z, LayoutCx, LineCap, LineJoin, Polyline};
use glam::Vec2;

use super::route::{length, split_route};
use crate::hud::{MapPosition, NavRoute, TurnDirection};
use crate::i18n::t;
use crate::settings::SpeedUnits;
use crate::ui::theme::custom::feed::CustomFeed;
use crate::ui::theme::custom::layout::{Anchor, HudBox};
use crate::ui::theme::custom::markers;
use crate::ui::theme::custom::parts::{Card, Drawn, Parts, edges, left};
use crate::ui::theme::custom::shape::leaned;
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::keys;

/// The line's size at scale 1: the tab, the room beside it, and the text column.
const SIZE: (f32, f32) = (168.0, 32.0);
const TAB: f32 = 32.0;
const TAB_GAP: f32 = 9.0;
/// The two lines: how much of the height the first takes, and their sizes.
const FIRST_SHARE: f32 = 0.62;
const TURN_SIZE: f32 = 18.0;
const TOTAL_SIZE: f32 = 9.5;
/// What the line takes of the top-left column at scale 1, the gap under it included.
pub const TAKEN: f32 = SIZE.1 + 7.0;
/// The glyph's stroke at scale 1.
const GLYPH_WIDTH: f32 = 2.4;
const FEET_PER_METRE: f32 = 3.280_84;
const METRES_PER_MILE: f32 = 1609.344;

/// The turn glyphs: a shaft and a head each, in a box from -1 to 1 (x right, y down).
type Glyph = (&'static [[f32; 2]], &'static [[f32; 2]]);
const STRAIGHT: Glyph = (&[[0.0, 1.0], [0.0, -1.0]], &[[-0.6, -0.4], [0.0, -1.0], [0.6, -0.4]]);
const RIGHT: Glyph = (&[[-0.4, 1.0], [-0.4, -0.2], [0.9, -0.2]], &[[0.4, -0.75], [0.9, -0.2], [0.4, 0.35]]);
const LEFT: Glyph = (&[[0.4, 1.0], [0.4, -0.2], [-0.9, -0.2]], &[[-0.4, -0.75], [-0.9, -0.2], [-0.4, 0.35]]);
const U_TURN: Glyph = (
    &[[0.5, 1.0], [0.5, -0.4], [0.3, -0.85], [-0.3, -0.85], [-0.5, -0.4], [-0.5, 0.6]],
    &[[-1.0, 0.1], [-0.5, 0.6], [0.0, 0.1]],
);

/// Whether the line shows: with a route set and the free-roam extras on.
pub fn shown(feed: &CustomFeed) -> bool {
    feed.settings.free_roam_extras && feed.hud.route.is_some()
}

/// How much of the top-left column the line takes on this frame, at scale 1.
pub fn taken(feed: &CustomFeed) -> f32 {
    match shown(feed) {
        true => TAKEN,
        false => 0.0,
    }
}

/// The line for `route` from the car's place.
pub fn cue(route: &NavRoute, car: Option<MapPosition>, feed: &CustomFeed, frame: HudBox, cx: &LayoutCx<'_>) -> Drawn {
    let mut parts = Parts::new(cx, frame, &feed.settings);
    let s = parts.scale();
    let rect = parts.place(Anchor::TopLeft, (0.0, 0.0), SIZE);
    let faces = parts.card(rect, Card { tab: TAB, key: keys::ACCENT, solid: false, z: DEFAULT_Z });
    let way = route.next_turn.map_or(TurnDirection::Straight, |turn| turn.direction);
    let (tab, ink) = (faces.tab, parts.colour(faces.icon, 1.0));
    for line in glyph(way, Vec2::new(tab.x, tab.y), 0.27 * tab.h, GLYPH_WIDTH * s, ink) {
        parts.push(line);
    }
    let text = edges(tab.max_x() + TAB_GAP * s, rect.min_y(), rect.max_x(), rect.max_y());
    let to_go = match car {
        Some(car) => length(&split_route(&route.path, car.position).1),
        None => length(&route.path),
    };
    let total = markers::draw::distance_text(to_go, feed.units);
    let split = text.min_y() + FIRST_SHARE * text.h;
    let next = route.next_turn.map_or_else(|| total.clone(), |turn| distance_text(turn.distance_m, feed.units));
    let first = Label::stencil(next.to_uppercase(), TURN_SIZE).justify(left());
    parts.text(first, leaned(edges(text.min_x(), text.min_y() + 2.0 * s, text.max_x(), split), text.y));
    let second = Label::heading(t!("hud-map-waypoint", distance = total.to_uppercase()), TOTAL_SIZE).justify(left());
    parts.text(second, leaned(edges(text.min_x(), split, text.max_x(), text.max_y() - 2.0 * s), text.y));
    parts.finish()
}

/// The turn's arrow round `centre`, `half` units from the centre to each side of its box, as strokes: a shaft and a
/// head, the head pointing the way to go.
pub fn glyph(direction: TurnDirection, centre: Vec2, half: f32, width: f32, colour: [u8; 4]) -> Vec<Polyline> {
    let (shaft, head) = match direction {
        TurnDirection::Straight => STRAIGHT,
        TurnDirection::Right => RIGHT,
        TurnDirection::Left => LEFT,
        TurnDirection::UTurn => U_TURN,
    };
    let place =
        |points: &[[f32; 2]]| -> Vec<Vec2> { points.iter().map(|p| centre + Vec2::new(p[0], p[1]) * half).collect() };
    let join = LineJoin::Mitre { limit: 3.0 };
    vec![
        Polyline::new(place(shaft), width, colour).with_join(join).with_cap(LineCap::Square),
        Polyline::new(place(head), width, colour).with_join(join).with_cap(LineCap::Square),
    ]
}

/// A distance in the player's unit, rounded as the line shows it.
pub fn distance_text(metres: f32, units: SpeedUnits) -> String {
    let metres = metres.max(0.0);
    match units {
        SpeedUnits::Metric => t!("hud-map-distance-metres", n = ((metres / 10.0).round() * 10.0) as i64),
        SpeedUnits::Imperial => imperial(metres),
    }
}

/// Feet to the nearest 50 below 1000 ft, else miles to the nearest tenth.
fn imperial(metres: f32) -> String {
    let feet = metres * FEET_PER_METRE;
    if feet < 1000.0 {
        return t!("hud-map-distance-feet", n = ((feet / 50.0).round() * 50.0) as i64);
    }
    t!("hud-map-distance-miles", n = format!("{:.1}", metres / METRES_PER_MILE))
}
