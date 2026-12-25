//! What the screen stack asks of the backdrop: its look and the camera's pose.

use super::{Look, Screens};

impl Screens {
    /// The backdrop the stack wants: the look of the topmost screen that names one (its own, or the one its file name has).
    pub fn look(&self) -> Option<Look> {
        self.stack.iter().rev().find_map(|s| s.logic.look().or_else(|| s.look.clone()))
    }

    /// The package of the screen on top.
    pub fn top_id(&self) -> Option<blackbox_feng::PackageId> {
        self.stack.last().map(|s| s.id)
    }

    /// The looks the player can switch to with one press on the screen [`Self::look`] comes from, nearest first.
    pub fn nearby_looks(&self) -> Vec<Look> {
        let top = self.stack.iter().rev().find(|s| s.logic.look().is_some());
        top.map(|s| s.logic.nearby_looks()).unwrap_or_default()
    }

    /// Whether the screen on top wants the camera at the safe house's board.
    pub fn faces_board(&self) -> bool {
        self.stack.last().is_some_and(|s| s.logic.faces_board())
    }

    /// The pose collection the camera goes to: the topmost screen that asks for one (`factory::pose_for`). A screen that
    /// closes gives it back to the one below.
    pub fn pose(&self) -> Option<&'static str> {
        self.stack.iter().rev().find_map(|s| s.logic.pose().or(s.pose))
    }
}
