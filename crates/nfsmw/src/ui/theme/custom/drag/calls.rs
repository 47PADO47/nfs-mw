//! The call that rates a shift on the drag strip: which one is up, from the gear and the gearbox's verdict
//! (`hud/drag.rs` finds the original's the same way), and the game's words for it.

use blackbox_vehicle::drivetrain::DragShift;

use crate::hud::{HudState, game_word};

/// How long a call stays up, seconds: the length of the original's scripts.
pub const CALL_S: f32 = 1.9;
/// The revs, as a share of the red line, from which a shift counts as perfect when the gearbox tells no verdict.
const PERFECT_OF_RED_LINE: f32 = 0.95;

/// A shift that was rated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Call {
    pub verdict: DragShift,
    /// Elapsed seconds when the shift was made.
    since: f32,
}

impl Call {
    /// The game's words for the verdict.
    pub fn words(self) -> String {
        let (label, english) = match self.verdict {
            DragShift::Early => (0x2202_B5B9, "Early Shift"),
            DragShift::Good => (0x27D2_DD45, "Good Shift"),
            DragShift::Perfect => (0x0598_B065, "Perfect Shift!"),
            DragShift::OverRev => (0xDF61_B3E5, "Over Rev"),
        };
        game_word(label, english)
    }
}

/// The last shift, and the gear and revs of the frame before.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Calls {
    gear: i32,
    rpm: f32,
    call: Option<Call>,
}

impl Calls {
    /// Takes the frame `hud` at `now`: a change up from a forward gear is rated, once.
    pub fn update(&mut self, hud: &HudState, now: f32) {
        if !hud.drag {
            *self = Self::default();
            return;
        }
        let up = self.gear >= 1 && hud.gear > self.gear;
        let revs = std::mem::replace(&mut self.rpm, hud.rpm);
        self.gear = hud.gear;
        if !up {
            return;
        }
        let verdict = match hud.telemetry.drag {
            Some(drag) => drag.last,
            None => (revs >= hud.red_line * PERFECT_OF_RED_LINE).then_some(DragShift::Perfect),
        };
        self.call = verdict.map(|verdict| Call { verdict, since: now }).or(self.call);
    }

    /// The call that is up at `now`, and its age.
    pub fn up(&self, now: f32) -> Option<(Call, f32)> {
        let call = self.call?;
        let age = (now - call.since).max(0.0);
        (age < CALL_S).then_some((call, age))
    }
}
