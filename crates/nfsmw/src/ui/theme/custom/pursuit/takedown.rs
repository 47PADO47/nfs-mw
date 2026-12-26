//! The takedown card in the `Banner` slot (`docs/specs/custom-hud/pursuit.md` section 2.2): a cop car wrecked in the chase,
//! with what it was worth as the thing read first.
//!
//! ```text
//! ▟▟ [icon] CIVIC CRUISER      [x2] ▛▛
//! ▟▟ [icon] +5,000 BOUNTY      [x2] ▛▛
//! ```
//!
//! The card, its rhythm and its hit are the ones of [`strike`](super::super::strike). A wreck inside the destruction window
//! of the one before strikes the card that is still up instead of bringing a new one: it falls harder and shakes more, its
//! multiplier lands on a tile of its own, and a slash more closes the card at each end. At the highest multiplier the card
//! turns to `danger`.

use blackbox_ui::Rect;

use super::super::parts::{Parts, centred, on};
use super::super::strike::{self, Card, FALL_S, GAP, Pose};
use super::super::text::Label;
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::grouped;
use crate::hud::{Message, Wreck};
use crate::i18n::t;

/// What each step of the combo adds to the hit and to the card's size, and the highest multiplier of the game. The hardest
/// hit stays clear of the pursuit panel, where the count of wrecks lights up at the same moment.
const HARDER: f32 = 0.2;
const LARGER: f32 = 0.08;
const HIGHEST: u32 = 3;
/// How long after the card its multiplier lands, and how much larger that starts.
const COMBO_LATE: f32 = 0.07;
const COMBO_FALL: f32 = 1.3;
/// The card at scale 1: its height and the width of the multiplier's tile.
pub const HEIGHT: f32 = 46.0;
const COMBO_TILE: f32 = 50.0;
/// The text sizes: the car's name, the bounty and the word after it; and the multiplier.
const SIZES: (f32, f32, f32) = (11.5, 31.0, 9.0);
const COMBO: f32 = 31.0;

/// The wreck the card is about, as the frames before it saw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub serial: u32,
    /// Elapsed seconds when it came.
    pub since: f32,
    /// Whether the card of the wreck before it was still up.
    pub chained: bool,
}

/// The hit after a frame whose line is `message`: a new serial is a new hit, a line that is no takedown ends it.
pub fn hit(old: Option<Hit>, message: Option<&Message>, now: f32) -> Option<Hit> {
    let serial = message.filter(|message| message.wreck.is_some())?.serial;
    match old {
        Some(old) if old.serial == serial => Some(old),
        _ => Some(Hit { serial, since: now, chained: old.is_some() }),
    }
}

/// How the card stands `age` seconds after a hit of the multiplier `combo`.
fn pose(age: f32, combo: u32, chained: bool, motion: &Motion) -> Pose {
    strike::pose(age, 1.0 + HARDER * (combo - 1) as f32, chained, motion)
}

/// Draws the card for `wreck`, `age` seconds after its `hit`, round `middle` ([`strike::middle`]).
pub fn draw(parts: &mut Parts<'_>, wreck: &Wreck, (hit, age): (Hit, f32), middle: f32, motion: &Motion) {
    let combo = wreck.combo.clamp(1, HIGHEST);
    let pose = pose(age, combo, hit.chained, motion);
    let key = match combo {
        HIGHEST => keys::DANGER,
        _ => keys::ACCENT,
    };
    let card = Card {
        icon: "COPS_TAKENOUT_ICON",
        key,
        title: wreck.car.clone(),
        figure: format!("+{}", grouped(wreck.bounty)),
        unit: t!("hud-pursuit-bounty-label"),
        height: HEIGHT,
        sizes: SIZES,
        size: 1.0 + LARGER * (combo - 1) as f32,
        slashes: combo,
    };
    let end = match combo {
        1 => 0.0,
        _ => GAP + COMBO_TILE,
    };
    let places = strike::draw(parts, &card, middle, &pose, end);
    if combo > 1 {
        combo_tile(parts, places.end, (combo, pose.size * card.size), age, motion);
    }
    strike::flash(parts, places.card, &pose);
}

/// The multiplier on its white tile: it lands a moment after the card.
fn combo_tile(parts: &mut Parts<'_>, tile: Rect, (combo, size): (u32, f32), age: f32, motion: &Motion) {
    let falling = match motion.pulse_moves {
        true => 1.0 - ramp(age - COMBO_LATE, FALL_S),
        false => 0.0,
    };
    let share = 1.0 - falling * falling;
    parts.dim(share, |parts| {
        parts.tile(tile, keys::TEXT);
        let label = Label::stencil(format!("x{combo}"), COMBO * size * (1.0 + COMBO_FALL * falling * falling));
        parts.text(label.colour(on(keys::TEXT)).justify(centred()), tile);
    });
}

#[cfg(test)]
#[path = "takedown_tests.rs"]
mod tests;
