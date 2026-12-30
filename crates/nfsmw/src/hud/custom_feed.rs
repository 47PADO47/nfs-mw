//! Fills the Custom HUD's feed (`ui/theme/custom/feed.rs`) from the frame: the HUD state, the options, the clock and the
//! window. The HUD plugin calls it on each frame a theme with its own components draws, and on the ones that hide the HUD
//! but keep the police camera of an arrest, or show a race's message card.

use std::sync::Arc;

use bevy_time::Time;
use blackbox_ui::ThemeId;

use super::MapFace;
use super::bind::HudBinding;
use super::notify::HudNotifications;
use super::state::HudState;
use super::viewport::parameters;
use crate::input::{Action, Bindings, InputPresentation};
use crate::settings::hud::{HudSettings, MapMode};
use crate::settings::{MinimapMode, Settings, UiStyle};
use crate::ui::present::Screen;
use crate::ui::prompts::{self, Prompt};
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
    /// Fraction of the lights revealed by the police detector.
    pub radar_reveal: f32,
    /// The game's minimap in the HUD's tree.
    pub map_face: Option<MapFace>,
    /// The career's total bounty while it is told, and the seconds it has been up (`total_bounty.rs`).
    pub total_bounty: Option<(u32, f32)>,
}

/// [`fill`] with what the HUD package's objects tell on a frame that places them: the detector's sweep and the minimap.
pub(super) fn fill_bound(themes: &UiThemes, from: Sources<'_>, binding: &HudBinding) {
    let placement = parameters(from.screen, from.settings.hud_layout);
    let (radar_reveal, map_face) = (binding.radar_reveal(), binding.map_face(placement));
    fill(themes, &Sources { radar_reveal, map_face, total_bounty: binding.total_bounty(), ..from });
}

/// What to press for `action` on the device the player uses.
fn prompt(from: &Sources<'_>, action: Action) -> Option<Prompt> {
    let device = from.input.map(|input| input.device).unwrap_or_default();
    Some(prompts::for_action(from.bindings?, action, device))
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
        notifications: Some(from.notifications.view(!options.motion_reduction)),
        readout: 0.0, // The cell keeps it, and works out how much of the HUD shows.
        shown: 1.0,
        interact: prompt(from, Action::Interact),
        inbox: prompt(from, Action::Inbox),
        card_age: from.card_age,
        radar_reveal: from.radar_reveal,
        map_face: from.map_face.clone(),
        total_bounty: from.total_bounty,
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
