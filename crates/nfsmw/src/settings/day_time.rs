//! The times of day a menu offers, for the time row of the World panel and for a custom race.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayTime {
    Dawn,
    Day,
    Noon,
    Sunset,
    Night,
}

impl DayTime {
    pub const ALL: [Self; 5] = [Self::Dawn, Self::Day, Self::Noon, Self::Sunset, Self::Night];

    /// The hour of the clock, 0 to 24.
    pub fn hour(self) -> f32 {
        match self {
            Self::Dawn => 6.0,
            Self::Day => 9.0,
            Self::Noon => 12.0,
            Self::Sunset => 18.0,
            Self::Night => 22.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dawn => "Dawn",
            Self::Day => "Day",
            Self::Noon => "Noon",
            Self::Sunset => "Sunset",
            Self::Night => "Night",
        }
    }
}
