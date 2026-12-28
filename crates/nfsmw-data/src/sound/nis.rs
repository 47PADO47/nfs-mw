//! The audio stream of a NIS scene: which take of `SOUND/STREAMS/NISAudio.big` the scene plays. Spec:
//! `docs/specs/nis-events.md` sections 7.3 (the table and its branches), 7.4 (the selectors) and 7.8 (the lookup).
//!
//! [`nis_take`] finds the scene's row in the 68-row table by its `bStringHash`, takes the branch of that row, and asks
//! the sentence database (`NISAudio.evt`) for the take of that branch. The sentence database holds one record per
//! branch; the record's tests match each take's selector bits against the request's parameters, which is how
//! `ea_audio::speech::Assembler` reads it.

use blackbox_hash::bstring_hash;
use ea_audio::speech::{Assembler, Chosen, Params, Random, Repeats, Sentences, SpeechIndex};

/// The table of spec section 7.3 in row order. Row 0 is `GenericStart`; rows 1 to 17 are the start branch, 18 to 35
/// the blacklist branch and 36 to 67 the end (busted) branch. Rows 1 to 17 are in the order the spec gives, and the
/// start branch's selector bits are enum values independent of those rows.
pub const NIS_SCENES: [&str; 68] = [
    "GenericStart",
    "IntroNis01",
    "IntroNis02",
    "IntroNis03",
    "IntroNis04",
    "IntroNis05",
    "IntroNis06",
    "IntroNis07",
    "IntroNis08",
    "IntroNis09",
    "IntroNis10",
    "Flythrough",
    "IntroNisDD",
    "IntroNisDDEnd",
    "IntroNisToll01",
    "GarageEnter",
    "GarageExit",
    "OPMRivalIntro",
    "IntroNisBL01",
    "IntroNisBL02",
    "IntroNisBL03",
    "IntroNisBL04",
    "IntroNisBL05",
    "IntroNisBL06",
    "IntroNisBL06End",
    "IntroNisBL07",
    "IntroNisBL07End",
    "IntroNisBL08",
    "IntroNisBL09",
    "IntroNisBL10",
    "IntroNisBL11",
    "IntroNisBL12",
    "IntroNisBL13",
    "IntroNisBL14",
    "IntroNisBL15",
    "IntroNisBL16",
    "ArrestF02",
    "ArrestF06",
    "ArrestF07",
    "ArrestF14",
    "ArrestF18",
    "ArrestF23",
    "ArrestM01",
    "ArrestM04",
    "ArrestM06",
    "ArrestM07",
    "ArrestM14",
    "ArrestM16",
    "ArrestM19",
    "ArrestM23",
    "ArrestF02b",
    "ArrestF06b",
    "ArrestF07b",
    "ArrestF14b",
    "ArrestF18b",
    "ArrestF23b",
    "ArrestM01b",
    "ArrestM04b",
    "ArrestM06b",
    "ArrestM07b",
    "ArrestM14b",
    "ArrestM16b",
    "ArrestM19b",
    "ArrestM23b",
    "EndingNis01",
    "EndingNis02",
    "EndingNis03",
    "EndingNis04",
];

/// The section value of a normal play: the complete section, which the takes carry as selector bit 0. [inferred]
/// The spec names the section but not its number; the takes of the start and end branches use bits 0 and 2, and the
/// skip (end) section is 2.
const COMPLETE: u32 = 1 << 0;

/// Which selector the scene plays from. Spec section 7.3, step 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NisBranch {
    /// Rows 0 to 17: `NIS_Select_Start`.
    Start,
    /// Rows 18 to 35: `NIS_Select_Blacklist`.
    Blacklist,
    /// Rows 36 to 67: `NIS_Select_End`, with the busted stream.
    End,
}

impl NisBranch {
    /// The branch of table row `row`, or `None` past the table.
    pub fn of_row(row: usize) -> Option<Self> {
        match row {
            0..=17 => Some(Self::Start),
            18..=35 => Some(Self::Blacklist),
            36..=67 => Some(Self::End),
            _ => None,
        }
    }

    /// Keep the event with its sentence parameter order (docs/specs/nis-handoffs.md).
    fn request(self, scene: u32, section: u32) -> (u16, Params) {
        const DEFAULT_TRACK: u32 = 1 << 13;
        match self {
            Self::Blacklist => (0x4014, Params::new().with(1, DEFAULT_TRACK).with(2, section).with(3, scene)),
            Self::End => (0x4011, Params::new().with(1, scene).with(2, DEFAULT_TRACK).with(3, section)),
            Self::Start => (0x4000, Params::new().with(1, scene).with(3, section)),
        }
    }

    fn scene_bit(self, row: usize) -> Option<u32> {
        match self {
            Self::Start => match row {
                0 => Some(18),
                1..=10 => Some(row as u32 - 1),
                11 => Some(12),
                12 => Some(14),
                13 => Some(19),
                14 => Some(17),
                15 | 16 => Some(13),
                17 => Some(15),
                _ => None,
            },
            Self::Blacklist => match row {
                18..=23 => Some((row - 18) as u32),
                24..=25 => Some((row - 19) as u32),
                26..=35 => Some((row - 20) as u32),
                _ => None,
            },
            Self::End => match row {
                36..=63 => {
                    const ARREST_BITS: [u32; 14] = [7, 8, 9, 10, 14, 11, 0, 1, 2, 15, 3, 4, 5, 6];
                    Some(ARREST_BITS[(row - 36) % ARREST_BITS.len()])
                }
                64..=67 => Some(17 + (row - 64) as u32),
                _ => None,
            },
        }
    }
}

/// One take of the NIS audio: `bank` is the bank's position in [`SpeechIndex::banks`] and `take` the take in it.
/// Only exact matches are returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NisTake {
    pub bank: usize,
    pub take: usize,
    pub exact: bool,
}

/// The table row of a scene, found by the `bStringHash` of its name. `None` for a scene outside the table: those play
/// no NIS stream (the FMVs, replays and moments).
pub fn nis_row(scene: &str) -> Option<usize> {
    let hash = bstring_hash(scene);
    NIS_SCENES.iter().position(|name| bstring_hash(name) == hash)
}

/// The branch of a scene, or `None` for a scene outside the table.
pub fn nis_branch(scene: &str) -> Option<NisBranch> {
    NisBranch::of_row(nis_row(scene)?)
}

/// The scene's complete take. A missing selector must never play a different scene's recording.
pub fn nis_take(index: &SpeechIndex, sentences: &Sentences, scene: &str) -> Option<NisTake> {
    section_take(index, sentences, scene, COMPLETE)
}

/// The countdown-only section used when an intro is skipped or a race restarts.
pub fn nis_countdown_take(index: &SpeechIndex, sentences: &Sentences, scene: &str) -> Option<NisTake> {
    section_take(index, sentences, scene, 1 << 2)
}

fn section_take(index: &SpeechIndex, sentences: &Sentences, scene: &str, selected: u32) -> Option<NisTake> {
    let row = nis_row(scene)?;
    let branch = NisBranch::of_row(row)?;
    let assembler = Assembler::new(sentences, index);
    let (event, params) = branch.request(1 << branch.scene_bit(row)?, selected);
    let chosen = pick(&assembler, event, &params)?;
    Some(NisTake { bank: chosen.bank, take: chosen.take, exact: true })
}

/// The first take the sentence record of `event` makes for `params`. The record has one block of weight 100, so the
/// block is always tried; the random choice is fixed to the first fitting take.
fn pick(assembler: &Assembler, event: u16, params: &Params) -> Option<Chosen> {
    let chosen = assembler.assemble(event, params, &mut Repeats::default(), &mut First)?;
    chosen.first().copied()
}

/// A choice source that always takes the first option, so a NIS scene always plays the same take.
struct First;

impl Random for First {
    fn below(&mut self, _n: usize) -> usize {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_table_has_the_spec_rows_and_no_two_scenes_share_a_hash() {
        assert_eq!(NIS_SCENES.len(), 68);
        assert_eq!(NIS_SCENES[0], "GenericStart");
        assert_eq!(NIS_SCENES[17], "OPMRivalIntro");
        assert_eq!(NIS_SCENES[18], "IntroNisBL01");
        assert_eq!(NIS_SCENES[35], "IntroNisBL16");
        assert_eq!(NIS_SCENES[36], "ArrestF02");
        assert_eq!(NIS_SCENES[67], "EndingNis04");
        let hashes: HashSet<u32> = NIS_SCENES.iter().map(|name| bstring_hash(name)).collect();
        assert_eq!(hashes.len(), 68);
    }

    #[test]
    fn a_scene_takes_the_branch_of_its_row() {
        assert_eq!(nis_branch("GenericStart"), Some(NisBranch::Start));
        assert_eq!(nis_branch("IntroNis05"), Some(NisBranch::Start));
        assert_eq!(nis_branch("Flythrough"), Some(NisBranch::Start));
        assert_eq!(nis_branch("IntroNisBL02"), Some(NisBranch::Blacklist));
        assert_eq!(nis_branch("IntroNisBL06End"), Some(NisBranch::Blacklist));
        assert_eq!(nis_branch("ArrestF02"), Some(NisBranch::End));
        assert_eq!(nis_branch("ArrestM23b"), Some(NisBranch::End));
        assert_eq!(nis_branch("EndingNis04"), Some(NisBranch::End));
    }

    #[test]
    fn a_scene_outside_the_table_plays_no_stream() {
        assert_eq!(nis_row("FMVTest"), None);
        assert_eq!(nis_row("ReplayBurnout"), None);
        assert_eq!(nis_branch("WMBoat"), None);
    }

    #[test]
    fn the_short_endings_and_arrest_variants_share_their_parent_selector() {
        assert_eq!(NisBranch::Start.scene_bit(5), Some(4));
        assert_eq!(NisBranch::Start.scene_bit(4), Some(3), "IntroNis04 is enum flag 8");
        assert_eq!(NisBranch::Start.scene_bit(0), Some(18));
        let bit = |name| nis_branch(name)?.scene_bit(nis_row(name)?);
        assert_eq!(bit("IntroNisBL03"), Some(2));
        assert_eq!(bit("IntroNisBL06End"), bit("IntroNisBL06"));
        assert_eq!(bit("IntroNisBL07End"), bit("IntroNisBL07"));
        assert_eq!(bit("IntroNisBL15"), Some(14));
        assert_eq!(bit("ArrestF18b"), Some(14));
        assert_eq!(bit("ArrestM07"), bit("ArrestM07b"));
        assert_eq!(bit("EndingNis04"), Some(20));
    }

    #[test]
    fn the_first_choice_is_the_first_option() {
        assert_eq!(First.below(7), 0);
        assert_eq!(First.below(0), 0);
    }
}
