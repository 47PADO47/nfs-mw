//! The weather the original does not have. All of it lives in one table of the file, which older versions leave alone.
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

const TABLE: &str = "enhanced_weather";

/// How falling rain is drawn while the enhanced wet surfaces are on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RainStyle {
    /// The original's drops, bound to the camera.
    Original,
    /// The enhanced rain of before `New`, kept for comparison.
    Current,
    /// Drop by drop on the graphics card, each at its own place in the world.
    #[default]
    New,
}

impl RainStyle {
    pub const ALL: [(Self, &'static str); 3] =
        [(Self::Original, "original"), (Self::Current, "current"), (Self::New, "new")];
}

impl fmt::Display for RainStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::ALL.iter().find(|(style, _)| style == self).map_or("new", |(_, word)| word))
    }
}

impl FromStr for RainStyle {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let known = Self::ALL.into_iter().find(|(_, word)| *word == text);
        known.map(|(style, _)| style).ok_or_else(|| "rain style is one of: original, current, new".to_owned())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EnhancedWeather {
    /// The weather of the whole city, or the original's by place.
    pub mode: super::WeatherMode,
    /// Rain splashes on cars, runs back over them and leaves them as spray. Part of the enhanced wet surfaces.
    pub car_rain: bool,
    pub rain_style: RainStyle,
    /// Drops on the lens, in every style of rain.
    pub lens_drops: bool,
    /// Lightning lights a storm, and its thunder follows by distance. Off: the original's thunder alone.
    pub lightning: bool,
    /// One soft swell of light per strike in place of its flicker.
    pub reduced_flashes: bool,
}

impl Default for EnhancedWeather {
    fn default() -> Self {
        Self {
            mode: super::WeatherMode::Original,
            car_rain: true,
            rain_style: RainStyle::New,
            lens_drops: false,
            lightning: true,
            reduced_flashes: false,
        }
    }
}

impl EnhancedWeather {
    pub(super) fn write(&self, table: &mut Table) -> anyhow::Result<()> {
        table.insert(TABLE.to_owned(), Value::try_from(self)?);
        Ok(())
    }
}

pub(super) fn parse(table: &Table) -> Option<EnhancedWeather> {
    let value = table.get(TABLE)?.clone();
    value.try_into().inspect_err(|error| log::warn!("ignoring {TABLE}: {error}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_survives_a_round_trip_and_fields_of_a_newer_version() {
        let mut table = Table::new();
        let chosen =
            EnhancedWeather { car_rain: false, mode: super::super::WeatherMode::Changing, ..Default::default() };
        chosen.write(&mut table).unwrap();
        assert_eq!(parse(&table), Some(chosen));
        let newer = "[enhanced_weather]\nmode = 'continuous'\ncar_rain = false\nsnow = 3".parse().unwrap();
        assert_eq!(parse(&newer), Some(chosen));
        assert_eq!(parse(&Table::new()), None);
    }
}
