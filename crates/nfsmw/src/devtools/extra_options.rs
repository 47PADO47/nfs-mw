//! F5 input ownership and screenshot shortcuts.
use crate::extra_options::Action;
use crate::input::{MouseCapture, UiFocus};
use bevy_app::{App, PreUpdate};
use bevy_ecs::prelude::*;
use bevy_input::{ButtonInput, InputSystems, keyboard::KeyCode};
#[derive(Resource, Default)]
pub(super) struct Overlay {
    pub open: bool,
    restore_capture: bool,
    active: bool,
    /// An egui text field had the keyboard last pass: the heat keys stay off.
    pub typing: bool,
    /// egui wanted the pointer last pass (it is over a panel, or dragging): the mouse does not look round.
    pub pointer: bool,
    /// The heat toast (`notices.rs`).
    pub toast: Option<Toast>,
    /// When the notice about the testing options came up, seconds of real time; `None` with none to announce.
    pub testing_since: Option<f64>,
}
/// What a heat key did: the text, when it came up and how long it stays, seconds of real time.
pub(super) struct Toast {
    pub text: String,
    pub since: f64,
    pub stays: f64,
}
/// How long the heat toast stays up, seconds.
const TOAST_SECS: f64 = 2.5;
/// The time a longer text gets, seconds per character.
const TOAST_SECS_PER_CHAR: f64 = 0.07;
/// The keys that step the testing heat (the original Extra Options' `ChangeHeatLevel` default is Page Up).
const HEAT_KEYS: [(KeyCode, i8); 2] = [(KeyCode::PageUp, 1), (KeyCode::PageDown, -1)];
pub(super) fn build(app: &mut App) {
    app.insert_resource(Overlay {
        open: std::env::var("NFSMW_EXTRA_OVERLAY").as_deref() == Ok("1"),
        ..Default::default()
    })
    .add_systems(PreUpdate, spare_escape.after(InputSystems).before(super::graphics_lab::toggle))
    .add_systems(
        PreUpdate,
        toggle.after(InputSystems).after(super::graphics_lab::toggle).before(crate::input::update_actions),
    );
}
/// Escape in a text field or an open list leaves that, not the panel around it. The console closes all the same.
fn spare_escape(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    gui: Option<Res<crate::gui::Gui>>,
    console: Res<super::Console>,
) {
    if keys.just_pressed(KeyCode::Escape)
        && !console.open
        && gui.is_some_and(|gui| super::pad_nav::holds_escape(&gui.ctx))
    {
        keys.reset(KeyCode::Escape);
    }
}
fn key(name: &str) -> KeyCode {
    match name {
        "Insert" => KeyCode::Insert,
        "End" => KeyCode::End,
        "F3" => KeyCode::F3,
        "F2" => KeyCode::F2,
        "F4" => KeyCode::F4,
        _ => KeyCode::Home,
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn toggle(
    mut overlay: ResMut<Overlay>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut host: NonSendMut<crate::app::Host>,
    mut capture: ResMut<MouseCapture>,
    mut focus: ResMut<UiFocus>,
    mut garage: ResMut<crate::garage::Overlay>,
    mut lab: ResMut<super::GraphicsLab>,
    mut console: ResMut<super::Console>,
    (passthrough, dev): (Option<ResMut<crate::input::CameraPassthrough>>, Option<Res<super::panels::DevPanels>>),
) {
    if keys.just_pressed(KeyCode::F5) && !garage.menu {
        overlay.open = !overlay.open;
        if let Some(state) = host.scene.extra_options() {
            state.hide_ui = false;
        }
        if overlay.open {
            garage.set_open(false, &mut capture, &mut focus);
            lab.close(&mut capture, &mut focus);
            console.set_open(false, &mut capture, &mut focus);
        }
        keys.reset(KeyCode::F5);
    }
    if keys.just_pressed(KeyCode::F6)
        || keys.just_pressed(KeyCode::F8)
        || keys.just_pressed(KeyCode::F12)
        || garage.menu
    {
        overlay.open = false;
        if let Some(state) = host.scene.extra_options() {
            state.hide_ui = false;
        }
    }
    if overlay.open && keys.just_pressed(KeyCode::Escape) {
        overlay.open = false;
        keys.reset(KeyCode::Escape);
    }
    // The heat keys work while driving in local single player only: not over a menu (the pause menu, the post-race
    // screens), not in split screen, where Page Up / Page Down are the arrow-block player's gears.
    let driving = !host.scene.paused() && !host.scene.split_active();
    if !console.open
        && !garage.open
        && !garage.menu
        && !lab.open
        && let Some(state) = host.scene.extra_options()
    {
        let hide = key(&state.camera.hide_ui_key);
        if keys.just_pressed(hide) {
            state.hide_ui = !state.hide_ui;
            if state.hide_ui {
                overlay.open = false;
            }
            keys.reset(hide);
        }
        let center = key(&state.camera.center_key);
        if !overlay.open && keys.just_pressed(center) {
            keys.reset(center);
            let host = &mut *host;
            if let Some(renderer) = host.renderer.as_mut() {
                let _ = host.scene.apply_extra_option(renderer.as_mut(), Action::Center);
            }
        }
        heat_keys(&mut keys, &mut host, driving && !overlay.typing);
    }
    overlay.sync(&mut capture, &mut focus);
    let other = console.open || garage.open || garage.menu || dev.is_some_and(|dev| dev.any());
    host.scene.set_overlay_open(overlay.open || lab.open || other);
    // The free camera keeps the keyboard and the mouse under F5 and F8 while egui does not want them (`input/camera_pass.rs`).
    if let Some(mut passthrough) = passthrough {
        *passthrough = crate::input::CameraPassthrough::for_panels(
            overlay.open || lab.open,
            other,
            overlay.typing,
            overlay.pointer,
        );
    }
    if lab.open || console.open {
        capture.0 = false;
        focus.0 = true;
    }
}

/// Page Up / Page Down step the testing heat. A handled key is reset, so no binding (a gear, a menu shoulder) sees it.
fn heat_keys(keys: &mut ButtonInput<KeyCode>, host: &mut crate::app::Host, allowed: bool) {
    if !allowed || !host.scene.extra_options().is_some_and(|state| state.local_allowed) {
        return;
    }
    for (code, delta) in HEAT_KEYS {
        if !keys.just_pressed(code) {
            continue;
        }
        keys.reset(code);
        let Some(renderer) = host.renderer.as_mut() else { continue };
        if let Err(e) = host.scene.apply_extra_option(renderer.as_mut(), Action::HeatStep(delta)) {
            log::info!("heat key: {e:#}");
        }
    }
}

impl Overlay {
    /// Takes the text a heat key left in `state`, and drops the one whose time is over.
    pub(super) fn follow_toast(&mut self, state: Option<&mut crate::extra_options::State>, now: f64) {
        if let Some(text) = state.and_then(|state| state.toast.take()) {
            let stays = TOAST_SECS.max(text.chars().count() as f64 * TOAST_SECS_PER_CHAR);
            self.toast = Some(Toast { text, since: now, stays });
        }
        self.toast.take_if(|toast| now > toast.since + toast.stays);
    }

    pub(super) fn sync(&mut self, capture: &mut MouseCapture, focus: &mut UiFocus) {
        if self.open {
            if !self.active {
                self.restore_capture = capture.0;
            }
            self.active = true;
            capture.0 = false;
            focus.0 = true;
            return;
        }
        if self.active {
            capture.0 = self.restore_capture;
            focus.0 = false;
            self.active = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panel_close_restores_capture_and_drops_ui_focus() {
        let mut overlay = Overlay { open: true, ..Default::default() };
        let mut capture = MouseCapture(true);
        let mut focus = UiFocus(false);
        overlay.sync(&mut capture, &mut focus);
        assert!(!capture.0 && focus.0);
        overlay.open = false;
        overlay.sync(&mut capture, &mut focus);
        assert!(capture.0 && !focus.0);
        overlay.sync(&mut capture, &mut focus);
        assert!(capture.0 && !focus.0);
    }
}
