//! The options page's rows on the widget menu: what each row of the current mode shows and does (`docs/specs/custom-race.md`
//! section 4). The values live in [`state`](super::state), not in the settings.

use super::mode::Mode;
use super::settings::{Ghost, Row, Settings, rows as rows_of, split_rows};
use super::state;
use crate::frontend::ids::{LABEL_OFF, LABEL_ON};
use crate::frontend::options::{Data, message};
use crate::settings::{DayTime, WeatherMode};

/// The rows of the current mode's page. The stock rules have only the original's.
pub fn rows() -> Vec<Row> {
    let (mode, split) = state::with(|state| (state.mode, state.split.on));
    let mut rows = match split {
        true => split_rows(mode).to_vec(),
        false => rows_of(mode).to_vec(),
    };
    if crate::parity::stock_rules() {
        rows.retain(|row| !row.added());
        return rows;
    }
    if !split && matches!(mode, Mode::Sprint | Mode::Circuit) {
        if state::with(|s| s.settings().time_trial) {
            rows.retain(|row| *row == Row::Laps);
            rows.extend([Row::TimeTrial, Row::Ghost]);
            return rows;
        }
        rows.insert(3, Row::TimeTrial);
    }
    rows
}

/// Whether a row can be changed: the lap knockout's laps follow its opponents and are greyed out **[exe]**.
pub fn enabled(row: Row) -> bool {
    !(row == Row::Laps && state::mode() == Mode::Knockout)
}

/// Moves a row of the current mode one value on.
pub fn step(row: Row, forward: bool) {
    state::with(|state| {
        let mode = state.mode;
        state.settings_mut().step(mode, row, forward);
    });
}

/// What a row shows now.
pub fn data(row: Row) -> Data {
    let settings = state::with(|state| *state.settings());
    value(row, &settings)
}

/// The value of a row: a number or a language label **[exe]**.
pub fn value(row: Row, settings: &Settings) -> Data {
    match row {
        Row::TimeTrial => Data::Label(if settings.time_trial { LABEL_ON } else { LABEL_OFF }),
        Row::Ghost => match settings.ghost {
            Ghost::Off => Data::Label(LABEL_OFF),
            Ghost::PersonalBest => message("options-ghost-best"),
            Ghost::CarBest => message("options-ghost-car"),
            Ghost::LastRun => message("options-ghost-last"),
        },
        Row::Laps => Data::Text(settings.laps.to_string()),
        Row::Opponents => Data::Text(settings.opponents.to_string()),
        Row::Difficulty => Data::Label(DIFFICULTY[usize::from(settings.difficulty.min(2))]),
        Row::Traffic => Data::Label(LEVEL[usize::from(settings.traffic.min(3))]),
        Row::Heat => Data::Label(LEVEL[usize::from(settings.heat.min(3))]),
        Row::Time => message(settings.time.map_or(DEFAULT, time_name)),
        Row::Weather => message(settings.weather.map_or(DEFAULT, weather_name)),
        Row::CatchUp => Data::Label(if settings.catch_up { LABEL_ON } else { LABEL_OFF }),
    }
}

/// The time and the weather the world has.
const DEFAULT: &str = "options-race-sky-default";

fn time_name(time: DayTime) -> &'static str {
    match time {
        DayTime::Dawn => "options-race-time-dawn",
        DayTime::Day => "options-race-time-day",
        DayTime::Noon => "options-race-time-noon",
        DayTime::Sunset => "options-race-time-sunset",
        DayTime::Night => "options-race-time-night",
    }
}

fn weather_name(weather: WeatherMode) -> &'static str {
    match weather {
        // The rows offer neither.
        WeatherMode::Original | WeatherMode::Changing => DEFAULT,
        WeatherMode::Clear => "options-race-weather-clear",
        WeatherMode::Cloudy => "options-race-weather-cloudy",
        WeatherMode::Overcast => "options-race-weather-overcast",
        WeatherMode::LightRain => "options-race-weather-light-rain",
        WeatherMode::HeavyRain => "options-race-weather-heavy-rain",
        WeatherMode::Storm => "options-race-weather-storm",
        WeatherMode::Fog => "options-race-weather-fog",
        WeatherMode::AfterRain => "options-race-weather-after-rain",
        WeatherMode::Windy => "options-race-weather-windy",
    }
}

/// Easy, Medium, Hard.
const DIFFICULTY: [u32; 3] = [0x6197_3E01, 0x3747_F6D0, 0x6198_E2EE];
/// None, Minimum, Moderate, Maximum.
const LEVEL: [u32; 4] = [0x8CDC_3937, 0x73C6_15A3, 0xA2CC_A838, 0x61D1_C5A5];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_show_the_screenshots_defaults() {
        let s = Settings::default();
        assert_eq!(value(Row::Laps, &s), Data::Text("1".into()));
        assert_eq!(value(Row::Opponents, &s), Data::Text("3".into()));
        assert_eq!(value(Row::Difficulty, &s), Data::Label(0x3747_F6D0), "Medium");
        assert_eq!(value(Row::Traffic, &s), Data::Label(0x73C6_15A3), "Minimum");
        assert_eq!(value(Row::Heat, &s), Data::Label(0x73C6_15A3), "Minimum");
        assert_eq!(value(Row::CatchUp, &s), Data::Label(LABEL_ON));
        assert_eq!(value(Row::Time, &s), Data::Text("Default".into()));
        assert_eq!(value(Row::Weather, &s), Data::Text("Default".into()));
    }

    #[test]
    fn every_time_and_weather_has_its_own_name() {
        let mut names: Vec<String> = DayTime::ALL
            .into_iter()
            .map(|time| Settings { time: Some(time), ..Settings::default() })
            .map(|s| format!("{:?}", value(Row::Time, &s)))
            .chain(
                WeatherMode::ALL
                    .into_iter()
                    .filter(|mode| mode.fixed())
                    .map(|mode| Settings { weather: Some(mode), ..Settings::default() })
                    .map(|s| format!("{:?}", value(Row::Weather, &s))),
            )
            .collect();
        let all = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all);
    }
}
