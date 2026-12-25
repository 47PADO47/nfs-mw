//! What the marker screen waits for (`docs/specs/story-flow-2.md`, "The marker screen's timing"). The package plays the opening, the
//! turn of a card and the exit, and tells the screen when each is over. Until then nothing can be picked.

/// A part of the screen's time. The seconds are how long it has waited for the package.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    /// The congratulations, then the cards come up one by one: `dealt` once they do.
    Opening { dealt: bool, waited: f32 },
    /// The player moves over the cards and picks.
    Choosing,
    /// A card turns over.
    Turning { waited: f32 },
    /// The screen goes away.
    Leaving { waited: f32 },
}

/// The longest wait of each part, in seconds. The installed package needs 6.1, 1.8 and 0.5: a package that never answers
/// must not keep the player on the screen.
const OPENING_LIMIT: f32 = 9.0;
const TURNING_LIMIT: f32 = 2.5;
const LEAVING_LIMIT: f32 = 1.0;

impl Stage {
    pub const START: Stage = Stage::Opening { dealt: false, waited: 0.0 };
    pub const TURN: Stage = Stage::Turning { waited: 0.0 };
    pub const LEAVE: Stage = Stage::Leaving { waited: 0.0 };

    /// Adds `dt` seconds to the wait. True when it has taken longer than the package can.
    pub fn wait(&mut self, dt: f32) -> bool {
        let (waited, limit) = match self {
            Stage::Opening { waited, .. } => (waited, OPENING_LIMIT),
            Stage::Turning { waited } => (waited, TURNING_LIMIT),
            Stage::Leaving { waited } => (waited, LEAVING_LIMIT),
            Stage::Choosing => return false,
        };
        *waited += dt;
        *waited > limit
    }

    /// Whether the cards are up, or coming up.
    pub fn dealt(self) -> bool {
        !matches!(self, Stage::Opening { dealt: false, .. })
    }

    /// Whether the screen is past its opening: a card is selected.
    pub fn open(self) -> bool {
        !matches!(self, Stage::Opening { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_that_the_package_never_ends_ends_after_its_limit() {
        for (mut stage, enough) in [(Stage::START, 6.1), (Stage::TURN, 1.8), (Stage::LEAVE, 0.5)] {
            assert!(!stage.wait(enough), "{stage:?} has the time the package needs");
            assert!(stage.wait(3.0), "{stage:?} does not wait for ever");
        }
        assert!(!Stage::Choosing.clone().wait(1.0e6), "the player takes all the time they want");
    }

    #[test]
    fn a_card_is_selected_only_after_the_opening() {
        assert!(!Stage::START.dealt() && !Stage::START.open());
        let dealing = Stage::Opening { dealt: true, waited: 4.0 };
        assert!(dealing.dealt() && !dealing.open());
        assert!(Stage::Choosing.open() && Stage::TURN.open());
    }
}
