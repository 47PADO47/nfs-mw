//! The weather the original does not have. All of it lives in one table of the file, which older versions leave alone.
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

const TABLE: &str = "enhanced_weather";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EnhancedWeather {
    /// The weather of the whole city, or the original's by place.
    pub mode: super::WeatherMode,
    /// Rain splashes on cars, runs back over them and leaves them as spray. Part of the enhanced wet surfaces.
    pub car_rain: bool,
    /// Lightning lights a storm, and its thunder follows by distance. Off: the original's thunder alone.
    pub lightning: bool,
    /// One soft swell of light per strike in place of its flicker.
    pub reduced_flashes: bool,
}

impl Default for EnhancedWeather {
    fn default() -> Self {
        Self { mode: super::WeatherMode::Original, car_rain: true, lightning: true, reduced_flashes: false }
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
