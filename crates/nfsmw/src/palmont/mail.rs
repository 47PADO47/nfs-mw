//! The one message of Palmont in the phone's inbox, which tells of its races. The game's own 150 messages have a slot each in
//! the profile and their text in the language table; this one has neither. It gets a number above the game's, and what the
//! player did with it is in [`super::progress`].

use std::sync::atomic::{AtomicUsize, Ordering};

use nfsmw_career::phone::{InboxTab, ListEntry};

use super::progress::Progress;
use crate::i18n::{self, Args};

/// The message's number in the inbox.
pub const NUMBER: u32 = 100_000;
/// What a career stores of it.
const WELCOME: &str = "welcome";

pub fn sender(number: u32) -> Option<String> {
    text(number, "palmont-text-sender")
}

pub fn subject(number: u32) -> Option<String> {
    text(number, "palmont-text-subject")
}

pub fn body(number: u32) -> Option<String> {
    text(number, "palmont-text-body")
}

fn text(number: u32, name: &str) -> Option<String> {
    (number == NUMBER).then(|| i18n::text(name, &Args::new()))
}

/// Notes that the message arrives. False when the career has had it, or any message of an older build.
pub fn deliver(progress: &mut Progress) -> bool {
    let first = progress.messages().is_empty();
    if first {
        progress.deliver(WELCOME);
    }
    first
}

/// While the inbox is open the world is paused. Only opening or deleting the message changes its row.
static CHANGES: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
pub struct Inbox {
    revision: Option<usize>,
    rows: Vec<ListEntry>,
}

impl Inbox {
    pub fn list(&mut self, tab: InboxTab) -> (Vec<ListEntry>, bool) {
        self.list_with(tab, CHANGES.load(Ordering::Relaxed), || {
            // The safe house can open before the world is built. Only then consult the next world's settings.
            let enabled = match crate::career::CareerHandle::shared().is_prelude() {
                true => super::wanted(),
                false => crate::carbon_city::joined(),
            };
            enabled.then(Progress::load).flatten()
        })
    }

    fn list_with(
        &mut self,
        tab: InboxTab,
        revision: usize,
        load: impl FnOnce() -> Option<Progress>,
    ) -> (Vec<ListEntry>, bool) {
        if self.revision != Some(revision) {
            self.rows = load().map(|progress| entries(&progress)).unwrap_or_default();
            self.revision = Some(revision);
        }
        let unread = self.rows.iter().any(|entry| entry.unread);
        let rows = match tab {
            InboxTab::Story => Vec::new(),
            InboxTab::Tips => self.rows.clone(),
        };
        (rows, unread)
    }
}

/// The messages of older builds that a career still stores are left out.
fn entries(progress: &Progress) -> Vec<ListEntry> {
    let kept = progress.messages().iter().filter(|message| message.id == WELCOME && !message.deleted);
    kept.map(|message| ListEntry { id: NUMBER, sequence: 0, unread: !message.read }).collect()
}

/// Marks message `number` read. False when it is one of the game's own.
pub fn open(number: u32) -> bool {
    change(number, |message| message.read = true)
}

/// Deletes message `number`. False when it is one of the game's own.
pub fn delete(number: u32) -> bool {
    change(number, |message| message.deleted = true)
}

fn change(number: u32, change: impl Fn(&mut super::progress::Received)) -> bool {
    if number != NUMBER {
        return false;
    }
    Progress::note(|progress| progress.message_mut(WELCOME).map(&change));
    CHANGES.fetch_add(1, Ordering::Relaxed);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_city_means_no_message_or_unread_marker() {
        let mut inbox = Inbox::default();
        let mut progress = Progress::default();
        deliver(&mut progress);
        assert!(inbox.list_with(InboxTab::Tips, 0, || Some(progress)).1);
        assert_eq!(inbox.list_with(InboxTab::Tips, 1, || None), (vec![], false));
    }

    #[test]
    fn an_open_inbox_only_reloads_after_a_change() {
        let mut inbox = Inbox::default();
        let mut progress = Progress::default();
        deliver(&mut progress);
        assert_eq!(inbox.list_with(InboxTab::Story, 0, || Some(progress.clone())), (vec![], true));
        assert_eq!(inbox.list_with(InboxTab::Tips, 0, || panic!("read again")).0, entries(&progress));
        progress.message_mut(WELCOME).unwrap().deleted = true;
        assert_eq!(inbox.list_with(InboxTab::Tips, 1, || Some(progress)), (vec![], false));
    }

    #[test]
    fn the_message_arrives_once_and_can_be_read_and_deleted() {
        let mut progress = Progress::default();
        assert!(entries(&progress).is_empty());
        assert!(deliver(&mut progress) && !deliver(&mut progress));
        assert_eq!(entries(&progress), [ListEntry { id: NUMBER, sequence: 0, unread: true }]);
        progress.message_mut(WELCOME).unwrap().read = true;
        assert!(entries(&progress).iter().all(|entry| !entry.unread));
        progress.message_mut(WELCOME).unwrap().deleted = true;
        assert!(entries(&progress).is_empty() && !deliver(&mut progress), "a deleted message does not come back");
    }

    #[test]
    fn a_career_with_messages_of_an_older_build_hears_and_sees_nothing() {
        let mut progress = Progress::default();
        progress.deliver("arrival-papers");
        assert!(!deliver(&mut progress));
        assert!(entries(&progress).is_empty(), "an unread one is gone too");
    }

    #[test]
    fn the_games_own_messages_are_not_ours() {
        assert!((0..150).all(|id| body(id).is_none()) && !nfsmw_career::phone::is_known(NUMBER));
        for text in [sender(NUMBER), subject(NUMBER), body(NUMBER)] {
            assert!(text.is_some_and(|text| !text.starts_with("palmont-text")));
        }
        assert!(!nfsmw_career::phone::is_story(NUMBER), "it has no voice");
    }
}
