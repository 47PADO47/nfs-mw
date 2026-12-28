//! The messages a loaded career should have had. A message that waited when the game was closed is in the save's own list;
//! careers from before that list was kept can miss some for good, so a load compares the inbox with the Blacklist once
//! (`docs/specs/career-phone.md` section 7).

use super::bins::{BinMoment, bin_messages};
use crate::blacklist::{BinRecord, BinState, Blacklist};
use crate::settings::{SMS_INVALID_ID, SmsInbox, SmsState};

/// The bins the Blacklist has with a rival (1 to 15).
const LAST_RIVAL_BIN: u8 = 15;

/// Whether a bin's state has its rival unlocked: `rival_unlocked`, or `done` after it.
pub fn rival_is_unlocked(state: Option<BinState>) -> bool {
    matches!(state, Some(BinState::RivalUnlocked | BinState::Done))
}

/// Every message a bin has sent by now, in the order of its moments.
fn sent_by(record: &BinRecord) -> Vec<u32> {
    let bin = record.def.number;
    let count = |list: &[String]| u8::try_from(list.len()).unwrap_or(u8::MAX);
    let mut ids = bin_messages(bin, BinMoment::Entry).to_vec();
    for won in 1..=count(&record.races_won) {
        ids.extend_from_slice(bin_messages(bin, BinMoment::RaceWins(won)));
    }
    for passed in 1..=count(&record.challenges) {
        ids.extend_from_slice(bin_messages(bin, BinMoment::Challenges(passed)));
    }
    if rival_is_unlocked(record.state) {
        ids.extend_from_slice(bin_messages(bin, BinMoment::RivalUnlock));
    }
    ids
}

impl SmsInbox {
    /// Whether message `id` never arrived. A deleted message keeps its sequence number, so it does not count.
    fn never_arrived(&self, id: u32) -> bool {
        let known =
            self.slot(id).is_some_and(|slot| slot.id != SMS_INVALID_ID && slot.state == 0 && slot.sequence == 0);
        known && !self.pending().contains(&id)
    }

    /// Takes the waiting ids of a save. Ids without a slot are dropped, like the ones the inbox already has.
    pub fn restore_waiting(&mut self, ids: &[u32]) {
        for &id in ids {
            if self.slot(id).is_some_and(|slot| slot.state == 0) && !self.waiting.contains(&id) {
                self.waiting.push(id);
            }
        }
    }

    /// Makes up for the messages that got lost: those of the current bin wait for the next free moment, those of the bins
    /// already beaten are out of date and go into the inbox as read. **[ours]**
    pub fn settle_owed(&mut self, blacklist: &Blacklist) {
        let current = blacklist.current_bin();
        for number in (current..=LAST_RIVAL_BIN).rev() {
            let Some(record) = blacklist.bin(number) else { continue };
            for id in sent_by(record) {
                if !self.never_arrived(id) {
                    continue;
                }
                if number == current {
                    self.waiting.push(id);
                    continue;
                }
                self.mark_delivered(id);
                if let Some(slot) = self.slot_mut(id) {
                    slot.state = SmsState::Read.byte();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blacklist::BinDef;
    use crate::phone::is_known;

    /// A career at bin 12 that won every race the bins asked for: bins 15 to 13 beaten, the rival of 12 open.
    fn at_bin_12() -> Blacklist {
        let races = |number: u8| (1..=4).map(|n| format!("{number}.{n}")).collect::<Vec<_>>();
        let bin = |number| BinDef {
            number,
            races: races(number),
            races_needed: 4,
            challenges_needed: 0,
            bounty_needed: 0,
            rival_events: vec![format!("{number}.9")],
        };
        let mut blacklist = Blacklist::new((1..=15).map(bin).collect(), 12).unwrap();
        blacklist.restore_progress(|event| !event.ends_with(".9") || !event.starts_with("12"), |_| Vec::new());
        blacklist
    }

    fn inbox() -> SmsInbox {
        let mut inbox = SmsInbox::new();
        inbox.invalidate_missing(|i| is_known(u32::from(i)));
        inbox
    }

    #[test]
    fn the_open_rivals_messages_wait_and_the_beaten_ones_are_filed_as_read() {
        let mut inbox = inbox();
        inbox.settle_owed(&at_bin_12());
        assert_eq!(inbox.pending(), [37, 127, 17, 40, 41]);
        assert_eq!(inbox.slots[29].state(), SmsState::Read);
        assert_eq!(inbox.slots[36].state(), SmsState::Read);
        assert!(inbox.slots[29].sequence < inbox.slots[36].sequence, "in the order the career sent them");
        assert_eq!(inbox.slots[41].state(), SmsState::Empty, "not delivered before the phone rings");
        let once = inbox.clone();
        inbox.settle_owed(&at_bin_12());
        assert_eq!(inbox, once, "a second load changes nothing");
    }

    #[test]
    fn deleted_and_received_messages_stay_as_they_are() {
        let mut inbox = inbox();
        for id in [29, 41] {
            inbox.deliver(id);
        }
        inbox.delete(29);
        inbox.delete(41);
        inbox.deliver(40);
        inbox.settle_owed(&at_bin_12());
        assert_eq!(inbox.pending(), [37, 127, 17]);
        assert_eq!(inbox.slots[29].state(), SmsState::Empty);
        assert_eq!(inbox.slots[40].state(), SmsState::Unread);
    }

    #[test]
    fn a_saves_waiting_list_drops_unknown_received_and_double_ids() {
        let mut inbox = inbox();
        inbox.deliver(40);
        inbox.restore_waiting(&[41, 40, 999, 41]);
        assert_eq!(inbox.pending(), [41]);
    }
}
