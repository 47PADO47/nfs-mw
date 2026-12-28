//! The text messages that wait for a free moment, as the gameplay blob stores them (`docs/formats/career-save.md` 3.1,
//! item 7): one u32 id each, oldest first, their count at header `0x38`. The respawn pair follows the list, so it moves
//! when the list changes its length.

use super::layout::MESSAGE_COUNT_AT;
use super::{GAME_MAGIC, MilestoneBlock};
use crate::LayoutError;
use crate::bytes::{put_u32, u32_at};

impl MilestoneBlock {
    /// The waiting ids, oldest first. The original's writer leaves zeros between the ids of a longer list; they are
    /// skipped. Empty for a blob that is not a written gameplay blob or cannot be laid out.
    pub fn waiting_messages(&self) -> Vec<u32> {
        if self.game_magic() != GAME_MAGIC {
            return Vec::new();
        }
        let Ok(layout) = self.layout() else { return Vec::new() };
        let ids = (0..layout.message_count).map(|i| u32_at(self.bytes(), layout.messages + 4 * i));
        ids.filter(|&id| id != 0).collect()
    }

    /// Stores the waiting ids back to back, as the original's loader reads them, and moves the respawn pair behind them.
    /// The digest is refreshed. A blob without the `Game` tag is left alone. An error, with the block as it was, when the
    /// list does not fit.
    pub fn set_waiting_messages(&mut self, ids: &[u32]) -> Result<(), LayoutError> {
        let Some(keys) = self.respawn_keys() else { return Ok(()) };
        let mut next = self.clone();
        let old = next.layout()?;
        next.set_respawn_keys(Default::default())?;
        next.raw[old.messages..old.references].fill(0);
        put_u32(&mut next.raw[..], MESSAGE_COUNT_AT, u32::try_from(ids.len()).unwrap_or(u32::MAX));
        let messages = next.layout()?.messages;
        for (i, &id) in ids.iter().enumerate() {
            put_u32(&mut next.raw[..], messages + 4 * i, id);
        }
        next.set_respawn_keys(keys)?;
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::milestones_block::{BLOCK_LEN, RespawnKeys};

    const KEYS: RespawnKeys = RespawnKeys { home: 0x1234_5678, safe_house: 0x9ABC_DEF0 };

    /// The block of a new career without milestones, with the respawn pair written.
    fn written() -> MilestoneBlock {
        let mut block = MilestoneBlock::new_career(&[], &[], &[]).unwrap();
        block.set_respawn_keys(KEYS).unwrap();
        block
    }

    #[test]
    fn the_list_round_trips_and_the_respawn_pair_moves_with_it() {
        let empty = written();
        let mut block = empty.clone();
        let ids = [40, 41, 29, 30, 31];
        block.set_waiting_messages(&ids).unwrap();
        assert_eq!(block.waiting_messages(), ids);
        assert_eq!(block.respawn_keys(), Some(KEYS));
        assert_eq!(block.layout().unwrap().references, empty.layout().unwrap().references + 0x20);
        assert!(block.digest_ok());
        block.set_waiting_messages(&[]).unwrap();
        assert_eq!(block, empty, "an emptied list leaves nothing behind");
    }

    #[test]
    fn the_zeros_of_the_originals_writer_are_skipped() {
        let mut block = written();
        block.set_waiting_messages(&[40, 0, 41, 0]).unwrap();
        assert_eq!(block.waiting_messages(), [40, 41]);
    }

    #[test]
    fn a_list_that_does_not_fit_changes_nothing() {
        let mut block = written();
        let before = block.clone();
        assert!(block.set_waiting_messages(&vec![40; BLOCK_LEN]).is_err());
        assert_eq!(block, before);
    }

    #[test]
    fn a_blank_blob_has_no_list_and_stays_blank() {
        let mut block = MilestoneBlock::from_bytes(&vec![0u8; BLOCK_LEN]).unwrap();
        assert!(block.waiting_messages().is_empty());
        block.set_waiting_messages(&[40]).unwrap();
        assert!(block.bytes().iter().all(|&b| b == 0));
    }
}
