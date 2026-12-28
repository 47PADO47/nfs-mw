//! How a message of the HUD comes and goes (`docs/specs/custom-hud/visual-identity.md` section 7): the calls at the top,
//! the notices at the side, the countdown and the card at the end of a chase. One family: the ground opens quickly, the words
//! rise onto it a moment later and a light runs over it once; it goes in half that time, the words first.
//!
//! Without motion a message only fades.

use blackbox_ui::Rect;

use super::parts::Parts;
use super::shape::{Shape, clear, ease_out};
use super::tokens::{Motion, keys, ramp};

/// Coming, seconds: the ground opens, the words follow after a moment, and the light runs over it.
pub const OPEN_S: f32 = 0.20;
const WORDS_FROM: f32 = 0.02;
const WORDS_S: f32 = 0.13;
const LIGHT_FROM: f32 = 0.10;
const LIGHT_S: f32 = 0.40;
/// Going, seconds, and the share of it the words take.
pub const LEAVE_S: f32 = 0.14;
const WORDS_LEAVE: f32 = 0.85;
/// How far the words rise, units at scale 1, how far open the ground starts, and how much of it closes.
const RISE: f32 = 6.0;
const FROM: f32 = 0.3;
const CLOSES: f32 = 0.35;
/// The light: its half width as a share of the ground, and its strength.
const LIGHT_WIDTH: f32 = 0.08;
const LIGHT: f32 = 0.30;

/// A message at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// Of all of it, 0 to 1.
    pub opacity: f32,
    /// How far open its ground is, 1 in place.
    pub open: f32,
    /// How much of the words shows, and how far under their place they are, units at scale 1.
    pub words: f32,
    pub rise: f32,
    /// How far the light has run over it, while it does.
    pub light: Option<f32>,
}

impl Stand {
    pub const STILL: Self = Self { opacity: 1.0, open: 1.0, words: 1.0, rise: 0.0, light: None };
}

/// The message `age` seconds after it came, with `left` seconds until it is gone (infinite while that is not known).
pub fn stand(age: f32, left: f32, motion: &Motion) -> Stand {
    if !motion.pulse_moves {
        return Stand { opacity: ramp(age, motion.fade_in) * ramp(left, LEAVE_S), ..Stand::STILL };
    }
    let closing = 1.0 - ramp(left, LEAVE_S);
    let come = ease_out(age - WORDS_FROM, WORDS_S);
    let run = ramp(age - LIGHT_FROM, LIGHT_S);
    Stand {
        opacity: ramp(age, 0.05) * (1.0 - closing * closing),
        open: (FROM + (1.0 - FROM) * ease_out(age, OPEN_S)) * (1.0 - CLOSES * closing * closing),
        words: come * (1.0 - ramp(closing, WORDS_LEAVE)),
        rise: RISE * (1.0 - come),
        light: (run > 0.0 && run < 1.0 && closing == 0.0).then_some(run),
    }
}

/// How much of its room in a stack a message takes, 0 to 1: the ones under it make way, and close up as it goes.
pub fn room(age: f32, left: f32, motion: &Motion) -> f32 {
    match motion.pulse_moves {
        true => ease_out(age, OPEN_S) * ramp(left, LEAVE_S),
        false => 1.0,
    }
}

/// The light `run` of its way over `rect`, at depth `z`.
pub fn light(parts: &mut Parts<'_>, rect: Rect, run: f32, z: f32) {
    let half = LIGHT_WIDTH * rect.w;
    let x = rect.min_x() + half + (rect.w - 2.0 * half) * run;
    let bright = parts.colour(keys::TEXT, LIGHT * (1.0 - run));
    let side = |way: f32| Rect::new(x + way * half / 2.0, rect.y, half, rect.h);
    let shape = Shape::new().at_depth(z);
    parts.shape(shape.shaded(side(-1.0), [clear(bright), bright]).shaded(side(1.0), [bright, clear(bright)]));
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: f32 = f32::INFINITY;

    #[test]
    fn it_is_in_place_soon_and_gone_sooner() {
        let at = |age, left| stand(age, left, &Motion::FULL);
        assert_eq!(at(0.0, LONG).opacity, 0.0);
        assert_eq!(at(1.0, LONG), Stand::STILL);
        assert!(at(0.08, LONG).words < at(0.08, LONG).open, "the ground comes before the words");
        assert!(at(1.0, 0.08).words < at(1.0, 0.08).opacity, "and goes after them");
        assert_eq!(at(1.0, 0.0).opacity, 0.0);
        const { assert!(LEAVE_S < OPEN_S) };
    }

    #[test]
    fn without_motion_it_only_fades() {
        for (age, left) in [(0.0, LONG), (0.07, LONG), (1.0, 0.05)] {
            let still = stand(age, left, &Motion::REDUCED);
            assert_eq!(Stand { opacity: 1.0, ..still }, Stand::STILL);
            assert!(still.opacity < 1.0);
            assert_eq!(room(age, left, &Motion::REDUCED), 1.0);
        }
    }
}
