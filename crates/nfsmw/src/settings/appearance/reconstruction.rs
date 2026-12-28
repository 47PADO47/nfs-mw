//! DLSS Ray Reconstruction as stored, beside the DLSS model: visual styles leave it alone.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReconstructionPreset {
    #[default]
    Auto,
    D,
    E,
    F,
}
impl ReconstructionPreset {
    pub const ALL: [Self; 4] = [Self::Auto, Self::D, Self::E, Self::F];
    pub const fn sdk_value(self) -> u32 {
        match self {
            Self::Auto => 0,
            Self::D => 4,
            Self::E => 5,
            Self::F => 6,
        }
    }
}
impl std::fmt::Display for ReconstructionPreset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Auto => "Auto",
            Self::D => "Preset D",
            Self::E => "Preset E",
            Self::F => "Preset F",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RayReconstruction {
    pub enabled: bool,
    pub preset: ReconstructionPreset,
    pub rays: u32,
}
impl Default for RayReconstruction {
    fn default() -> Self {
        let blackbox_gfx::RayReconstruction { enabled, rays, .. } = Default::default();
        Self { enabled, preset: ReconstructionPreset::Auto, rays }
    }
}
impl RayReconstruction {
    pub fn request(self) -> blackbox_gfx::RayReconstruction {
        let Self { enabled, preset, rays } = self;
        blackbox_gfx::RayReconstruction { enabled, preset: preset.sdk_value(), rays }.sanitized()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Appearance, VisualStyle};
    use super::*;
    use crate::settings::{Partial, Settings};

    #[test]
    fn it_round_trips_and_reaches_the_renderer() {
        for (preset, sdk) in ReconstructionPreset::ALL.into_iter().zip([0, 4, 5, 6]) {
            let mut settings = Settings::from(Partial::default());
            settings.appearance.ray_reconstruction = RayReconstruction { enabled: true, preset, rays: 4 };
            let stored = settings.appearance.value().unwrap();
            assert_eq!(Appearance::read(&stored, "round trip").unwrap(), settings.appearance);
            let request = settings.graphics().ray_reconstruction;
            assert_eq!(request, blackbox_gfx::RayReconstruction { enabled: true, preset: sdk, rays: 4 });
        }
    }

    #[test]
    fn visual_styles_keep_it() {
        let mut settings = Settings::from(Partial::default());
        settings.select_visual_style(VisualStyle::Enhanced);
        let chosen = RayReconstruction { enabled: true, preset: ReconstructionPreset::E, rays: 2 };
        settings.appearance.ray_reconstruction = chosen;
        assert_eq!(settings.visual_style(), VisualStyle::Enhanced);
        settings.select_visual_style(VisualStyle::OriginalPc);
        assert_eq!(settings.appearance.ray_reconstruction, chosen);
    }
}
