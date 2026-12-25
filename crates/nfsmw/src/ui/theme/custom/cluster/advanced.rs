//! The advanced row above the digits (`docs/specs/custom-hud/telemetry.md` section 8), shown with
//! `[custom_hud] advanced_telemetry` (which the Advanced preset turns on): the rpm, the boost in psi, the engine load,
//! the lateral acceleration and the tyres.
//!
//! The row has a panel of its own over the cluster's. Each field is drawn only when the game has its value, and the fields
//! that are drawn close up to the cluster's right edge, so a missing metric leaves no gap and no placeholder:
//!
//! | Field | Shown when |
//! |---|---|
//! | rpm, to the nearest [`RPM_STEP`] | always |
//! | boost psi | `has_turbo` |
//! | engine load (`telemetry.throttle`) | always: the powertrain reports it every frame |
//! | lateral g (`telemetry.lateral_g`, its size) | always: the simulation derives it every frame |
//! | tyres | `condition` is known |
//!
//! The tyres are four marks in the car's layout (front left, front right; rear left, rear right). Shape carries the
//! state as well as colour: a solid mark is sound, a notched one punctured, a ring blown. Engine and brake
//! temperatures are not shown: the simulation does not compute them.

use blackbox_ui::Rect;

use super::super::art;
use super::super::parts::{Parts, edges, right};
use super::super::shape::Shape;
use super::super::text::Label;
use super::super::tokens::keys;
use super::frame::{ADVANCED_TEXT, ADVANCED_WIDTH, Frame};
use crate::hud::{HudState, TireCondition};
use crate::i18n::t;

/// The rpm is shown to the nearest this many.
pub const RPM_STEP: f32 = 10.0;
/// The gap between two fields at scale 1.
const FIELD_GAP: f32 = 8.0;
/// The room at both ends of the row's panel at scale 1.
const PAD: f32 = 8.0;
/// The text fields' widths at text size 1.
const RPM_WIDTH: f32 = 54.0;
const PSI_WIDTH: f32 = 48.0;
const LOAD_WIDTH: f32 = 34.0;
const LATERAL_WIDTH: f32 = 36.0;
/// A tyre mark's side and the gap between marks, at scale 1.
const MARK: f32 = 4.0;
const MARK_GAP: f32 = 2.0;

/// One field of the advanced row.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    /// A value as text, and its box width at text size 1.
    Text(String, f32),
    /// The tyres, in wheel order: front left, front right, rear left, rear right.
    Tyres([TireCondition; 4]),
}

impl Field {
    /// The field's width at scale 1 and text size `t`.
    fn width(&self, t: f32) -> f32 {
        match self {
            Field::Text(_, width) => width * t,
            Field::Tyres(_) => 2.0 * MARK + MARK_GAP,
        }
    }
}

/// The fields of the advanced row for `hud`, left to right; a value the game does not have is left out.
pub fn fields(hud: &HudState) -> Vec<Field> {
    let mut fields = vec![Field::Text(rpm_text(hud.rpm), RPM_WIDTH)];
    if hud.has_turbo {
        fields.push(Field::Text(t!("hud-cluster-psi", psi = format!("{:.1}", hud.boost_psi)), PSI_WIDTH));
    }
    fields.push(Field::Text(t!("hud-cluster-load", load = load_percent(hud.telemetry.throttle)), LOAD_WIDTH));
    let lateral = format!("{:.1}", hud.telemetry.lateral_g.abs());
    fields.push(Field::Text(t!("hud-cluster-lateral-g", g = lateral), LATERAL_WIDTH));
    if let Some(condition) = &hud.condition {
        fields.push(Field::Tyres(condition.tires));
    }
    fields
}

/// The rpm's text: to the nearest [`RPM_STEP`].
pub fn rpm_text(rpm: f32) -> String {
    let rounded = (rpm.max(0.0) / RPM_STEP).round() * RPM_STEP;
    t!("hud-cluster-rpm", rpm = rounded as u32)
}

/// The engine load as a whole percentage, 0 to 100.
pub fn load_percent(throttle: f32) -> u32 {
    if throttle.is_nan() {
        return 0;
    }
    (throttle.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// Adds the advanced row's fields, closed up to the cluster's right edge.
pub fn draw(parts: &mut Parts<'_>, frame: &Frame, hud: &HudState) {
    let fields = fields(hud);
    let length = fields.iter().map(|field| field.width(frame.text_size) + FIELD_GAP).sum::<f32>() - FIELD_GAP;
    let whole = length + 2.0 * PAD;
    parts.panel(frame.advanced(ADVANCED_WIDTH - whole, whole));
    let mut right_edge = ADVANCED_WIDTH - PAD;
    for field in fields.iter().rev() {
        let width = field.width(frame.text_size);
        let x = right_edge - width;
        right_edge = x - FIELD_GAP;
        match field {
            Field::Text(text, _) => {
                let label = Label::numeric(text.clone(), ADVANCED_TEXT).justify(right());
                parts.text(label, frame.advanced(x, width));
            }
            Field::Tyres(tyres) => tyre_marks(parts, frame.advanced(x, width), tyres),
        }
    }
}

/// Adds the four tyre marks in a two by two block in the middle of `cell`.
fn tyre_marks(parts: &mut Parts<'_>, cell: Rect, tyres: &[TireCondition; 4]) {
    let s = parts.scale();
    let half = (MARK + MARK_GAP) / 2.0 * s;
    // Front left, front right on the upper row; rear left, rear right on the lower one.
    let places = [(-half, -half), (half, -half), (-half, half), (half, half)];
    for (tyre, (dx, dy)) in tyres.iter().zip(places) {
        tyre_mark(parts, *tyre, Rect::new(cell.x + dx, cell.y + dy, MARK * s, MARK * s));
    }
}

/// Adds one tyre mark: a solid square when sound, a notched one when punctured, a ring when blown.
fn tyre_mark(parts: &mut Parts<'_>, tyre: TireCondition, whole: Rect) {
    let shape = Shape::new().upright();
    let mark = match tyre {
        TireCondition::Sound => shape.slab(whole, parts.colour(keys::TEXT_SECONDARY, 1.0)),
        TireCondition::Punctured => {
            // The right half is cut down: a notch out of the top-right corner.
            let colour = parts.colour(keys::CAUTION, 1.0);
            let left = edges(whole.min_x(), whole.min_y(), whole.x, whole.max_y());
            shape.slab(left, colour).slab(edges(whole.x, whole.y, whole.max_x(), whole.max_y()), colour)
        }
        TireCondition::Blown => shape.texture(art::RING, whole.inset(-1.0, -1.0), parts.colour(keys::DANGER, 1.0)),
    };
    parts.shape(mark);
}
