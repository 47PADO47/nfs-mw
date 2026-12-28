//! What each HUD preset sets. The preset's layer sits under the player's own layer, so a value the player set always
//! wins and the preset fills only the rest (`HudSettings::from_layer`).

use super::{HudLayer, HudPreset, NotificationLevel};

impl HudPreset {
    /// The values this preset fills. Every preset covers the same options, so picking one at run time
    /// (`HudSettings::apply_preset`) leaves nothing of the previous one behind.
    pub fn layer(self) -> HudLayer {
        match self {
            Self::Original => covered(false, NotificationLevel::Off),
            Self::Advanced => covered(true, NotificationLevel::All),
        }
    }
}

/// The options a preset covers: the `extras` the original does not have, together. Race and pursuit information stay on in
/// every preset: they are the original's own boards.
fn covered(extras: bool, notifications: NotificationLevel) -> HudLayer {
    HudLayer {
        advanced_telemetry: Some(extras),
        free_roam_extras: Some(extras),
        world_markers: Some(extras),
        race_info: Some(true),
        pursuit_info: Some(true),
        notifications: Some(notifications),
        ..HudLayer::default()
    }
}
