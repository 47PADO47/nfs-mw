//! What the map lies on. The minimap has the soft shade of the gauge in the other corner behind it and a ring round it
//! ([`rim`]). The on-screen map lies on the world itself; only high contrast puts a soft shadow under it. The full-screen
//! map's backdrop (`full_map/chrome.rs`) dims the whole scene.
//!
//! The ring tells what the original's ring round the minimap and its radar tell:
//!
//! - **The heat**, in a career: the ring fills clockwise from its foot to the next heat level, and the level itself stands
//!   in the gap at the foot, where the gauge has its gear.
//! - **A cop ahead**, out of sight of a chase: a police-blue piece of the ring on the side the cop is, wider and brighter the
//!   nearer it gets.

use blackbox_ui::{Component, LayoutCx, Rect, token_keys};

use super::draw::colour;
use super::modes::Spot;
use super::place::Area;
use crate::hud::{HudState, RadarHud};
use crate::settings::hud::HudSettings;
use crate::ui::theme::custom::dial::{RING, RING_AT, TRACK, arc, shade};
use crate::ui::theme::custom::layout::HudBox;
use crate::ui::theme::custom::parts::{Parts, centred};
use crate::ui::theme::custom::shape::Shape;
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::{fade, keys};

/// The share of the theme's scrim behind the on-screen map with high contrast. The full map draws the scrim at 1.
const CONTRAST_SHARE: f32 = 0.98;
/// The depth of the ground, just behind the roads (`map::ROAD_Z`).
pub const PLATE_Z: f32 = 61.0;
/// The depth of the ring, over the map and its marks.
const RING_Z: f32 = 56.0;
/// How far the light the on-screen ground is painted with reaches, over the map's half size.
const REACH: f32 = 1.3;
/// Where the heat's ring ends on both sides of the foot, degrees from the top: the level stands between the ends.
const HEAT_END: f32 = 158.0;
/// The level's text at scale 1.
const LEVEL: f32 = 13.0;
/// Half the length of the cop's piece of the ring, degrees: far off, and what it gains close by.
const COP: f32 = 9.0;
const COP_NEAR: f32 = 21.0;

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

/// The cop's piece of the ring for what the detector has: its middle and half its length, degrees clockwise from the top,
/// and its strength. The detector is quiet in a chase until the cops have lost sight of the car, as the original's is.
pub fn cop(hud: &HudState) -> Option<(f32, f32, f32)> {
    let quiet = hud.pursuit.is_some_and(|pursuit| !pursuit.cooldown_shown());
    let radar: RadarHud = hud.radar.filter(|_| !quiet)?;
    let near = 1.0 - radar.normalized_range();
    Some((-radar.angle.to_degrees(), COP + COP_NEAR * near, 0.55 + 0.45 * near))
}

/// Pushes the ring round the corner map `area` at `alpha` onto `out`, with the heat and the cop on it.
pub fn rim(
    area: &Area,
    alpha: f32,
    hud: &HudState,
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
    let track = parts.colour(keys::TEXT, TRACK);
    match heat(hud) {
        Some((level, next)) => {
            add(&mut parts, (-HEAT_END, HEAT_END), RING, track, RING_Z);
            let hot = parts.colour(keys::DANGER, 1.0);
            add(&mut parts, (-HEAT_END, HEAT_END * (2.0 * next - 1.0)), RING, hot, RING_Z);
            let size = LEVEL * u;
            let foot = Rect::new(area.centre.x, area.centre.y + (RING_AT - 1.0) * u, 4.0 * size, 1.2 * size);
            parts.bare(Label::stencil(format!("×{level}"), LEVEL).justify(centred()), foot);
        }
        None => add(&mut parts, (-180.0, 180.0), RING, track, RING_Z),
    }
    if let Some((middle, half, strength)) = cop(hud) {
        let ends = (middle - half, middle + half);
        for (width, share) in [(3.6 * RING, 0.18), (2.2 * RING, 0.28), (1.3 * RING, 1.0)] {
            let blue = parts.colour(keys::POLICE, share * strength);
            add(&mut parts, ends, width, blue, RING_Z - 0.5);
        }
    }
    out.push(Box::new(parts.finish()));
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

    #[test]
    fn a_cop_lights_its_side_of_the_ring_and_more_of_it_close_by() {
        let seen = |angle, distance| {
            let radar = Some(RadarHud { angle, distance });
            cop(&HudState { radar, ..HudState::default() }).expect("the detector has a cop")
        };
        let (left, far, faint) = seen(0.5, 290.0);
        let (right, near, strong) = seen(-0.5, 20.0);
        assert!(left < 0.0 && right > 0.0, "a positive angle is to the left");
        assert!(near > far && strong > faint);
        assert!(cop(&HudState::default()).is_none());
    }
}
