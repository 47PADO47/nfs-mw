//! Context rows share the existing minimap choices and effects.
use super::*;
use crate::settings::MinimapContext;

/// The original's names of the two views (`OPT_GAMEPLAY_MINIMAP_STATIC`, `OPT_GAMEPLAY_MINIMAP_ROTATE`).
pub(super) const LABEL_STATIC: u32 = 0xF755_95F2;
pub(super) const LABEL_ROTATE: u32 = 0xF4B0_0E99;

pub(super) fn next(mode: MinimapMode, forward: bool) -> MinimapMode {
    let modes = [MinimapMode::Fixed, MinimapMode::Rotating, MinimapMode::Off];
    let at = modes.iter().position(|candidate| *candidate == mode).unwrap_or(0);
    modes[cycle(at, modes.len(), forward)]
}

pub(super) fn data(mode: MinimapMode, style: UiStyle) -> Data {
    match mode {
        MinimapMode::Fixed if style == UiStyle::Remastered => message("options-remastered-fixed"),
        MinimapMode::Rotating if style == UiStyle::Remastered => message("options-remastered-rotating"),
        MinimapMode::Fixed => Data::Label(LABEL_STATIC),
        MinimapMode::Rotating => Data::Label(LABEL_ROTATE),
        MinimapMode::Off => Data::Label(LABEL_OFF),
    }
}

pub(super) fn step(context: MinimapContext, settings: &mut Settings, changes: &mut Partial, forward: bool) {
    let mode = Some(next(settings.minimap_mode(context), forward));
    match context {
        MinimapContext::FreeRoam => {
            settings.free_roam_map_mode = mode;
            changes.free_roam_map_mode = mode;
        }
        MinimapContext::Race => {
            settings.race_map_mode = mode;
            changes.race_map_mode = mode;
        }
    }
}
