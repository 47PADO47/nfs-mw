//! Fills the Custom HUD's feed (`ui/theme/custom/feed.rs`) from the frame: the HUD state, the options, the clock and the
//! window. The HUD plugin calls it on each frame a theme with its own components draws, and on the ones that hide the HUD
//! but keep the police camera of an arrest.

use std::sync::Arc;

use bevy_time::Time;
use blackbox_ui::ThemeId;

use super::notify::HudNotifications;
use super::state::HudState;
use crate::input::{Action, Bindings, InputPresentation};
use crate::settings::Settings;
use crate::ui::present::Screen;
use crate::ui::theme::custom::CustomFeed;
use crate::ui::theme::{ElementId, UiThemes};

/// What the feed is made of.
pub(super) struct Sources<'a> {
    pub state: &'a HudState,
    pub settings: &'a Settings,
    pub notifications: &'a HudNotifications,
    pub time: &'a Time,
    pub screen: Screen,
    pub bindings: Option<&'a Bindings>,
    pub input: Option<&'a InputPresentation>,
}

/// Stores this frame's feed for `themes`' components: the state is cloned once here and shared after.
pub(super) fn fill(themes: &UiThemes, from: &Sources<'_>) {
    let options = from.settings.hud_options;
    themes.custom().set(CustomFeed {
        hud: Arc::new(from.state.clone()),
        settings: options,
        units: from.settings.speed_units,
        transmission: from.settings.transmission,
        elapsed_s: from.time.elapsed_secs(),
        delta_s: from.time.delta_secs(),
        screen: from.screen,
        // The notices and the feedback lane, their text in the current language. Motion reduction shows the bounty
        // delta's sum at once instead of counting it up.
        notifications: Some(from.notifications.view(from.settings.speed_units, !options.motion_reduction)),
        readout: 0.0, // The cell keeps it.
        interact: from.bindings.map(|bindings| {
            let device = from.input.map(|input| input.device).unwrap_or_default();
            crate::ui::prompts::for_action(bindings, Action::Interact, device)
        }),
    });
}

/// Whether the active theme draws the busted overlay with its own component, not from the package.
pub(super) fn draws_busted_overlay(themes: &UiThemes) -> bool {
    !themes.hud_is_static() && themes.provided_by(ElementId::BustedOverlay).is_some_and(|id| id != ThemeId::Original)
}
