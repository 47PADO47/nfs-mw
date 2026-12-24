//! What stands in the dial: the speed in stencilled digits across its middle with the unit under them, and the gear on a
//! tag over the dial's open lower right.
//!
//! The digits are the raw speed floored, exactly as `HudState::display_speed` gives it, so they never lag. The unit
//! follows the player's `speed_units` setting.
//!
//! **Shift cue.** The gear's tag is white with a dark number; while it is time to change up it turns to the danger
//! colour, grows a little and throws a light. The gear is dimmed to [`SHIFTING_ALPHA`] while a shift is in progress.

use super::super::art;
use super::super::parts::{Parts, centred};
use super::super::shape::Shape;
use super::super::text::{Label, size};
use super::super::tokens::keys;
use super::frame::Frame;
use crate::hud::HudState;
use crate::i18n::t;
use crate::settings::SpeedUnits;

/// The gear's alpha while a shift is in progress.
pub const SHIFTING_ALPHA: f32 = 0.45;
/// The digits' and the unit's place under the dial's middle, in dial units, and the unit's size.
const DIGITS_Y: f32 = -1.5;
const UNIT_Y: f32 = 15.5;
const UNIT_SIZE: f32 = 8.0;
/// The gear's tag: its middle, its side, its dark edge and how much it grows for the cue.
const TAG_AT: (f32, f32) = (34.5, 32.0);
const TAG: f32 = 22.0;
const TAG_EDGE: f32 = 1.8;
const TAG_GROWS: f32 = 0.12;
const GEAR_SIZE: f32 = 24.0;

/// The digits the cluster shows for `hud`: whole units, floored, as `display_speed` gives them.
pub fn digits(hud: &HudState) -> String {
    hud.display_speed().to_string()
}

/// The unit's text in the current language.
pub fn unit(units: SpeedUnits) -> String {
    match units {
        SpeedUnits::Metric => t!("hud-cluster-kmh"),
        SpeedUnits::Imperial => t!("hud-cluster-mph"),
    }
}

/// The gear's text: `R`, `N` or the number.
pub fn gear_text(gear: i32) -> String {
    match gear {
        g if g < 0 => t!("hud-cluster-gear-reverse"),
        0 => t!("hud-cluster-gear-neutral"),
        g => g.to_string(),
    }
}

/// Adds the digits and the unit.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState, units: SpeedUnits) {
    let speed = Label::stencil(digits(hud), size::SPEED).justify(centred());
    parts.text(speed, frame.rect((-1.0, DIGITS_Y), (84.0, 40.0)));
    let unit = Label::heading(unit(units), UNIT_SIZE).justify(centred());
    parts.text(unit, frame.rect((-1.0, UNIT_Y), (60.0, 14.0)));
}

/// Adds the gear on its tag; `cue` is the shift cue's start pulse (0 to 1) while the cue is up.
pub fn gear(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState, cue: Option<f32>) {
    let pulse = cue.unwrap_or(0.0);
    let key = match cue {
        Some(_) => keys::DANGER,
        None => keys::TEXT,
    };
    let side = TAG * (1.0 + TAG_GROWS * pulse);
    let edge = side + 2.0 * TAG_EDGE;
    let tag = frame.rect(TAG_AT, (side * 0.96, side));
    let light = parts.colour(keys::DANGER, 0.9 * pulse);
    let shape = Shape::new()
        .light((tag.x, tag.y), (1.5 * tag.w, 1.5 * tag.h), light)
        .slab(frame.rect(TAG_AT, (edge * 0.96, edge)), parts.colour(keys::INK, 0.94))
        .slab(tag, parts.colour(key, 1.0))
        .part_of(art::GRIT, tag, [0.1, 0.55, 0.35, 0.8], [parts.colour(keys::INK, 0.5); 4]);
    parts.shape(shape);
    let dim = match hud.shifting {
        true => SHIFTING_ALPHA,
        false => 1.0,
    };
    let number = Label::stencil(gear_text(hud.gear), GEAR_SIZE).colour(keys::INK).justify(centred());
    parts.dim(dim, |parts| parts.text(number, tag));
}
