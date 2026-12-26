//! Which weather the city has (`docs/weather-modes.md`).
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeatherMode {
    /// The original's: by place, from its own maps.
    #[default]
    Original,
    /// One weather for the whole city that goes over into the next.
    #[serde(rename = "continuous")]
    Changing,
    Clear,
    Cloudy,
    Overcast,
    LightRain,
    HeavyRain,
    Storm,
    Fog,
    /// The sun on wet roads, just after it rained.
    AfterRain,
    /// Gusts, with leaves across the road.
    Windy,
}

impl WeatherMode {
    pub const ALL: [Self; 11] = [
        Self::Original,
        Self::Changing,
        Self::Clear,
        Self::Cloudy,
        Self::Overcast,
        Self::LightRain,
        Self::HeavyRain,
        Self::Storm,
        Self::Fog,
        Self::AfterRain,
        Self::Windy,
    ];

    /// Whether it is one kind that stays.
    pub fn fixed(self) -> bool {
        !matches!(self, Self::Original | Self::Changing)
    }

    /// The name in a menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Changing => "Continuous",
            Self::Clear => "Clear",
            Self::Cloudy => "Cloudy",
            Self::Overcast => "Overcast",
            Self::LightRain => "Light rain",
            Self::HeavyRain => "Heavy rain",
            Self::Storm => "Storm",
            Self::Fog => "Fog",
            Self::AfterRain => "After the rain",
            Self::Windy => "Windy",
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Changing => "continuous",
            Self::Clear => "clear",
            Self::Cloudy => "cloudy",
            Self::Overcast => "overcast",
            Self::LightRain => "light_rain",
            Self::HeavyRain => "heavy_rain",
            Self::Storm => "storm",
            Self::Fog => "fog",
            Self::AfterRain => "after_rain",
            Self::Windy => "windy",
        }
    }
}

impl fmt::Display for WeatherMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word())
    }
}

impl FromStr for WeatherMode {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let known = Self::ALL.into_iter().find(|mode| mode.word() == text);
        known.ok_or_else(|| format!("weather is one of: {}", Self::ALL.map(Self::word).join(", ")))
    }
}
