//! Optional garage finish extensions. None preserves the installed part and legacy film behavior.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Finish {
    Gloss,
    Metallic,
    Matte,
    Satin,
    Pearl,
    Chrome,
}

impl Finish {
    pub const EXTRA: [Self; 4] = [Self::Matte, Self::Satin, Self::Pearl, Self::Chrome];

    pub fn label(self) -> &'static str {
        match self {
            Self::Gloss => "Gloss",
            Self::Metallic => "Metallic",
            Self::Matte => "Matte",
            Self::Satin => "Satin",
            Self::Pearl => "Pearl",
            Self::Chrome => "Chrome",
        }
    }

    /// Every choice in the order [`Self::step`] goes through them; none is the paint's own.
    pub const CHOICES: [Option<Self>; 7] = [
        None,
        Some(Self::Gloss),
        Some(Self::Metallic),
        Some(Self::Matte),
        Some(Self::Satin),
        Some(Self::Pearl),
        Some(Self::Chrome),
    ];

    pub fn step(current: Option<Self>, delta: isize) -> Option<Self> {
        let options = Self::CHOICES;
        let at = options.iter().position(|v| *v == current)?;
        options[(at as isize + delta).rem_euclid(options.len() as isize) as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finishes {
    pub body: Option<Finish>,
    pub vinyl: Option<Finish>,
}

impl Finishes {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
