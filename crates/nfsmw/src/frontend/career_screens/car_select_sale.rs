//! Selling the shown career car from the safe house.

use super::super::car_lot::{Start, sell_start};
use super::{CareerCarSelectLogic, Command, Cx, Key, notice};

impl CareerCarSelectLogic {
    // The confirmation may remove the current car after the dialog has already resumed the list.
    pub(super) fn sync_current(&mut self) {
        if self.coop {
            return;
        }
        let Some(current) = self.read(|career| career.settings.car_handle) else { return };
        let rows = self.rows();
        self.cursor = rows.iter().position(|row| row.key == Key::Owned(current)).unwrap_or(0);
        if !rows.iter().any(|row| row.key == Key::Owned(self.original)) {
            self.original = current;
        }
    }

    pub(super) fn sell(&self, cx: &mut Cx) {
        if self.coop {
            return;
        }
        let Some(handle) = self.shown() else { return };
        match self.read(|career| sell_start(career, handle)) {
            Some(Start::Ask(question)) => cx.send(Command::Confirm(question)),
            Some(Start::Refused(message)) => cx.send(Command::Alert(notice(message))),
            _ => {}
        }
    }
}
