//! The messages of the career's inbox and what the inbox screens do with them (`sms.rs`, `sms_message.rs`): reading,
//! replaying and deleting one, which message the list opened, and which one the next inbox opens by itself.

use std::sync::Mutex;

use nfsmw_career::phone::OpenEffect;
use nfsmw_career::settings::SmsInbox;

use crate::audio::cell_call;
use crate::career::CareerHandle;

/// The message the list opened last: the message screen shows it.
static OPENED: Mutex<Option<u32>> = Mutex::new(None);

pub(super) fn opened() -> Option<u32> {
    *OPENED.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn set_opened(id: u32) {
    *OPENED.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
}

/// The message the next inbox opens at once (the delivery of a message while driving): the original pushes the inbox with
/// that message's slot, and the inbox opens the message over itself (`docs/specs/fe-package-footer.md` section 4).
static OPEN_AT: Mutex<Option<u32>> = Mutex::new(None);

/// Makes the next inbox open message `id`.
pub fn open_at(id: u32) {
    *OPEN_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
}

pub(super) fn take_open_at() -> Option<u32> {
    OPEN_AT.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Marks message `id` read, as opening it does (state 4). Returns what the opening asks for (the voice of an unread
/// story message), or `None` when the id is not in the list.
pub fn mark_read(inbox: &mut SmsInbox, id: u32) -> Option<OpenEffect> {
    inbox.open_message(id)
}

/// The id to replay for message `id`: a listed story message. Tips and unlisted messages replay nothing.
pub fn replay_id(inbox: &SmsInbox, id: u32) -> Option<u32> {
    inbox.replay(id).map(|_| id)
}

/// Deletes message `id` as the delete action does: its slot goes back to state 0. False for an id with no slot.
pub fn delete_message(inbox: &mut SmsInbox, id: u32) -> bool {
    inbox.delete(id)
}

/// Opens message `id` as the player does: it is marked read, and an unread story message asks for its voice.
pub fn open_message(id: u32) {
    let effect = CareerHandle::shared().with(|career| mark_read(&mut career.settings.sms, id)).flatten();
    if effect.is_some_and(|effect| effect.play_voice.is_some()) {
        cell_call::request(id);
    }
}

/// Replays the voice of message `id`, cutting the line in progress. Only a listed story message replays.
pub fn replay_voice(id: u32) {
    let Some(id) = CareerHandle::shared().with(|career| replay_id(&career.settings.sms, id)).flatten() else {
        return;
    };
    cell_call::replay(id);
}

/// Deletes message `id` from the career's inbox.
pub fn delete(id: u32) {
    CareerHandle::shared().with(|career| delete_message(&mut career.settings.sms, id));
}
