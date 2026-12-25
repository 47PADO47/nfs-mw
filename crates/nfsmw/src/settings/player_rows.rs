//! The original's Player and Gameplay switches the rewrite reads beside its own settings (`[player_options]`): which
//! parts of the HUD show, and whether cars show damage. Spec: `docs/specs/player-options.md`.

use serde::{Deserialize, Serialize};

/// The Split Time row. The original offers five values and tells only Off apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitTime {
    #[default]
    On,
    LapRecord,
    BestLap,
    LastLap,
    Off,
}

impl SplitTime {
    /// Every value, in the order the row cycles through and the original's save numbers them.
    pub const ALL: [Self; 5] = [Self::On, Self::LapRecord, Self::BestLap, Self::LastLap, Self::Off];
}

/// The switches, all on for a new player as in the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerRows {
    /// The speedometer, the tachometer and the meters beside them.
    pub gauges: bool,
    /// The place, the clock and the progress of a race.
    pub race_information: bool,
    /// The points of a speed-trap race.
    pub score: bool,
    pub leaderboard: bool,
    pub split_time: SplitTime,
    /// Cars show dents, broken glass and broken lamps.
    pub car_damage: bool,
}

impl Default for PlayerRows {
    fn default() -> Self {
        Self {
            gauges: true,
            race_information: true,
            score: true,
            leaderboard: true,
            split_time: SplitTime::On,
            car_damage: true,
        }
    }
}

impl PlayerRows {
    pub(crate) fn read(value: &toml::Value, origin: &str) -> Option<Self> {
        match value.clone().try_into::<Self>() {
            Ok(value) => Some(value),
            Err(error) => {
                log::warn!("{origin}: invalid player options: {error}");
                None
            }
        }
    }

    pub(crate) fn merge(self, old: Option<&toml::Value>) -> anyhow::Result<toml::Value> {
        let mut table = old.and_then(toml::Value::as_table).cloned().unwrap_or_default();
        let toml::Value::Table(update) = toml::Value::try_from(self)? else { unreachable!() };
        table.extend(update);
        Ok(toml::Value::Table(table))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_shows_by_default() {
        let rows = PlayerRows::default();
        assert!(rows.gauges && rows.race_information && rows.score && rows.leaderboard && rows.car_damage);
        assert_eq!(rows.split_time, SplitTime::On);
    }

    #[test]
    fn a_partial_table_keeps_the_defaults_and_unknown_keys_and_round_trips() {
        let value: toml::Value = toml::from_str("gauges = false\nsplit_time = \"best_lap\"\nlater = 3").unwrap();
        let read = PlayerRows::read(&value, "test").unwrap();
        assert_eq!(read, PlayerRows { gauges: false, split_time: SplitTime::BestLap, ..PlayerRows::default() });
        let merged = read.merge(Some(&value)).unwrap();
        assert_eq!(merged.get("later").and_then(toml::Value::as_integer), Some(3));
        assert_eq!(PlayerRows::read(&merged, "test"), Some(read));
        assert_eq!(PlayerRows::read(&toml::Value::Boolean(true), "test"), None);
    }
}
