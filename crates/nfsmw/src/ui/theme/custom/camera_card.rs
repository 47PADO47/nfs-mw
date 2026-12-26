//! The card of a speed camera the player drove past, in the `Banner` slot (`docs/specs/custom-hud/feedback.md` section 2):
//! the speed it measured, large enough to read at that speed.
//!
//! ```text
//! ▟▟ [camera] SPEED CAMERA   ▛▛        ▟▟ [camera] TOO SLOW!   ▛▛
//! ▟▟ [camera] +347 KM/H      ▛▛        ▟▟ [camera] 124 KM/H    ▛▛
//! ```
//!
//! The card and its rhythm are the takedown card's ([`strike`]), as both play the same script in the original. The camera
//! also flashes a second time on its tile once the card stands. A camera soon after the one before strikes the card that is
//! up with its own speed. Only the player's own cameras are told, as in the original: the totals are on the leaderboard.

use super::parts::Parts;
use super::shape::Shape;
use super::strike::{self, CARD_S, Card, Pose, SETTLE_S};
use super::tokens::{Motion, keys, ramp};
use super::words::speed;
use crate::hud::{HudEvent, HudState, LABEL_TOO_SLOW, game_word};
use crate::i18n::t;
use crate::settings::SpeedUnits;

/// The card at scale 1: its height, and the text sizes: the small line, the speed and the unit.
pub const HEIGHT: f32 = 54.0;
const SIZES: (f32, f32, f32) = (12.5, 41.0, 13.0);
/// When the camera flashes for the second time, and how long that takes, seconds.
const SECOND_S: f32 = SETTLE_S - 0.04;
const SECOND_FLASH_S: f32 = 0.16;

/// A camera the player drove past.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub kmh: f32,
    /// Whether it counts. In free roam a camera asks a speed; in a race every one counts.
    pub passed: bool,
    /// The frame of events it came with.
    frame: u64,
    /// Elapsed seconds when it came.
    pub since: f32,
    /// Whether the card of the camera before it was still up.
    pub chained: bool,
}

impl Shot {
    /// Whether its card is up at `now`.
    pub fn up(&self, now: f32) -> bool {
        (0.0..CARD_S).contains(&(now - self.since))
    }

    /// How the card stands `age` seconds after the shot.
    fn pose(&self, age: f32, motion: &Motion) -> Pose {
        strike::pose(age, 1.0, self.chained, motion)
    }

    /// How much of the card shows at `now`, 0 to 1.
    pub fn opacity(&self, now: f32, motion: &Motion) -> f32 {
        match self.up(now) {
            true => self.pose(now - self.since, motion).opacity,
            false => 0.0,
        }
    }
}

/// The shot after the frame `hud` at `now`: a camera among the frame's new events, else the one before it.
pub fn shot(old: Option<Shot>, hud: &HudState, now: f32) -> Option<Shot> {
    if old.is_some_and(|old| old.frame == hud.events_frame) {
        return old;
    }
    let camera = hud.events.iter().rev().find_map(|event| match *event {
        HudEvent::SpeedTrap { kmh, passed } => Some((kmh, passed)),
        _ => None,
    });
    let Some((kmh, passed)) = camera else { return old };
    let chained = old.is_some_and(|old| old.up(now));
    Some(Shot { kmh, passed, frame: hud.events_frame, since: now, chained })
}

/// Draws the card of `shot`, `age` seconds after it, round `middle` ([`strike::middle`]), the speed in `units`.
pub fn draw(parts: &mut Parts<'_>, shot: &Shot, age: f32, (middle, units): (f32, SpeedUnits), motion: &Motion) {
    let (value, unit) = speed(shot.kmh, units);
    let (key, title, figure) = match shot.passed {
        true => (keys::ACCENT, t!("hud-camera-title"), format!("+{value}")),
        false => (keys::DANGER, game_word(LABEL_TOO_SLOW, "Too Slow!"), value.to_string()),
    };
    let card = Card {
        icon: "SPEEDTRAP_FLASHER_ICON",
        key,
        title,
        figure,
        unit,
        height: HEIGHT,
        sizes: SIZES,
        size: 1.0,
        slashes: 1,
    };
    let pose = shot.pose(age, motion);
    let places = strike::draw(parts, &card, middle, &pose, 0.0);
    strike::flash(parts, places.card, &pose);
    let second = second_flash(age, motion);
    if second > 0.0 {
        let tile = places.tile;
        let light = parts.colour(keys::TEXT, 0.8 * second);
        let burst = Shape::new().light((tile.x, tile.y), (1.6 * tile.w, 1.6 * tile.h), light);
        parts.shape(burst.slab(tile, parts.colour(keys::TEXT, 0.6 * second)));
    }
}

/// How strong the camera's second flash is, 0 to 1. None without motion.
fn second_flash(age: f32, motion: &Motion) -> f32 {
    if !motion.pulse_moves || age < SECOND_S {
        return 0.0;
    }
    let gone = ramp(age - SECOND_S, SECOND_FLASH_S);
    (1.0 - gone) * (1.0 - gone)
}

#[cfg(test)]
#[path = "camera_card_tests.rs"]
mod tests;
