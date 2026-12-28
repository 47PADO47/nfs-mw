//! Lighting debug views of the native renderer (`RenderExperiments::lighting_debug`).

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum LightingDebug {
    #[default]
    Off,
    SunVisibility,
    AmbientVisibility,
    Cascades,
    ShadowBlockers,
    ShadowPenumbra,
}

impl std::fmt::Display for LightingDebug {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Off => "off",
            Self::SunVisibility => "sun visibility",
            Self::AmbientVisibility => "AO visibility",
            Self::Cascades => "cascade coverage",
            Self::ShadowBlockers => "shadow blocker count",
            Self::ShadowPenumbra => "shadow filter radius",
        })
    }
}
