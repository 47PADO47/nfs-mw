//! The messages of Palmont's story in the phone's inbox. The game's own 150 messages have a slot each in the profile and
//! their text in the language table; these have neither. They get numbers above the game's, their texts come from the story
//! and what the player did with them is in [`super::progress`].

use nfsmw_career::phone::{InboxTab, ListEntry};

use super::progress::Progress;
use super::story::{Message, story};

/// The number of the story's first message.
const FIRST: u32 = 100_000;

/// The number of the story's message `id`.
pub fn number(id: &str) -> Option<u32> {
    Some(FIRST + u32::try_from(story().number_of(id)?).ok()?)
}

fn message(number: u32) -> Option<&'static Message> {
    story().message(number.checked_sub(FIRST)? as usize)
}

pub fn sender(number: u32) -> Option<String> {
    message(number).map(|message| story().sender(message).to_owned())
}

pub fn subject(number: u32) -> Option<String> {
    message(number).map(|message| message.subject.clone())
}

pub fn body(number: u32) -> Option<String> {
    message(number).map(|message| message.body.clone())
}

/// The story's messages for a tab of the inbox, newest first, and whether any message is unread. They are all on the tab of
/// the messages without a voice.
pub fn list(tab: InboxTab) -> (Vec<ListEntry>, bool) {
    let mut all = Progress::load().map(|progress| entries(&progress)).unwrap_or_default();
    let unread = all.iter().any(|entry| entry.unread);
    if tab == InboxTab::Story {
        all.clear();
    }
    (all, unread)
}

fn entries(progress: &Progress) -> Vec<ListEntry> {
    let kept = progress.messages().iter().enumerate().rev().filter(|(_, message)| !message.deleted);
    kept.filter_map(|(at, message)| {
        Some(ListEntry { id: number(&message.id)?, sequence: u16::try_from(at).ok()?, unread: !message.read })
    })
    .collect()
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
    let Some(message) = message(number) else { return false };
    Progress::note(|progress| progress.message_mut(&message.id).map(&change));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inbox_lists_the_newest_first_and_leaves_out_what_is_deleted_or_no_longer_told() {
        let mut progress = Progress::default();
        for id in ["arrival-papers", "a message of an older story", "arrival-bets", "pruitt-next"] {
            progress.deliver(id);
        }
        progress.message_mut("arrival-papers").unwrap().read = true;
        progress.message_mut("arrival-bets").unwrap().deleted = true;
        let list: Vec<_> = entries(&progress).iter().map(|entry| (entry.id, entry.unread)).collect();
        assert_eq!(list, [(number("pruitt-next").unwrap(), true), (number("arrival-papers").unwrap(), false)]);
    }

    #[test]
    fn the_games_own_messages_are_not_ours() {
        assert!((0..150).all(|id| body(id).is_none() && !nfsmw_career::phone::is_known(FIRST + id)));
        let first = number("arrival-papers").unwrap();
        assert!(sender(first).is_some() && subject(first).is_some() && body(first).is_some());
        assert!(!nfsmw_career::phone::is_story(first), "it has no voice");
    }
}
