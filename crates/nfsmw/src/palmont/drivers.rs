//! How well the drivers of Palmont's street races and duels drive (`docs/specs/palmont-progress.md`): as well as those the
//! career has the player race in Rockport now, brought into a range of each driver's own.

use nfsmw_data::gameplay::GameplayData;
use serde::Deserialize;

use crate::scenes::world::base_skill;

/// The skill where no career is played, or the game's files name no racers: that of a quick race of medium difficulty.
const NO_CAREER: f32 = 0.4;
/// The first rival, whose racers have no skill of their own.
const FIRST_RIVAL: u8 = 15;

/// The drivers of one race.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drivers {
    /// The base skill, 0 to 1.
    pub skill: f32,
    /// The career's adaptive bonus, -1 to 1, for the catch-up. It is only read.
    pub adaptive: f32,
}

/// The skill of a driver against a career whose racers have none, and against one whose racers have all of it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Range(f32, f32);

impl Range {
    pub fn is_valid(self) -> bool {
        0.0 <= self.0 && self.0 < self.1 && self.1 <= 1.0
    }

    /// The drivers for a career at `stage` of the Blacklist with its adaptive bonus; `None` without a career.
    pub fn drivers(self, data: &GameplayData, career: Option<(u8, f32)>) -> Drivers {
        let (level, adaptive) = match career {
            Some((stage, adaptive)) => (base_skill(racers_skill(data, stage), adaptive), adaptive),
            None => (NO_CAREER, 0.0),
        };
        Drivers { skill: self.0 + (self.1 - self.0) * level, adaptive }
    }
}

/// The skill of the career's racers at `stage`, which stays at the last rival when all are beaten.
fn racers_skill(data: &GameplayData, stage: u8) -> f32 {
    if stage >= FIRST_RIVAL {
        return 0.0;
    }
    let name = format!("race_bin_{:02}/character1", stage.max(1));
    let racer = data.characters.iter().find(|character| character.name == name);
    racer.map_or(NO_CAREER, |racer| (racer.skill_level as f32 / 100.0).clamp(0.0, 1.0))
}

#[cfg(test)]
#[path = "drivers_tests.rs"]
mod tests;
