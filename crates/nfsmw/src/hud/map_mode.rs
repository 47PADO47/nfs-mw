//! What the player's minimap setting does to the frame's map position (`docs/specs/custom-hud-map-impl.md`).

use super::map_source::MapSource;
use super::state::{HudState, MapPosition};
use crate::settings::Settings;

/// Turns the map as the setting of the frame's context asks, or takes the car's place off it.
pub(super) fn apply_map_mode(state: &mut HudState, settings: &Settings) {
    // The Custom map follows the car whatever the minimap setting says, so it keeps the place before the setting hides it.
    state.map_car = state.minimap;
    let orientation = settings.minimap_mode(map_context(state)).orientation();
    state.minimap = state.minimap.zip(orientation).map(|(at, orientation)| MapPosition { orientation, ..at });
}

#[cfg(test)]
#[path = "context_map_tests.rs"]
mod context_map_tests;

pub(super) fn map_context(state: &HudState) -> crate::settings::MinimapContext {
    if state.drag
        || state.race.is_some()
        || state.context.race_stage.is_some()
        || !matches!(state.map_source, MapSource::Stage)
    {
        return crate::settings::MinimapContext::Race;
    }
    crate::settings::MinimapContext::FreeRoam
}
