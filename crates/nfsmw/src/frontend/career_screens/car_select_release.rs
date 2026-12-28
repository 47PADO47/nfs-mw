//! What Accept asks on an impounded car: how to release it (`docs/specs/busted-aftermath.md` section 4).

use nfsmw_career::economy::aftermath::{ReleaseDialog, release_dialog};

use super::super::car_select_view::{LABEL_RELEASE, LABEL_USE_MARKER};
use super::{CarSelectAction, TEXT_CANNOT_RELEASE, cost_of, notice, record_of};
use crate::career::Career;
use crate::frontend::confirm::{Confirm, Look};
use crate::frontend::logic::Command;
use crate::i18n::fmt::grouped;
use crate::ui::Text;

const TEXT_MARKER_RELEASE: u32 = 0xed4d_d591;
const TEXT_FEE_QUESTION: u32 = 0xcad5_722e;

/// What Accept does on the car with this handle: the release choice for an impounded car, nothing (leave) for a free one.
pub(super) fn accept_command(career: &Career, handle: u32) -> Option<Command> {
    let record = record_of(career, handle)?;
    if record.is_free_to_drive() {
        return None;
    }
    let cost = cost_of(career, handle);
    let fee = nfsmw_career::stable::impound::release_fee(cost);
    let release = |marker: bool| Command::CareerCar(CarSelectAction::Release { handle, marker });
    let fee_question = || {
        let template = Text::Game(TEXT_FEE_QUESTION).resolve().unwrap_or_default();
        let fee = grouped(i64::from(fee));
        Confirm::new(Text::Literal(blackbox_text::printf::fill(&template, &[fee.as_str()])), release(false))
    };
    Some(match release_dialog(record, &career.settings, cost, &career.markers) {
        ReleaseDialog::Cannot | ReleaseDialog::Choose { cash: false, marker: false } => {
            Command::Alert(notice(Text::Game(TEXT_CANNOT_RELEASE)))
        }
        ReleaseDialog::Choose { cash: true, marker: false } => Command::Confirm(fee_question()),
        ReleaseDialog::Choose { cash: false, marker: true } => {
            let mut ask = Confirm::new(Text::Game(TEXT_MARKER_RELEASE), release(true)).looking(Look::Selection);
            ask.yes = Text::Game(LABEL_USE_MARKER);
            Command::Confirm(ask)
        }
        ReleaseDialog::Choose { cash: true, marker: true } => {
            let mut ask = Confirm::new(Text::Game(TEXT_MARKER_RELEASE), release(true)).looking(Look::Selection);
            ask.yes = Text::Game(LABEL_USE_MARKER);
            ask.no = Text::Game(LABEL_RELEASE);
            Command::Confirm(ask.or_else(Command::Confirm(fee_question())))
        }
    })
}
