//! The garage's questions for a look that draws dialogs itself (`MenuStyle::Dialog`): without this the look has nothing to
//! draw in the dialog's slot, and the garage would wait for an answer nobody can see.

use super::{Dialog, Page, confirm};
use crate::i18n::game;
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuList, MenuStyle};

/// "Attention", the heading of a warning.
const ATTENTION: u32 = 0x6fd9_1524;

impl Dialog {
    /// Whether the look in use draws this question. The tuning page's own run on `InGameDialog.fng`, which has no slot.
    pub(super) fn takes_list(&self, list_look: bool) -> bool {
        list_look && !matches!(self.page, Page::TuningDiscard | Page::TuningError)
    }

    pub(super) fn question(&self) -> MenuList {
        let warns = matches!(self.page, Page::Delete | Page::InsufficientFunds);
        let title = warns.then(|| game(ATTENTION)).flatten().unwrap_or_else(|| self.page.title());
        let message = message_label(self.page).and_then(game).unwrap_or_else(|| "Discard your changes?".into());
        let answers: &[u32] = match self.notice() {
            true => &[confirm::CONTINUE],
            false => &[confirm::YES, confirm::NO],
        };
        let entries: Vec<_> =
            answers.iter().map(|label| MenuEntry::plain(game(*label).unwrap_or_default(), true)).collect();
        MenuList {
            title,
            message,
            selected: usize::from(!self.yes).min(entries.len() - 1),
            entries,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Dialog,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }
}

/// The question the page asks, as the game's language has it. Leaving with changes has the remake's own words.
pub(super) fn message_label(page: Page) -> Option<u32> {
    match page {
        Page::Delete => Some(0x4f68_196e),
        Page::InsufficientFunds => Some(0x0a98_4a42),
        Page::MaxPerformance => Some(0x892c_b612),
        Page::Checkout { backroom: true, .. } => Some(0x0481_0898),
        Page::Checkout { quick: true, .. } => Some(0x71d9_e710),
        Page::Checkout { .. } => Some(0x8eba_a44b),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::garage_ui::GarageUi;

    fn question(page: Page, yes: bool) -> MenuList {
        Dialog { yes, ..Dialog::new(GarageUi::new(), page) }.question()
    }

    #[test]
    fn a_question_has_two_answers_and_starts_on_no() {
        let list = question(Page::Checkout { backroom: false, quick: false }, false);
        assert_eq!((list.entries.len(), list.selected, list.style), (2, 1, MenuStyle::Dialog));
        assert_eq!(question(Page::Leave, true).selected, 0);
        assert_eq!(question(Page::Leave, false).message, "Discard your changes?");
    }

    #[test]
    fn a_notice_has_one_answer() {
        let list = question(Page::InsufficientFunds, false);
        assert_eq!((list.entries.len(), list.selected), (1, 0));
    }

    #[test]
    fn the_tuning_pages_questions_keep_their_package() {
        let takes = |page| Dialog::new(GarageUi::new(), page).takes_list(true);
        assert!(!takes(Page::TuningDiscard) && takes(Page::Delete));
        assert!(!Dialog::new(GarageUi::new(), Page::Delete).takes_list(false), "the original look");
    }
}
