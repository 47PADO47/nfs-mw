//! The modern motion blur: every pixel along its own movement, instead of the original's smear of the picture's edges
//! (`docs/motion-blur.md`).

use serde::{Deserialize, Serialize};
use toml::Value;

use super::Settings;

/// Its table in the file. Versions without it keep the table as it is and draw the original's blur.
pub(super) const TABLE: &str = "modern_motion_blur";
/// The strength the menu offers.
pub const STRENGTH_RANGE: (f32, f32) = (0.0, 1.0);
/// How long the shutter is open at full strength, in seconds: a whole frame at 60 frames a second.
const LONGEST_EXPOSURE: f32 = 1.0 / 60.0;

/// How the motion blur is drawn, over the switch and the strength of the original's ([`super::MotionBlur`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModernBlur {
    /// Draw this blur instead of the original's while the motion blur is on.
    pub enabled: bool,
    /// How long the streaks are, 0 to 1.
    pub strength: f32,
    /// How much a turning camera blurs beside travel, 0 to 1.
    pub camera_turns: f32,
}

impl Default for ModernBlur {
    fn default() -> Self {
        Self { enabled: false, strength: 0.5, camera_turns: 0.15 }
    }
}

impl ModernBlur {
    /// The shutter's opening time, in seconds.
    pub fn exposure(&self) -> f32 {
        self.strength * LONGEST_EXPOSURE
    }

    pub(super) fn read(value: &Value, origin: &str) -> Option<Self> {
        match value.clone().try_into::<Self>() {
            Ok(blur) => Some(blur.clamped()),
            Err(error) => {
                log::warn!("ignoring {TABLE} in {origin}: {error}");
                None
            }
        }
    }

    /// Every value in its range; one that is not a number goes back to its default.
    fn clamped(self) -> Self {
        let share = |value: f32, usual: f32| match value.is_finite() {
            true => value.clamp(0.0, 1.0),
            false => usual,
        };
        let usual = Self::default();
        Self {
            strength: share(self.strength, usual.strength),
            camera_turns: share(self.camera_turns, usual.camera_turns),
            ..self
        }
    }
}

/// What the motion blur row chooses between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlurStyle {
    Off,
    /// The original's: the edges of the picture smear away from its middle.
    Original,
    Modern,
}

impl BlurStyle {
    pub const ALL: [Self; 3] = [Self::Off, Self::Original, Self::Modern];
}

impl std::fmt::Display for BlurStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Off => "Off",
            Self::Original => "Original",
            Self::Modern => "Modern",
        })
    }
}

impl std::str::FromStr for BlurStyle {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let is_named = |style: &Self| style.to_string().eq_ignore_ascii_case(text.trim());
        Self::ALL.into_iter().find(is_named).ok_or_else(|| format!("expected off, original or modern, got {text:?}"))
    }
}

impl Settings {
    /// The motion blur in use.
    pub fn blur_style(&self) -> BlurStyle {
        match (self.motion_blur, self.modern_blur.enabled) {
            (false, _) => BlurStyle::Off,
            (true, false) => BlurStyle::Original,
            (true, true) => BlurStyle::Modern,
        }
    }

    /// Choose the motion blur. Each keeps its own strength, also while it is off.
    pub fn set_blur_style(&mut self, style: BlurStyle) {
        self.motion_blur = style != BlurStyle::Off;
        if self.motion_blur {
            self.modern_blur.enabled = style == BlurStyle::Modern;
        }
        // A blur chosen at no strength would look like a broken switch.
        match style {
            BlurStyle::Modern if self.modern_blur.strength <= 0.0 => {
                self.modern_blur.strength = ModernBlur::default().strength;
            }
            BlurStyle::Original if self.motion_blur_strength <= 0.0 => {
                self.motion_blur_strength = super::motion_blur::DEFAULT_MOTION_BLUR_STRENGTH;
            }
            _ => {}
        }
    }

    /// The strength of the blur in use.
    pub fn blur_strength(&self) -> f32 {
        match self.modern_blur.enabled {
            true => self.modern_blur.strength,
            false => self.motion_blur_strength,
        }
    }

    pub fn set_blur_strength(&mut self, strength: f32) {
        match self.modern_blur.enabled {
            true => self.modern_blur.strength = strength.clamp(STRENGTH_RANGE.0, STRENGTH_RANGE.1),
            false => self.motion_blur_strength = strength,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Partial, file, write};

    #[test]
    fn a_profile_without_the_table_keeps_the_originals_blur() {
        let s = Settings::from(file::parse("motion_blur = true\nmotion_blur_strength = 0.2", "test"));
        assert_eq!((s.blur_style(), s.blur_strength()), (BlurStyle::Original, 0.2));
        let s = Settings::from(file::parse("motion_blur = false", "test"));
        assert_eq!(s.blur_style(), BlurStyle::Off);
    }

    #[test]
    fn each_blur_keeps_its_own_strength_through_the_file() {
        let mut s = Settings::from(file::parse("motion_blur_strength = 0.2", "test"));
        s.set_blur_style(BlurStyle::Modern);
        s.set_blur_strength(0.7);
        let changes =
            Partial { motion_blur: Some(s.motion_blur), modern_blur: Some(s.modern_blur), ..Default::default() };
        let text = write::merge("motion_blur_strength = 0.2", &changes).unwrap();
        let mut back = Settings::from(file::parse(&text, "test"));
        assert_eq!((back.blur_style(), back.blur_strength()), (BlurStyle::Modern, 0.7));
        back.set_blur_style(BlurStyle::Off);
        back.set_blur_style(BlurStyle::Original);
        assert_eq!(back.blur_strength(), 0.2);
    }

    #[test]
    fn values_outside_their_range_are_brought_back() {
        let value: Value = "strength = 9.0\ncamera_turns = nan".parse::<toml::Table>().unwrap().into();
        let blur = ModernBlur::read(&value, "test").unwrap();
        assert_eq!((blur.strength, blur.camera_turns), (1.0, ModernBlur::default().camera_turns));
        assert!((blur.exposure() - 1.0 / 60.0).abs() < 1e-6);
    }
}
