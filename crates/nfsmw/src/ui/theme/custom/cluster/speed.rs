//! What the dial says in figures: the speed in stencilled digits in its middle with the unit under them, and the gear in
//! the gap at the foot. They stand on the shade and carry a thin shadow, so they read on snow, wet asphalt and at night.
//!
//! The digits are the raw speed floored, exactly as `HudState::display_speed` gives it, so they never lag. The unit
//! follows the player's `speed_units` setting.
//!
//! **Shift cue.** While it is time to change up the gear turns to the danger colour, grows a little and throws a light. It
//! takes the colour of the gearbox's verdict on the drag strip, and is dimmed to [`SHIFTING_ALPHA`] while a shift is in progress.

use super::super::drag::verdict_key;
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
/// The digits', the unit's and the gear's places on the dial (from its middle) and their cells, in dial units.
const DIGITS: ((f32, f32), (f32, f32)) = ((0.0, -5.0), (84.0, 44.0));
const UNIT: ((f32, f32), (f32, f32)) = ((0.0, 15.5), (60.0, 12.0));
const UNIT_SIZE: f32 = 9.0;
const GEAR: ((f32, f32), (f32, f32)) = ((0.0, 38.0), (40.0, 32.0));
const GEAR_SIZE: f32 = 27.0;
/// How much the gear grows as the cue starts and while it is up, and how far its light reaches.
const CUE_GROWS: f32 = 0.35;
const CUE_STANDS: f32 = 0.14;
const CUE_LIGHT: f32 = 25.0;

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

/// The shift cue's colour: the danger's, and on the drag strip what the gearbox would say of the shift now.
fn cue_key(hud: &HudState) -> &'static str {
    hud.telemetry.drag.and_then(|drag| drag.potential).map_or(keys::DANGER, verdict_key)
}

/// Adds the digits and the unit.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState, units: SpeedUnits) {
    parts.bare(
        Label::stencil(digits(hud), size::SPEED * frame.grown).justify(centred()),
        frame.cell(DIGITS.0, DIGITS.1),
    );
    let unit = Label::heading(unit(units), UNIT_SIZE * frame.grown).colour(keys::TEXT).justify(centred());
    parts.dim(0.85, |parts| parts.bare(unit, frame.cell(UNIT.0, UNIT.1)));
}

/// Adds the gear; `cue` is the shift cue's start pulse (0 to 1) while the cue is up.
pub fn gear(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState, cue: Option<f32>) {
    let cell = frame.cell(GEAR.0, GEAR.1);
    let key = cue_key(hud);
    let (ink, grown) = match cue {
        Some(pulse) => (key, 1.0 + CUE_STANDS + CUE_GROWS * pulse),
        None => (keys::TEXT, 1.0),
    };
    if let Some(pulse) = cue {
        let reach = CUE_LIGHT * frame.unit() * (1.0 + 0.5 * pulse);
        let light = parts.colour(key, 0.55 + 0.45 * pulse);
        parts.shape(Shape::new().light((cell.x, cell.y), (reach, reach), light));
    }
    let dim = match hud.shifting {
        true => SHIFTING_ALPHA,
        false => 1.0,
    };
    let number = Label::stencil(gear_text(hud.gear), GEAR_SIZE * frame.grown * grown).colour(ink).justify(centred());
    parts.dim(dim, |parts| parts.bare(number, cell));
}
