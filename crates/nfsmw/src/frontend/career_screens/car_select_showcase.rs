//! Inspect the preview without accepting it. Keeping the selector on the stack preserves
//! the original handle for Back, even after inspecting a different car.

use super::{Args, CareerCarSelectLogic, CareerRecord, Command, Cx, record_of, screen};

impl CareerCarSelectLogic {
    pub(super) fn can_showcase(&self, record: Option<&CareerRecord>) -> bool {
        !self.coop && record.is_some_and(CareerRecord::is_free_to_drive)
    }

    pub(super) fn showcase(&self, cx: &mut Cx) {
        let Some(handle) = self.shown() else { return };
        if self.read(|career| self.can_showcase(record_of(career, handle))) != Some(true) {
            return;
        }
        let args = Args { showcase_handle: Some(handle), ..Args::default() };
        crate::audio::menu::request(0x44D4_3738);
        cx.send(Command::Push(screen::SHOWCASE.into(), args));
    }
}
