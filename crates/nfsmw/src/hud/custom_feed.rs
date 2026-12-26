//! Fills the Custom HUD's feed (`ui/theme/custom/feed.rs`) from the frame: the HUD state, the options, the clock and the
//! window. The HUD plugin calls it on each frame a theme with its own components draws, and on the ones that hide the HUD
//! but keep the police camera of an arrest, or show a race's message card.

use std::sync::Arc;

use bevy_time::Time;
use blackbox_ui::ThemeId;

use super::notify::HudNotifications;
use super::state::HudState;
use crate::input::{Action, Bindings, InputPresentation};
use crate::settings::hud::{HudSettings, MapMode};
use crate::settings::{MinimapMode, Settings, UiStyle};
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
    /// Seconds the race's message card has been up (`message_card.rs`).
    pub card_age: Option<f32>,
    /// Seconds since the police detector's last click.
    pub radar_beat: f32,
}

/// Honour the map switch for the active context without losing the car position used by GPS directions.
/// Only the frame copy changes, so switching contexts restores the chosen placement and zoom.
pub(super) fn display_options(state: &HudState, settings: &Settings) -> HudSettings {
    let mut options = settings.hud_options;
    if settings.ui_style == UiStyle::Custom
        && settings.minimap_mode(super::map_mode::map_context(state)) == MinimapMode::Off
    {
        options.map_mode = MapMode::Off;
    }
    options
}

/// Stores this frame's feed for `themes`' components: the state is cloned once here and shared after.
pub(super) fn fill(themes: &UiThemes, from: &Sources<'_>) {
    let options = display_options(from.state, from.settings);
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
        readout: 0.0, // The cell keeps it, and works out how much of the HUD shows.
        shown: 1.0,
        interact: from.bindings.map(|bindings| {
            let device = from.input.map(|input| input.device).unwrap_or_default();
            crate::ui::prompts::for_action(bindings, Action::Interact, device)
        }),
        card_age: from.card_age,
        radar_beat: from.radar_beat,
        mirror: from.settings.rear_view_mirror,
    });
}

/// Whether the active theme draws what stands alone over the frame with its own component of `slot`, not from the package.
/// The message card is a part of Custom's banner only.
pub(super) fn draws_alone(themes: &UiThemes, slot: ElementId) -> bool {
    let theme = themes.provided_by(slot).filter(|_| !themes.hud_is_static());
    match slot {
        ElementId::Banner => theme == Some(ThemeId::Custom),
        _ => theme.is_some_and(|id| id != ThemeId::Original),
    }
}
