//! The races on the streets of Palmont as data (`street.toml`, `docs/specs/palmont-progress.md`): the opponents, the duels
//! and what a win pays. What the player has won is [`super::progress`].

use std::collections::BTreeSet;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use super::drivers::Range;
use super::progress::Progress;

static STREET: LazyLock<Street> =
    LazyLock::new(|| Street::parse(include_str!("street.toml")).expect("the shipped file is checked by a test"));

pub fn street() -> &'static Street {
    &STREET
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Street {
    pub pay: Pay,
    pub race: StreetRace,
    #[serde(rename = "duel")]
    pub duels: Vec<Duel>,
}

/// Cash for a win outside a duel, and how it grows with the career.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pay {
    pub first_win: u32,
    pub win: u32,
    pub growth: f32,
}

/// A race started on the street.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreetRace {
    pub opponents: usize,
    pub skill: Range,
}

/// A race against one driver, at the start of one of Palmont's races.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duel {
    /// What a career stores of a won duel.
    pub id: String,
    /// The races that must be won in Palmont before it waits.
    pub wins: u32,
    /// The event id of the race.
    pub race: String,
    /// The driver's car, by its folder.
    pub car: String,
    pub skill: Range,
    /// The heat level of the race, 0 (no police) to 3.
    pub heat: u8,
    pub cash: u32,
}

impl Street {
    fn parse(text: &str) -> Result<Self> {
        let street: Self = toml::from_str(text).context("reading the street races of Palmont")?;
        let mut ids = BTreeSet::new();
        ensure!(street.duels.iter().all(|duel| ids.insert(&duel.id)), "two duels have one id");
        let skills_fit = street.race.skill.is_valid() && street.duels.iter().all(|duel| duel.skill.is_valid());
        ensure!(skills_fit, "a skill is two numbers from 0 to 1, the lower one first");
        Ok(street)
    }

    /// The duel that waits for a player who has done `progress`.
    pub fn duel(&self, progress: &Progress) -> Option<&Duel> {
        self.duels.iter().find(|duel| !progress.has_won_duel(&duel.id)).filter(|duel| progress.wins >= duel.wins)
    }

    /// `cash` for a player who has beaten `rivals` of the career's rivals.
    pub fn pays(&self, cash: u32, rivals: u8) -> u32 {
        (cash as f32 * (1.0 + self.pay.growth * f32::from(rivals))).round() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_duels_are_on_races_that_exist() {
        for duel in &street().duels {
            assert!(super::super::track_name(&duel.race).is_some_and(|name| !name.starts_with("race-track")));
            assert!(duel.heat <= 3 && duel.cash > 0, "{}", duel.id);
        }
    }

    #[test]
    fn a_duel_waits_for_its_wins_and_for_the_duel_before_it() {
        let waiting = |progress: &Progress| street().duel(progress).map(|duel| duel.id.as_str());
        let mut done = Progress::default();
        done.wins = 1;
        assert_eq!(waiting(&done), None);
        done.wins = 2;
        assert_eq!(waiting(&done), Some("pruitt"));
        done.win_duel("pruitt");
        assert_eq!(waiting(&done), None, "the next one needs more wins");
        done.wins = 50;
        assert_eq!(waiting(&done), Some("brandt"), "wins alone open one duel, not all");
        done.win_duel("brandt");
        done.win_duel("salazar");
        assert_eq!(waiting(&done), None);
    }

    #[test]
    fn pay_grows_with_the_career() {
        assert_eq!(street().pays(1000, 0), 1000);
        assert_eq!(street().pays(1000, 5), 1500);
    }

    #[test]
    fn a_file_with_a_mistake_is_refused() {
        let text = include_str!("street.toml");
        assert!(Street::parse(&text.replace("\"brandt\"", "\"pruitt\"")).is_err());
        assert!(Street::parse(&text.replace("[0.05, 0.91]", "[0.91, 0.05]")).is_err());
    }
}
