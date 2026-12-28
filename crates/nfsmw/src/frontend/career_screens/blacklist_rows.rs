//! One row per rival of the career's Blacklist, for the screens that show it.

use nfsmw_career::blacklist::{BinRecord, BinState, Blacklist, Counters, rival_gate_open};
use nfsmw_career::settings::{FIRST_RIVAL_STAGE, Flags};

/// Where a rival is in the walk down the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RivalState {
    /// Not entered, or entered with the gate closed.
    Locked,
    /// The gate is open: the boss races are unlocked and the rival can be challenged.
    Unlocked,
    /// Every boss race is won.
    Beaten,
}

/// The rival summary. The challenge legs come from the selected bin separately.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RivalRow {
    /// The bin number, which is the rival's rank (15 is the first rival, 1 the last).
    pub bin: u8,
    pub state: RivalState,
    /// Whether the three requirements of the gate are met now (`career-blacklist.md` section 3.1).
    pub gate_open: bool,
    /// Races won and challenges passed so far.
    pub counters: Counters,
    pub races_needed: u32,
    pub challenges_needed: u32,
    pub bounty_needed: u32,
    /// Whether the challenge button is on (`career-blacklist.md` section 3.3).
    pub button_active: bool,
}

/// One row per rival, from rival 15 down to rival 1.
pub fn rival_rows(blacklist: &Blacklist, flags: Flags) -> Vec<RivalRow> {
    (1..=FIRST_RIVAL_STAGE).rev().filter_map(|bin| rival_row(blacklist, bin, flags)).collect()
}

fn rival_row(blacklist: &Blacklist, bin: u8, flags: Flags) -> Option<RivalRow> {
    let record = blacklist.bin(bin)?;
    let counters = record.counters();
    Some(RivalRow {
        bin,
        state: state_of(record),
        gate_open: rival_gate_open(&record.def, counters, blacklist.bounty()),
        counters,
        races_needed: record.def.races_needed,
        challenges_needed: record.def.challenges_needed,
        bounty_needed: record.def.bounty_needed,
        button_active: blacklist.rival_challenge_active(bin, flags, boss_race_open(record)),
    })
}

fn state_of(record: &BinRecord) -> RivalState {
    match record.state {
        Some(BinState::RivalUnlocked) => RivalState::Unlocked,
        Some(BinState::Done) => RivalState::Beaten,
        Some(BinState::RivalLocked) | None => RivalState::Locked,
    }
}

/// True while the rival is unlocked and some boss race of it is not yet won.
fn boss_race_open(record: &BinRecord) -> bool {
    record.state == Some(BinState::RivalUnlocked) && record.rival_races_won.len() < record.def.rival_events.len()
}
