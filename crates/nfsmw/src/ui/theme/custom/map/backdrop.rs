//! What the map lies on. The minimap has the soft shade of the gauge in the other corner behind it and a ring round it
//! ([`rim`]). The on-screen map lies on the world itself; only high contrast puts a soft shadow under it. The full-screen
//! map's backdrop (`full_map/chrome.rs`) dims the whole scene.
//!
//! The ring tells what the original's ring round the minimap tells, the heat in a career: it fills clockwise from its foot to
//! the next heat level, and a flame and the level itself stand in the gap at the foot, where the gauge has its gear. A cop
//! ahead is told by the detector at the top centre (`custom/radar.rs`).

use blackbox_ui::{Component, DEFAULT_Z, LayoutCx, Rect, token_keys};

use super::draw::colour;
use super::heat::{Rise, Shown};
use super::modes::Spot;
use super::place::Area;
use crate::hud::HudState;
use crate::settings::hud::HudSettings;
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::dial::{RING, RING_AT, TRACK, arc, shade};
use crate::ui::theme::custom::layout::HudBox;
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::parts::{Parts, centred};
use crate::ui::theme::custom::shape::Shape;
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::{fade, keys};

/// The share of the theme's scrim behind the on-screen map with high contrast. The full map draws the scrim at 1.
const CONTRAST_SHARE: f32 = 0.98;
/// The depth of the ground, just behind the roads (`map::ROAD_Z`).
pub const PLATE_Z: f32 = 61.0;
/// The ground of the game's map, which is drawn as light: how dark the disc under it is, over the shade, and its depth.
const GROUND: f32 = 0.5;
const GROUND_Z: f32 = 60.5;
/// The depth of the ring, over the map and under the game's icons (`game.rs`).
const RING_Z: f32 = 56.0;
/// How far the light the on-screen ground is painted with reaches, over the map's half size.
const REACH: f32 = 1.3;
/// Where the heat's ring ends on both sides of the foot, degrees from the top: the level stands between the ends.
const HEAT_END: f32 = 158.0;
/// The level's text at scale 1, and how far under the ring its middle is: an icon on the map's edge passes over it.
const LEVEL: f32 = 13.0;
const LEVEL_DOWN: f32 = 6.0;
/// The flame before the level, as shares of the level's height: its square, how wide it is in it, and the gap after it.
const FLAME: f32 = 1.1;
const FLAME_WIDTH: f32 = 0.7;
const FLAME_GAP: f32 = 0.12;

/// Pushes what lies under `area` at `alpha` onto `out`.
pub fn ground(
    area: &Area,
    (spot, alpha): (Spot, f32),
    (frame, settings): (HudBox, &HudSettings),
    cx: &LayoutCx<'_>,
    out: &mut Vec<Box<dyn Component>>,
) {
    if spot == Spot::Corner {
        let mut parts = Parts::new(cx, frame, settings);
        parts.fade(alpha);
        let unit = parts.scale();
        shade(&mut parts, area.centre, unit, PLATE_Z);
        let ink = parts.colour(keys::INK, GROUND);
        let disc = Rect::new(area.centre.x, area.centre.y, 2.0 * area.half.x, 2.0 * area.half.y);
        parts.shape(Shape::new().upright().at_depth(GROUND_Z).texture(art::DISC, disc, ink));
        out.push(Box::new(parts.finish()));
        return;
    }
    if settings.high_contrast {
        let reach = area.half * REACH;
        let tint = fade(colour(cx, token_keys::SCRIM), CONTRAST_SHARE * alpha);
        out.push(Box::new(Shape::new().at_depth(PLATE_Z).light(area.centre.into(), reach.into(), tint)));
    }
}

/// The heat as the ring shows it: the level, and how far it is to the next one. `None` where the car has no heat.
pub fn heat(hud: &HudState) -> Option<(u32, f32)> {
    let heat = hud.vehicle_heat;
    (heat.is_finite() && heat >= 1.0).then(|| (heat as u32, heat.fract()))
}

/// How much larger the level is as it rises, how far the ring's light goes out, dial units, and how strong it is.
const LEVEL_GROWTH: f32 = 0.9;
const WAVE: f32 = 9.0;
const WAVE_SHARE: f32 = 0.85;

/// Pushes the ring round the corner map `area` at `alpha` onto `out`, with the heat on it. As the level rises the ring lights
/// up whole, its light goes out from it, and the number lands on its foot.
pub fn rim(
    area: &Area,
    alpha: f32,
    heat: Option<Shown>,
    (frame, settings): (HudBox, &HudSettings),
    cx: &LayoutCx<'_>,
    out: &mut Vec<Box<dyn Component>>,
) {
    let mut parts = Parts::new(cx, frame, settings);
    parts.fade(alpha);
    let u = parts.scale();
    let add = |parts: &mut Parts<'_>, ends, width: f32, tint, z| {
        if let Some(line) = arc(area.centre, RING_AT * u, ends, width * u, (tint, z)) {
            parts.push(line);
        }
    };
    // A ring of light is one picture: the pieces of an arc would show where they meet in a light that fades. Its inner edge is
    // `from` the middle, never within the heat's ring, so the icons on the map's edge stay readable.
    let light = |parts: &mut Parts<'_>, from: f32, tint| {
        let side = 2.0 * from * u / (1.0 - art::WAVE_WIDTH);
        let place = Rect::new(area.centre.x, area.centre.y, side, side);
        parts.shape(Shape::new().upright().at_depth(RING_Z).texture(art::WAVE, place, tint));
    };
    let track = parts.colour(keys::TEXT, TRACK);
    match heat {
        Some(Shown { level, next, rise }) => {
            add(&mut parts, (-HEAT_END, HEAT_END), RING, track, RING_Z);
            let hot = parts.colour(keys::DANGER, 1.0);
            add(&mut parts, (-HEAT_END, HEAT_END * (2.0 * next - 1.0)), RING, hot, RING_Z);
            let size = LEVEL * u;
            let foot = Rect::new(area.centre.x, area.centre.y + (RING_AT + LEVEL_DOWN) * u, 4.0 * size, 1.2 * size);
            let mut grown = 1.0;
            if let Some(Rise { t, moves }) = rise {
                let left = match moves {
                    true => (1.0 - t) * (1.0 - t),
                    false => 1.0,
                };
                let flash = parts.colour(keys::TEXT, left);
                light(&mut parts, RING_AT - RING / 2.0, flash);
                if moves {
                    let out = 1.0 - (1.0 - t).powi(3);
                    let wave = parts.colour(keys::DANGER, WAVE_SHARE * (1.0 - t));
                    light(&mut parts, RING_AT - RING / 2.0 + WAVE * out, wave);
                    grown += LEVEL_GROWTH * left;
                }
                let glow = parts.colour(keys::DANGER, 0.7 * left);
                parts.shape(Shape::new().at_depth(RING_Z).light((foot.x, foot.y), (2.2 * size, 1.6 * size), glow));
            }
            level_sign(&mut parts, level, grown, foot);
        }
        None => add(&mut parts, (-180.0, 180.0), RING, track, RING_Z),
    }
    out.push(Box::new(parts.finish()));
}

/// The flame and the level as one sign in the middle of `foot`, `grown` times their size.
fn level_sign(parts: &mut Parts<'_>, level: u32, grown: f32, foot: Rect) {
    let number = Label::stencil(level.to_string(), LEVEL * grown).justify(centred());
    let size = parts.sizing().units(LEVEL * grown);
    let (flame, digits) = (FLAME_WIDTH * size, parts.width(&number));
    let left = foot.x - (flame + FLAME_GAP * size + digits) / 2.0;
    let side = FLAME * size;
    let place = |away: f32| Rect::new(left + flame / 2.0 + away, foot.y + away, side, side);
    let (shadow, white) = (parts.colour(keys::INK, 0.72), parts.colour(keys::TEXT, 1.0));
    parts.shape(icon("heat", place(0.8 * parts.scale()), shadow, DEFAULT_Z + 0.1));
    parts.shape(icon("heat", place(0.0), white, DEFAULT_Z));
    let right = left + flame + FLAME_GAP * size + digits / 2.0;
    parts.bare(number, Rect::new(right, foot.y, foot.w, foot.h));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_shows_the_heat_only_of_a_car_that_has_one() {
        assert_eq!(heat(&HudState::default()), None);
        let hot = HudState { vehicle_heat: 3.25, ..HudState::default() };
        assert_eq!(heat(&hot), Some((3, 0.25)));
    }
}
