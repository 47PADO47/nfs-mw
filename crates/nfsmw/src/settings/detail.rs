//! Geometry choices and explicitly separate draw-range enhancements.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorldDetail {
    Low,
    Medium,
    High,
    #[default]
    Maximum,
}
names!(
    WorldDetail,
    "low, medium, high or maximum",
    [(Self::Low, "low"), (Self::Medium, "medium"), (Self::High, "high"), (Self::Maximum, "maximum")]
);
impl WorldDetail {
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Maximum];
    /// The detail level's English name, for the F8 graphics lab (which stays in English).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Maximum => "Maximum",
        }
    }
    /// The detail level's name in the current language, as the options show it.
    pub fn menu_label(self) -> String {
        let id = match self {
            Self::Low => "options-low",
            Self::Medium => "options-medium",
            Self::High => "options-high",
            Self::Maximum => "options-maximum",
        };
        crate::i18n::text(id, &crate::i18n::Args::new())
    }
    pub const fn mip_discard(self) -> u32 {
        match self {
            Self::Low => 2,
            Self::Medium => 1,
            _ => 0,
        }
    }
    pub const fn coarse(self) -> bool {
        matches!(self, Self::Low | Self::Medium)
    }
    pub const fn admits(self, flags: u32) -> bool {
        match self {
            Self::Maximum => flags & 0x40000 == 0 || flags & 0x100 != 0,
            _ => flags & 0x80000 == 0,
        }
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetailRange {
    #[default]
    #[serde(rename = "1x")]
    Original,
    #[serde(rename = "1.5x")]
    Extended,
    #[serde(rename = "2x")]
    Double,
}
names!(DetailRange, "1x, 1.5x or 2x", [(Self::Original, "1x"), (Self::Extended, "1.5x"), (Self::Double, "2x")]);
impl DetailRange {
    pub const ALL: [Self; 3] = [Self::Original, Self::Extended, Self::Double];
    pub const fn factor(self) -> f32 {
        match self {
            Self::Original => 1.0,
            Self::Extended => 1.5,
            Self::Double => 2.0,
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Original => "1×",
            Self::Extended => "1.5×",
            Self::Double => "2×",
        }
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CarGeometry {
    Low,
    High,
    #[default]
    Highest,
}
names!(CarGeometry, "low, high or highest", [(Self::Low, "low"), (Self::High, "high"), (Self::Highest, "highest")]);
impl CarGeometry {
    pub const ALL: [Self; 3] = [Self::Low, Self::High, Self::Highest];
    /// The car detail's English name, for the F8 graphics lab (which stays in English).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "Low (adaptive)",
            Self::High => "High (adaptive)",
            Self::Highest => "Always highest",
        }
    }
    /// The car detail's name in the current language, as the options show it.
    pub fn menu_label(self) -> String {
        let id = match self {
            Self::Low => "options-car-geometry-low",
            Self::High => "options-car-geometry-high",
            Self::Highest => "options-car-geometry-highest",
        };
        crate::i18n::text(id, &crate::i18n::Args::new())
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetailSettings {
    pub world: WorldDetail,
    pub geometry_range: DetailRange,
    pub visibility_range: DetailRange,
    pub highest_world: bool,
    pub car: CarGeometry,
    pub highest_player: bool,
}
/// How far scenery is drawn in full: the models and the small things as far as the original, farther, or always.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawDistance {
    Range(DetailRange),
    Full,
}
impl DrawDistance {
    pub const ALL: [Self; 4] = [
        Self::Range(DetailRange::Original),
        Self::Range(DetailRange::Extended),
        Self::Range(DetailRange::Double),
        Self::Full,
    ];
}
impl DetailSettings {
    /// The draw distance these come to; `None` for a mix of one's own.
    pub fn draw_distance(&self) -> Option<DrawDistance> {
        match (self.highest_world && !self.world.coarse(), self.geometry_range == self.visibility_range) {
            (true, _) => Some(DrawDistance::Full),
            (false, true) => Some(DrawDistance::Range(self.geometry_range)),
            (false, false) => None,
        }
    }
    pub fn set_draw_distance(&mut self, distance: DrawDistance) {
        match distance {
            DrawDistance::Full => {
                self.world = WorldDetail::Maximum;
                self.highest_world = true;
            }
            DrawDistance::Range(range) => {
                self.geometry_range = range;
                self.visibility_range = range;
                self.highest_world = false;
            }
        }
    }
    pub(crate) fn read(value: &toml::Value, origin: &str) -> Option<Self> {
        match value.clone().try_into() {
            Ok(v) => Some(v),
            Err(e) => {
                log::warn!("{origin}: invalid detail settings: {e}");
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
mod tests;
