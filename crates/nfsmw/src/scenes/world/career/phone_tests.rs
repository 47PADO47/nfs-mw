use super::*;
use nfsmw_career::blacklist::BinState;
use nfsmw_career::phone::is_known;

fn inbox() -> SmsInbox {
    let mut inbox = SmsInbox::new();
    inbox.invalidate_missing(|index| is_known(u32::from(index)));
    inbox
}

/// A frame with nothing going on: the car is ready and the world is free.
fn clear() -> PhoneFacts {
    PhoneFacts { car_ready: true, ..PhoneFacts::default() }
}

#[test]
fn a_clear_frame_lets_the_flush_run() {
    assert!(flush_context(&clear()).can_show());
}

#[test]
fn a_chase_holds_the_flush_back() {
    let facts = PhoneFacts { pursuing: true, ..clear() };
    assert!(!flush_context(&facts).can_show());
}

#[test]
fn a_zone_card_holds_the_flush_back() {
    let facts = PhoneFacts { card_up: true, ..clear() };
    let ctx = flush_context(&facts);
    assert!(!ctx.free_roam && !ctx.can_show());
}

#[test]
fn an_overlay_closes_the_overlay_test_and_the_flush_with_it() {
    let facts = PhoneFacts { overlay_blocked: true, ..clear() };
    let ctx = flush_context(&facts);
    assert!(!ctx.overlay_allowed && !ctx.can_show());
}

#[test]
fn a_race_in_progress_holds_the_flush_back() {
    let facts = PhoneFacts { racing: true, ..clear() };
    assert!(!flush_context(&facts).can_show());
}

#[test]
fn a_car_still_loading_holds_the_flush_back() {
    let facts = PhoneFacts { car_ready: false, ..PhoneFacts::default() };
    assert!(!flush_context(&facts).can_show());
}

#[test]
fn a_queued_message_waits_until_the_world_is_clear_then_lands_unread() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    assert_eq!(phone.add_sms(&mut inbox, 15), AddOutcome::Queued);
    assert!(!phone.logo_due());

    let chase = flush_context(&PhoneFacts { pursuing: true, ..clear() });
    assert!(phone.flush(&mut inbox, &chase).is_none());
    assert_eq!(inbox.pending(), &[15]);
    assert_eq!(inbox.slots[15].state, 0);

    let outcome = phone.flush(&mut inbox, &flush_context(&clear())).expect("the world is clear");
    assert_eq!(outcome.delivered, vec![15]);
    assert_eq!(outcome.open_at, 15);
    assert_eq!(inbox.slots[15].state, 2, "delivered and unread");
    assert!(inbox.pending().is_empty());
    phone.pass(5.9);
    assert!(phone.logo_due(), "the logo stays for six seconds");
    phone.pass(0.2);
    assert!(!phone.logo_due());
}

#[test]
fn a_repeated_send_queues_once_and_a_delivered_message_is_ignored() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    assert_eq!(phone.add_sms(&mut inbox, 15), AddOutcome::Queued);
    assert_eq!(phone.add_sms(&mut inbox, 15), AddOutcome::AlreadyPending);
    phone.flush(&mut inbox, &flush_context(&clear()));
    assert_eq!(phone.add_sms(&mut inbox, 15), AddOutcome::Ignored);
    assert!(inbox.pending().is_empty());
}

#[test]
fn an_immediate_id_is_delivered_at_once_and_its_call_waits_for_processing() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    let outcome = phone.add_sms(&mut inbox, 11);
    assert_eq!(outcome, AddOutcome::Delivered { call: CellCallRequest { id: 11 } });
    assert_eq!(inbox.slots[11].state, 2);
    assert!(inbox.pending().is_empty());
    assert_eq!(phone.take_calls(), vec![CellCallRequest { id: 11 }]);
    assert!(phone.take_calls().is_empty(), "the calls are taken once");
}

#[test]
fn queue_bin_messages_counts_only_the_newly_queued_ids() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    assert_eq!(phone.queue_bin_messages(&mut inbox, &[30, 31, 30]), 2);
    assert_eq!(inbox.pending(), &[30, 31]);
}

#[test]
fn queue_bin_messages_skips_what_the_inbox_already_has() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    inbox.deliver(30);
    assert_eq!(phone.queue_bin_messages(&mut inbox, &[30, 31]), 1);
    assert_eq!(inbox.pending(), &[31]);
}

/// A Blacklist snapshot with `current` as the current bin and the bins in `bins` unlocked.
fn at(current: u8, bins: &[u8]) -> BinSnapshot {
    let unlocked = bins.iter().fold(0u16, |mask, &bin| mask | (1u16 << bin));
    BinSnapshot { current, unlocked }
}

#[test]
fn the_first_frame_of_a_career_queues_nothing() {
    assert!(due_bin_messages(None, at(14, &[])).is_empty());
}

#[test]
fn entering_bin_14_queues_its_two_entry_messages() {
    assert_eq!(due_bin_messages(Some(at(15, &[])), at(14, &[])), vec![125, 126]);
}

#[test]
fn entering_several_bins_at_once_queues_each_entry_from_the_top_down() {
    assert_eq!(due_bin_messages(Some(at(15, &[])), at(13, &[])), vec![125, 126, 30]);
}

#[test]
fn entering_bin_15_from_the_prologue_queues_nothing() {
    assert!(due_bin_messages(Some(at(16, &[])), at(15, &[])).is_empty());
}

#[test]
fn an_unlocked_rival_queues_its_message_once() {
    assert_eq!(due_bin_messages(Some(at(14, &[])), at(14, &[14])), vec![29]);
    assert!(due_bin_messages(Some(at(14, &[14])), at(14, &[14])).is_empty());
}

#[test]
fn an_unchanged_frame_queues_nothing() {
    assert!(due_bin_messages(Some(at(13, &[15])), at(13, &[15])).is_empty());
}

#[test]
fn a_rival_unlocked_in_the_same_frame_as_the_entry_queues_both() {
    assert_eq!(due_bin_messages(Some(at(15, &[])), at(14, &[14])), vec![125, 126, 29]);
}

#[test]
fn rival_unlocked_counts_the_unlocked_and_done_states_only() {
    assert!(rival_is_unlocked(Some(BinState::RivalUnlocked)));
    assert!(rival_is_unlocked(Some(BinState::Done)));
    assert!(!rival_is_unlocked(Some(BinState::RivalLocked)));
    assert!(!rival_is_unlocked(None));
}

#[test]
fn note_bins_queues_each_change_once_and_skips_the_first_frame() {
    let mut seen = None;
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    phone.note_bins(&mut inbox, &mut seen, at(15, &[]));
    assert!(inbox.pending().is_empty(), "the first frame records the state only");

    phone.note_bins(&mut inbox, &mut seen, at(14, &[]));
    assert_eq!(inbox.pending(), &[125, 126]);

    phone.note_bins(&mut inbox, &mut seen, at(14, &[]));
    assert_eq!(inbox.pending(), &[125, 126], "an unchanged frame queues nothing new");

    phone.note_bins(&mut inbox, &mut seen, at(14, &[14]));
    assert_eq!(inbox.pending(), &[125, 126, 29]);
}

#[test]
fn a_waiting_message_and_the_bins_seen_outlive_the_world() {
    let (mut inbox, mut seen) = (inbox(), None);
    let chase = flush_context(&PhoneFacts { pursuing: true, ..clear() });
    let mut phone = PhoneState::default();
    phone.note_bins(&mut inbox, &mut seen, at(12, &[]));
    phone.note_bins(&mut inbox, &mut seen, at(12, &[12]));
    assert!(phone.flush(&mut inbox, &chase).is_none(), "the police still search");

    // The safe house replaces the world, and its phone with it.
    let mut phone = PhoneState::default();
    phone.note_bins(&mut inbox, &mut seen, at(12, &[12]));
    let flush = phone.flush(&mut inbox, &flush_context(&clear())).expect("the next free roam");
    assert_eq!(flush.delivered, [41]);
}

#[test]
fn a_delivered_message_asks_the_front_end_to_open_it_at_once() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    phone.add_sms(&mut inbox, 15);
    let flush = phone.flush(&mut inbox, &flush_context(&clear())).expect("the world is clear");
    assert_eq!(popup_request(&flush), CareerRequest::Sms { id: 15 });
    assert_eq!(inbox.slots[15].state, 2, "delivered; the popup reads it when it opens");
}

#[test]
fn a_chase_holds_the_popup_request_back_until_free_roam() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    phone.add_sms(&mut inbox, 15);
    let chase = flush_context(&PhoneFacts { pursuing: true, ..clear() });
    assert!(phone.flush(&mut inbox, &chase).is_none(), "no request while the chase runs");
    let flush = phone.flush(&mut inbox, &flush_context(&clear())).expect("free roam");
    assert_eq!(popup_request(&flush), CareerRequest::Sms { id: 15 });
}

#[test]
fn the_popup_opens_at_the_first_story_message_of_a_batch() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    phone.add_sms(&mut inbox, 123);
    phone.add_sms(&mut inbox, 17);
    let flush = phone.flush(&mut inbox, &flush_context(&clear())).expect("the world is clear");
    assert_eq!(popup_request(&flush), CareerRequest::Sms { id: 17 });
    assert_eq!(flush.delivered, vec![123, 17]);
}

#[test]
fn a_batch_of_tips_opens_the_oldest_one() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    phone.add_sms(&mut inbox, 124);
    phone.add_sms(&mut inbox, 123);
    let flush = phone.flush(&mut inbox, &flush_context(&clear())).expect("the world is clear");
    assert_eq!(popup_request(&flush), CareerRequest::Sms { id: 124 });
}

#[test]
fn the_popup_reads_its_message_and_a_resend_then_does_nothing() {
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    phone.add_sms(&mut inbox, 15);
    phone.flush(&mut inbox, &flush_context(&clear()));
    assert!(inbox.open_message(15).is_some(), "the popup opens the message");
    assert_eq!(inbox.slots[15].state, 4, "read");
    assert_eq!(phone.add_sms(&mut inbox, 15), AddOutcome::Ignored, "a read message is not sent again");
}

#[test]
fn an_active_call_defers_a_batch_and_the_batch_sounds_once() {
    let _ = crate::audio::menu::take();
    let mut phone = PhoneState::default();
    let mut inbox = inbox();
    assert_eq!(phone.queue_bin_messages(&mut inbox, &[30, 31]), 2);
    let busy = flush_context(&PhoneFacts { call_active: true, ..clear() });
    assert!(phone.flush(&mut inbox, &busy).is_none());
    assert!(crate::audio::menu::take().is_empty());
    let ctx = flush_context(&clear());
    assert_eq!(phone.flush(&mut inbox, &ctx).unwrap().delivered, [30, 31]);
    assert!(phone.flush(&mut inbox, &ctx).is_none());
    assert_eq!(crate::audio::menu::take(), [19]);
}
