//! The rows of the original's Player, Gameplay and Audio pages that `[player_options]`, `interactive_music` and `radio`
//! hold (`docs/specs/player-options.md`): their labels, values and steps.

use super::steps::{cycle, on_off};
use super::{Data, LABEL_OFF, LABEL_ON, Title};
use crate::settings::player_rows::{PlayerRows, SplitTime};
use crate::settings::{Partial, Settings};

/// One of the original's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerRow {
    Gauges,
    RaceInformation,
    SplitTime,
    Score,
    Leaderboard,
    CarDamage,
    InteractiveMusic,
    EaTrax,
}

impl PlayerRow {
    /// The original's row title.
    pub fn title(self) -> Title {
        Title::Label(match self {
            Self::Gauges => 0xAC14_8579,
            Self::RaceInformation => 0x82CD_8F92,
            Self::SplitTime => 0x084B_C378,
            Self::Score => 0xC03F_9F19,
            Self::Leaderboard => 0xC93F_BFB5,
            Self::CarDamage => 0x1582_ADFF,
            Self::InteractiveMusic => 0xA3DB_B390,
            Self::EaTrax => 0xDCFB_6B36,
        })
    }

    /// The switch behind the row; `None` for the row with more than two values.
    fn switch(self, s: &mut Settings) -> Option<&mut bool> {
        Some(match self {
            Self::Gauges => &mut s.player_rows.gauges,
            Self::RaceInformation => &mut s.player_rows.race_information,
            Self::SplitTime => return None,
            Self::Score => &mut s.player_rows.score,
            Self::Leaderboard => &mut s.player_rows.leaderboard,
            Self::CarDamage => &mut s.player_rows.car_damage,
            Self::InteractiveMusic => &mut s.interactive_music,
            Self::EaTrax => &mut s.radio,
        })
    }

    pub fn data(self, s: &Settings) -> Data {
        let mut s = *s;
        let rows = s.player_rows;
        self.switch(&mut s).map_or_else(|| split_time(rows), |on| on_off(*on))
    }

    pub fn step(self, s: &mut Settings, changed: &mut Partial, forward: bool) -> bool {
        match self.switch(s) {
            Some(on) => *on = !*on,
            None => {
                let at = SplitTime::ALL.iter().position(|v| *v == s.player_rows.split_time).unwrap_or(0);
                s.player_rows.split_time = SplitTime::ALL[cycle(at, SplitTime::ALL.len(), forward)];
            }
        }
        match self {
            Self::InteractiveMusic => changed.interactive_music = Some(s.interactive_music),
            Self::EaTrax => changed.radio = Some(s.radio),
            _ => changed.player_rows = Some(s.player_rows),
        }
        true
    }
}

fn split_time(rows: PlayerRows) -> Data {
    Data::Label(match rows.split_time {
        SplitTime::On => LABEL_ON,
        SplitTime::LapRecord => 0xC44D_3943,
        SplitTime::BestLap => 0x17FA_FC32,
        SplitTime::LastLap => 0x1EA4_59F8,
        SplitTime::Off => LABEL_OFF,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_flips_and_records_its_table() {
        let (mut s, mut changed) = (Settings::from(Partial::default()), Partial::default());
        assert_eq!(PlayerRow::Gauges.data(&s), Data::Label(LABEL_ON));
        assert!(PlayerRow::Gauges.step(&mut s, &mut changed, true));
        assert_eq!(PlayerRow::Gauges.data(&s), Data::Label(LABEL_OFF));
        assert_eq!(changed, Partial { player_rows: Some(s.player_rows), ..Partial::default() });
        assert!(s.hud, "the switch for the whole HUD is another row");
    }

    #[test]
    fn split_time_goes_through_the_originals_five_values() {
        let (mut s, mut changed) = (Settings::from(Partial::default()), Partial::default());
        PlayerRow::SplitTime.step(&mut s, &mut changed, false);
        assert_eq!(s.player_rows.split_time, SplitTime::Off);
        PlayerRow::SplitTime.step(&mut s, &mut changed, true);
        PlayerRow::SplitTime.step(&mut s, &mut changed, true);
        assert_eq!(s.player_rows.split_time, SplitTime::LapRecord);
    }

    #[test]
    fn the_music_rows_keep_their_own_keys() {
        let (mut s, mut changed) = (Settings::from(Partial::default()), Partial::default());
        PlayerRow::InteractiveMusic.step(&mut s, &mut changed, true);
        PlayerRow::EaTrax.step(&mut s, &mut changed, true);
        let expected = Partial { interactive_music: Some(false), radio: Some(false), ..Partial::default() };
        assert_eq!(changed, expected);
    }
}
