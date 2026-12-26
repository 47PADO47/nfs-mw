//! The LAN session's own layer over the frame.

use bevy_ecs::prelude::*;
use bevy_time::Time;
use bevy_window::{PrimaryWindow, Window};

use crate::gui::UiOutput;
use crate::ui::present::Screen;
use crate::ui::theme::{ElementId, UiThemes, slot_layer};
use crate::ui::{Presenter, SharedAssets};

/// The LAN session's feed, vote, countdown and spectator panel (`frontend/lan`). They are the session's, not the car's HUD:
/// they show while the HUD is hidden (the front end, a spectator without a car, the HUD option off) and change every frame,
/// so they are not cached with the HUD's layers.
pub(super) fn present_lan(
    assets: Res<SharedAssets>,
    themes: Res<UiThemes>,
    time: Res<Time>,
    mut presenter: ResMut<Presenter>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut out: ResMut<UiOutput>,
) {
    if themes.frame().lan().hud().is_none() {
        return;
    }
    let screen = Screen { width: window.width(), height: window.height(), pixels_per_point: window.scale_factor() };
    let layer = slot_layer(&themes, ElementId::LanHud, time.elapsed_secs());
    if !layer.nodes.is_empty() {
        presenter.0.present(&layer, &assets.0, screen, &mut out);
    }
}
