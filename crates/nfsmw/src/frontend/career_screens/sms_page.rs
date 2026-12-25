//! The inbox and an open message for a look that lays them out itself (`ListScreen::Messages`): the messages as rows with
//! the two tabs over them (`MenuStyle::Shop`), and a message as a sheet with its sender and text (`MenuStyle::Letter`).

use blackbox_text::label_hash;
use nfsmw_career::phone::{InboxTab, ListEntry, from_label_for, label_for, subject_label_for};

use super::sms::lookup;
use crate::i18n::t;
use crate::ui::Text;
use crate::ui::theme::custom::menu::shop::FIRST_FILTER;
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuList, MenuStyle, MenuValue, PartCard, PartRow};

/// The tabs in the order they stand, and the game's names of them.
const TABS: [(InboxTab, &str); 2] = [(InboxTab::Story, "SMS_VOICE"), (InboxTab::Tips, "SMS_TEXT")];

/// What the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Picked {
    Tab(InboxTab),
    Row(usize),
}

/// What entry `row` of the page is.
pub(super) fn picked(row: usize) -> Picked {
    let tab = row.checked_sub(FIRST_FILTER).and_then(|tab| TABS.get(tab));
    tab.map_or(Picked::Row(row), |(tab, _)| Picked::Tab(*tab))
}

fn page(title: String, style: MenuStyle) -> MenuList {
    MenuList {
        title,
        message: String::new(),
        entries: Vec::new(),
        selected: 0,
        first: 0,
        hints: Vec::new(),
        style,
        nudge: None,
        scroll: 0.0,
        aspect: DEFAULT_ASPECT,
    }
}

/// The page's title. The package's text ends in an arrow to its list.
fn title() -> String {
    lookup("SMS_MAILBOXES").trim_end_matches(['>', ' ']).to_owned()
}

/// The messages `entries` of `tab`, the highlight on `at` and the first row shown `first`.
pub(super) fn inbox(tab: InboxTab, entries: &[ListEntry], (at, first): (usize, usize)) -> MenuList {
    let row = |(i, entry): (usize, &ListEntry)| {
        let label = lookup(&subject_label_for(entry.id));
        let card = (i == at).then(|| Box::new(card(tab, &label, entry.id)));
        let value = MenuValue::Part(PartRow { part: true, new: entry.unread, card, ..PartRow::default() });
        MenuEntry { value, ..MenuEntry::plain(label, true) }
    };
    let mut rows: Vec<MenuEntry> = entries.iter().enumerate().map(row).collect();
    // The tabs hang on the selected row, so an empty tab has one that says so.
    if rows.is_empty() {
        let card = PartCard { name: String::new(), ..card(tab, "", 0) };
        let value = MenuValue::Part(PartRow { card: Some(Box::new(card)), ..PartRow::default() });
        rows.push(MenuEntry { value, ..MenuEntry::plain(t!("menus-inbox-empty"), false) });
    }
    MenuList { entries: rows, selected: at, first, ..page(title(), MenuStyle::Shop) }
}

/// What is said of message `id` before it is opened: the subject and the sender. Opening it is what reads it.
fn card(tab: InboxTab, subject: &str, id: u32) -> PartCard {
    let sender = match id {
        0 => Vec::new(),
        id => vec![lookup(&from_label_for(id))],
    };
    PartCard {
        name: subject.to_owned(),
        lines: sender,
        filters: TABS.iter().map(|(_, label)| tab_name(label)).collect(),
        filter: TABS.iter().position(|(other, _)| *other == tab).unwrap_or(0),
        ..PartCard::default()
    }
}

fn tab_name(label: &str) -> String {
    Text::Game(label_hash(label)).resolve().unwrap_or_default()
}

/// Message `id`, scrolled `first` lines down.
pub(super) fn letter(id: u32, first: usize) -> MenuList {
    MenuList {
        entries: vec![MenuEntry::plain(lookup(&from_label_for(id)), true)],
        message: body(id),
        scroll: first as f32,
        ..page(lookup(&subject_label_for(id)), MenuStyle::Letter)
    }
}

/// The text of message `id`.
pub(super) fn body(id: u32) -> String {
    lookup(&label_for(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(count: u32) -> Vec<ListEntry> {
        (0..count).map(|i| ListEntry { id: 10 + i, sequence: 1, unread: i == 0 }).collect()
    }

    fn part(list: &MenuList, row: usize) -> &PartRow {
        match &list.entries[row].value {
            MenuValue::Part(part) => part,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_inbox_marks_unread_messages_and_tells_of_the_selected_one() {
        let list = inbox(InboxTab::Tips, &rows(3), (1, 0));
        assert_eq!((list.entries.len(), list.selected), (3, 1));
        assert!(part(&list, 0).new && !part(&list, 1).new);
        let card = part(&list, 1).card.as_ref().expect("the selected message has a card");
        assert_eq!((card.filters.len(), card.filter), (2, 1));
        assert!(part(&list, 0).card.is_none());
    }

    #[test]
    fn an_empty_tab_keeps_the_tabs() {
        let list = inbox(InboxTab::Story, &[], (0, 0));
        assert_eq!(list.entries.len(), 1);
        assert!(!list.entries[0].enabled);
        assert_eq!(part(&list, 0).card.as_ref().map(|card| card.filters.len()), Some(2));
    }

    #[test]
    fn a_press_over_the_rows_is_on_a_tab() {
        assert_eq!(picked(2), Picked::Row(2));
        assert_eq!(picked(FIRST_FILTER + 1), Picked::Tab(InboxTab::Tips));
    }
}
