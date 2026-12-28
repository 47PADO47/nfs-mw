//! How long ago a menu opened and how long ago its selection moved, which is all its animations need
//! (`docs/specs/custom-hud/menus.md`). A theme builds a new component every frame, so the clock of each menu is kept
//! here, by slot, in a cell the theme holds.
//!
//! What a menu says about its selected entry comes in when its words change, not when the selection moves: the car's name
//! stands still while the player goes through what can be done to it ([`PaceCell::told`]).
//!
//! A menu counts as opened when its slot was not drawn for [`GAP`], or shows a list with another title. With motion
//! reduction every age is past the end of every animation, so the screen is drawn at rest.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

use blackbox_ui::SlotId;

/// A slot not drawn for this long, in seconds, was closed.
const GAP: f32 = 0.25;
/// An age past the end of every animation.
const LONG_AGO: f32 = 1.0e6;

/// The ages, in seconds, a menu animates by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// Since the list appeared.
    pub open: f32,
    /// Since the selection moved. As long as `open` until it first does.
    pub moved: f32,
    /// The row the selection left, when it moved.
    pub left: Option<usize>,
    /// The host clock, for what moves all the time. It stands still with motion reduction.
    pub clock: f32,
}

impl Pace {
    /// A menu at rest: nothing moves.
    pub const REST: Pace = Pace { open: LONG_AGO, moved: LONG_AGO, left: None, clock: 0.0 };
}

impl Default for Pace {
    fn default() -> Self {
        Self::REST
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Clock {
    title: String,
    selected: usize,
    left: Option<usize>,
    opened: f32,
    moved: f32,
    seen: f32,
    /// What each part of the page says, as a hash, and since when.
    told: Vec<(&'static str, u64, f32)>,
}

/// The menus' clocks by slot. Clones share one map.
#[derive(Clone, Debug, Default)]
pub struct PaceCell {
    clocks: Arc<Mutex<HashMap<SlotId, Clock>>>,
}

impl PaceCell {
    /// The ages of the menu on `slot` at `time` on the host clock, which shows the list `title` with the entry
    /// `selected` selected. With motion `reduced` the clocks run on, but the menu is at rest.
    pub fn of(&self, slot: SlotId, (title, selected): (&str, usize), time: f32, reduced: bool) -> Pace {
        let mut clocks = self.clocks.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh =
            |told| Clock { title: title.to_owned(), selected, left: None, opened: time, moved: time, seen: time, told };
        let clock = clocks.entry(slot).or_insert_with(|| fresh(Vec::new()));
        let closed = !(0.0..=GAP).contains(&(time - clock.seen));
        if closed || clock.title != title {
            // The next page of the same menu may say what the last one said.
            let told = std::mem::take(&mut clock.told);
            *clock = fresh(told.into_iter().filter(|_| !closed).collect());
        }
        clock.seen = time;
        if clock.selected != selected {
            *clock = Clock { left: Some(clock.selected), selected, moved: time, ..clock.clone() };
        }
        match reduced {
            true => Pace::REST,
            false => Pace { open: time - clock.opened, moved: time - clock.moved, left: clock.left, clock: time },
        }
    }

    /// Since when, in seconds at `time`, the `part` of the menu on `slot` says `words`. Ask after [`Self::of`].
    pub fn told(&self, slot: SlotId, (part, words): (&'static str, impl Hash), time: f32) -> f32 {
        let mut clocks = self.clocks.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(clock) = clocks.get_mut(&slot) else { return LONG_AGO };
        let mut hasher = DefaultHasher::new();
        words.hash(&mut hasher);
        let now = (part, hasher.finish(), time);
        let Some(known) = clock.told.iter_mut().find(|known| known.0 == part) else {
            clock.told.push(now);
            return 0.0;
        };
        if known.1 != now.1 {
            *known = now;
        }
        time - known.2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOT: SlotId = SlotId::new(20);

    #[test]
    fn a_menu_ages_from_when_it_opened_and_its_selection_from_when_it_moved() {
        let cell = PaceCell::default();
        assert_eq!(cell.of(SLOT, ("Main", 0), 10.0, false).open, 0.0);
        let still = cell.of(SLOT, ("Main", 0), 10.2, false);
        assert!((still.open - 0.2).abs() < 1e-4 && (still.moved - 0.2).abs() < 1e-4 && still.left.is_none());
        let moved = cell.of(SLOT, ("Main", 2), 10.3, false);
        assert_eq!((moved.moved, moved.left), (0.0, Some(0)));
        assert!((moved.open - 0.3).abs() < 1e-4, "moving does not open it again");
    }

    #[test]
    fn another_title_or_a_gap_opens_the_menu_again() {
        let cell = PaceCell::default();
        cell.of(SLOT, ("Main", 0), 1.0, false);
        assert_eq!(cell.of(SLOT, ("Options", 0), 1.1, false).open, 0.0);
        cell.of(SLOT, ("Options", 0), 1.2, false);
        assert_eq!(cell.of(SLOT, ("Options", 0), 3.0, false).open, 0.0, "it was closed in between");
    }

    #[test]
    fn words_age_from_when_they_changed_whatever_the_selection_does() {
        let cell = PaceCell::default();
        let told = |title, selected, words: &str, time| {
            cell.of(SLOT, (title, selected), time, false);
            cell.told(SLOT, ("name", words), time)
        };
        assert_eq!(told("Customize", 0, "Lancer", 1.0), 0.0);
        assert!((told("Customize", 1, "Lancer", 1.2) - 0.2).abs() < 1e-4, "the selection moved, the car did not");
        assert!((told("Parts", 0, "Lancer", 1.4) - 0.4).abs() < 1e-4, "nor on the next page");
        assert_eq!(told("Parts", 0, "Supra", 1.5), 0.0);
        assert_eq!(told("Parts", 0, "Supra", 3.0), 0.0, "the menu was closed in between");
    }

    #[test]
    fn motion_reduction_draws_the_menu_at_rest() {
        let cell = PaceCell::default();
        assert_eq!(cell.of(SLOT, ("Main", 0), 1.0, true), Pace::REST);
        assert_eq!(cell.of(SLOT, ("Main", 1), 1.1, true), Pace::REST);
    }
}
