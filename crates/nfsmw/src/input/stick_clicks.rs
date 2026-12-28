//! Both sticks clicked together open the developer tools (`devtools/pad_nav`), so then the right stick's own click must not
//! reach the game: by default it is the next song.
use std::collections::HashSet;

use bevy_input::gamepad::GamepadButton;

/// How long a click of the right stick waits for the left one, seconds. A shorter click counts when it is let go.
const WAIT: f32 = 0.15;

/// What becomes of the click of one controller's right stick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum StickClick {
    #[default]
    Up,
    /// Down for this long, and the left stick may still follow.
    Waiting(f32),
    /// The game has it.
    Given,
    /// It was a click of both sticks: the game never hears of it.
    Taken,
}

impl StickClick {
    /// One frame of `dt` seconds: `held` keeps the right stick's click only when it is one of its own.
    pub(super) fn step(&mut self, held: &mut HashSet<GamepadButton>, dt: f32) {
        let down = held.remove(&GamepadButton::RightThumb);
        let both = down && held.contains(&GamepadButton::LeftThumb);
        let before = *self;
        *self = match (before, down) {
            (_, false) => Self::Up,
            (Self::Taken, true) => Self::Taken,
            (Self::Up | Self::Waiting(_), true) if both => Self::Taken,
            (Self::Up, true) => Self::Waiting(0.0),
            (Self::Waiting(secs), true) if secs + dt < WAIT => Self::Waiting(secs + dt),
            (Self::Waiting(_) | Self::Given, true) => Self::Given,
        };
        let short = !down && matches!(before, Self::Waiting(_));
        if short || *self == Self::Given {
            held.insert(GamepadButton::RightThumb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use GamepadButton::{LeftThumb, RightThumb};

    /// Whether the game has the right stick's click in each frame of 50 ms.
    fn heard(frames: &[&[GamepadButton]]) -> Vec<bool> {
        let mut click = StickClick::default();
        let hear = |held: &&[GamepadButton]| {
            let mut held: HashSet<_> = held.iter().copied().collect();
            click.step(&mut held, 0.05);
            held.contains(&RightThumb)
        };
        frames.iter().map(hear).collect()
    }

    #[test]
    fn a_click_of_its_own_counts_once_when_it_is_let_go() {
        assert_eq!(heard(&[&[RightThumb], &[RightThumb], &[], &[]]), [false, false, true, false]);
    }

    #[test]
    fn a_held_click_counts_after_the_wait_and_until_it_is_let_go() {
        let held: &[GamepadButton] = &[RightThumb];
        assert_eq!(heard(&[held, held, held, held, held, &[]]), [false, false, false, true, true, false]);
    }

    #[test]
    fn both_sticks_together_never_count_whichever_comes_first_or_goes_last() {
        let (right, left, both): (&[_], &[_], &[_]) = (&[RightThumb], &[LeftThumb], &[LeftThumb, RightThumb]);
        assert_eq!(heard(&[right, right, both, right, right, right, right, right, &[]]), [false; 9]);
        assert_eq!(heard(&[left, both, left, &[]]), [false; 4]);
    }
}
