//! What the panel says in figures: the speed in stencilled digits with the unit at their foot, and the gear on a tile
//! beside them.
//!
//! The digits are the raw speed floored, exactly as `HudState::display_speed` gives it, so they never lag. The unit
//! follows the player's `speed_units` setting.
//!
//! **Shift cue.** The gear's tile is white with a dark number; while it is time to change up it turns to the danger
//! colour, grows a little and throws a light. The gear is dimmed to [`SHIFTING_ALPHA`] while a shift is in progress.

use super::super::parts::{Parts, centred, left, on, right};
use super::super::shape::Shape;
use super::super::text::{Label, size};
use super::super::tokens::keys;
use super::frame::Frame;
use crate::hud::HudState;
use crate::i18n::t;
use crate::settings::SpeedUnits;

/// The gear's alpha while a shift is in progress.
pub const SHIFTING_ALPHA: f32 = 0.45;
/// The digits' and the unit's cells on the panel, in its units, and the unit's size.
const DIGITS: ((f32, f32), (f32, f32)) = ((6.0, 24.0), (98.0, 67.0));
const UNIT: ((f32, f32), (f32, f32)) = ((101.0, 49.0), (129.0, 62.0));
const UNIT_SIZE: f32 = 9.5;
/// The gear's tile: its middle, its size, how much it grows for the cue, and the number's size.
const TILE_AT: (f32, f32) = (143.0, 45.5);
const TILE: (f32, f32) = (28.0, 32.0);
const TILE_GROWS: f32 = 0.12;
const GEAR_SIZE: f32 = 28.0;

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
    let speed = Label::stencil(digits(hud), size::SPEED).justify(right());
    parts.text(speed, frame.cell(DIGITS.0, DIGITS.1));
    let unit = Label::heading(unit(units), UNIT_SIZE).justify(left());
    parts.text(unit, frame.cell(UNIT.0, UNIT.1));
}

/// Adds the gear on its tile; `cue` is the shift cue's start pulse (0 to 1) while the cue is up.
pub fn gear(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState, cue: Option<f32>) {
    let pulse = cue.unwrap_or(0.0);
    let key = match cue {
        Some(_) => keys::DANGER,
        None => keys::TEXT,
    };
    let grown = 1.0 + TILE_GROWS * pulse;
    let half = (TILE.0 / 2.0 * grown, TILE.1 / 2.0 * grown);
    let tile = frame.cell((TILE_AT.0 - half.0, TILE_AT.1 - half.1), (TILE_AT.0 + half.0, TILE_AT.1 + half.1));
    let light = parts.colour(keys::DANGER, 0.9 * pulse);
    parts.shape(Shape::new().light((tile.x, tile.y), (1.5 * tile.w, 1.5 * tile.h), light));
    parts.tile(tile, key);
    let dim = match hud.shifting {
        true => SHIFTING_ALPHA,
        false => 1.0,
    };
    let number = Label::stencil(gear_text(hud.gear), GEAR_SIZE).colour(on(key)).justify(centred());
    parts.dim(dim, |parts| parts.text(number, tile));
}
