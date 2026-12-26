//! What a real night needs besides its sky.

use super::RenderExperiments;

impl RenderExperiments {
    /// These options with the full day and night, and every lamp lit.
    pub fn with_nights(self) -> Self {
        Self {
            full_day_night: true,
            experimental_night: false,
            local_lamps: true,
            local_street_lights: true,
            local_headlights: true,
            local_traffic_headlights: true,
            local_tail_lights: true,
            local_emergency_lights: true,
            ..self
        }
    }
}
