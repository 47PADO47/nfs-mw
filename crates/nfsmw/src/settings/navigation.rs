//! GPS presentation is independent of route selection and map visibility.

use anyhow::{Context, Result};
use toml::{Table, Value};

use super::Partial;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GpsGuidance {
    #[default]
    Arrow,
    RoadTrail,
    Both,
    Off,
}

names!(
    GpsGuidance,
    "arrow, road-trail, both or off",
    [(Self::Arrow, "arrow"), (Self::RoadTrail, "road-trail"), (Self::Both, "both"), (Self::Off, "off"),]
);

impl GpsGuidance {
    pub const ALL: [Self; 4] = [Self::Arrow, Self::RoadTrail, Self::Both, Self::Off];

    /// Players sharing a world have separate arrow instances but one road surface.
    pub fn arrow(self, split: bool) -> bool {
        matches!(self, Self::Arrow | Self::Both) || (split && self == Self::RoadTrail)
    }

    pub fn trail(self, split: bool) -> bool {
        !split && matches!(self, Self::RoadTrail | Self::Both)
    }
}

pub(super) fn write(table: &mut Table, changes: &Partial) -> Result<()> {
    if changes.race_checkpoints.is_none() && changes.gps_guidance.is_none() {
        return Ok(());
    }
    let nav = table.entry("navigation").or_insert_with(|| Value::Table(Table::new()));
    let nav = nav.as_table_mut().context("navigation must be a table")?;
    if let Some(enabled) = changes.race_checkpoints {
        nav.insert("race_checkpoints".into(), Value::Boolean(enabled));
    }
    if let Some(mode) = changes.gps_guidance {
        nav.insert("gps_guidance".into(), Value::String(mode.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Settings, WorldTuning, file, write};

    #[test]
    fn gps_guidance_round_trips_without_overwriting_other_map_choices() {
        let config = "[navigation]\nrace_checkpoints = true\nother = 17\n";
        let defaults = Settings::from(file::parse(config, "test"));
        assert_eq!(defaults.gps_guidance, GpsGuidance::Arrow);
        for mode in GpsGuidance::ALL {
            let layer = Partial { gps_guidance: Some(mode), ..Default::default() };
            let saved = write::merge(config, &layer).unwrap();
            assert!(saved.contains("other = 17"));
            let settings = Settings::from(file::parse(&saved, "test"));
            assert!(settings.race_checkpoints);
            assert_eq!(WorldTuning::from(&settings).gps_guidance, mode);
            assert_eq!(settings.graphics_layer().gps_guidance, Some(mode));
        }
    }

    #[test]
    fn gps_guidance_chooses_independent_driving_cues() {
        let cues = |mode: GpsGuidance| (mode.arrow(false), mode.trail(false));
        assert_eq!(GpsGuidance::ALL.map(cues), [(true, false), (false, true), (true, true), (false, false)]);
        for mode in GpsGuidance::ALL {
            assert_eq!(mode.arrow(true), mode != GpsGuidance::Off);
            assert!(!mode.trail(true));
        }
    }
}
