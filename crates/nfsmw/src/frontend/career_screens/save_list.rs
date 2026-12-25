//! The save prompt and the profile list as the list looks draw them (`logic/look.rs`): the question is a dialog with its
//! two answers, and the profiles are a page of rows that covers the menu it was opened from.

use super::{AliasListLogic, ListMode, SavePromptLogic, question, title_label};
use super::{NO_LABEL, SAVE_QUESTION, YES_LABEL};
use crate::i18n::t;
use crate::ui::Text;
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuList, MenuStyle};

/// A list of `style` with nothing but its text and its rows; the frontend fills in the hints and the aspect.
fn page(style: MenuStyle, title: String, message: String, entries: Vec<MenuEntry>) -> MenuList {
    MenuList {
        title,
        message,
        entries,
        selected: 0,
        first: 0,
        hints: Vec::new(),
        style,
        nudge: None,
        scroll: 0.0,
        aspect: DEFAULT_ASPECT,
    }
}

impl SavePromptLogic {
    /// The question with Yes above No.
    pub(super) fn as_list(&self) -> MenuList {
        let game = |label: u32| MenuEntry::plain(Text::Game(label).resolve().unwrap_or_default(), true);
        let template = Text::Game(SAVE_QUESTION).resolve();
        let message = question(template.as_deref(), self.alias.as_deref());
        let list = page(MenuStyle::Dialog, String::new(), message, vec![game(YES_LABEL), game(NO_LABEL)]);
        MenuList { selected: usize::from(!self.yes), ..list }
    }
}

impl AliasListLogic {
    /// The profiles, one to a row.
    pub(super) fn as_list(&self) -> MenuList {
        let title = Text::Game(title_label(self.mode)).resolve().unwrap_or_default();
        let message = match self.mode {
            ListMode::Load => t!("career-load-hint"),
            ListMode::Delete => t!("career-delete-hint"),
        };
        let entries = self.aliases.iter().map(|alias| MenuEntry::plain(alias.clone(), true)).collect();
        MenuList { selected: self.selected, first: self.first, ..page(MenuStyle::Sub, title, message, entries) }
    }

    /// Selects the profile at `row`, keeping it inside the window the package shows.
    pub(super) fn select(&mut self, row: usize) {
        self.selected = row.min(self.aliases.len().saturating_sub(1));
        self.first = self.first.clamp((self.selected + 1).saturating_sub(super::ROWS), self.selected);
    }
}
