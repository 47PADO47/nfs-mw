//! The driving camera, the free camera, and hiding the interface for a picture.
use super::kit::{self, Fmt};
use super::testing;
use crate::extra_options::{Action, CameraPreferences, State};
use crate::settings::{CameraMode, Partial, Settings};

pub(super) fn show(ui: &mut egui::Ui, state: &mut State, settings: &mut Settings, actions: &mut Vec<Action>) {
    let before = state.camera.clone();
    kit::heading(ui, "Free camera");
    free(ui, state, actions);
    kit::heading(ui, "Driving camera");
    if let Some(error) = view(ui, settings) {
        state.message = Some(error);
    }
    chase(ui, &mut state.camera, actions);
    kit::heading(ui, "Pictures");
    let help = "Hides the HUD and every overlay. The shot line can stay: see Overlays.";
    kit::toggle(ui, "Hide the interface", &mut state.hide_ui, None, help);
    let camera = &mut state.camera;
    let default = CameraPreferences::default();
    key_row(ui, "Key to hide it", &mut camera.hide_ui_key, &["F4", "F3", "F2"], &default.hide_ui_key);
    let help = "The game stands still while one of these panels is open.";
    kit::toggle(ui, "Pause under panels", &mut camera.pause_overlays, default.pause_overlays, help);
    if before != state.camera {
        let saved = crate::extra_options::storage::save(state);
        state.message = saved.err().map(|error| format!("Not saved: {error:#}"));
    }
}

/// The camera to drive with, kept for the next start. Why it could not be kept, if so.
pub(super) fn view(ui: &mut egui::Ui, settings: &mut Settings) -> Option<String> {
    let modes: Vec<CameraMode> = crate::modding::camera_views::choices().into_iter().collect();
    let name = |mode: &CameraMode| camera_name(*mode);
    if !kit::pick_named(ui, "View", &mut settings.camera_mode, &modes, CameraMode::Chase, name, "") {
        return None;
    }
    let changes = Partial { camera_mode: Some(settings.camera_mode), ..Default::default() };
    Settings::save(&changes).err().map(|error| error.to_string())
}

pub(super) fn free_row(ui: &mut egui::Ui, state: &State, actions: &mut Vec<Action>) {
    let mut free = state.freecam;
    let help = "WASD to fly, Space and C up and down, Shift faster, mouse or right stick to look, wheel for speed.";
    if kit::toggle(ui, "Free camera", &mut free, None, help) {
        actions.push(Action::Freecam);
    }
}

fn free(ui: &mut egui::Ui, state: &mut State, actions: &mut Vec<Action>) {
    free_row(ui, state, actions);
    kit::needs(ui, state.freecam, "Turn on the free camera.", |ui| {
        let mut fov = state.free_fov.unwrap_or(70.0);
        if kit::slider(
            ui,
            "Field of view",
            &mut fov,
            10.0..=120.0,
            70.0,
            Fmt::unit("°"),
            "Field of view: lower is closer.",
        ) {
            state.free_fov = Some(fov);
        }
    });
    testing::pause(ui, state);
}

fn chase(ui: &mut egui::Ui, camera: &mut CameraPreferences, actions: &mut Vec<Action>) {
    let d = CameraPreferences::default();
    kit::group(ui, "Chase camera", |ui| {
        let help = "For the remake's own chase views.";
        kit::slider(ui, "Distance", &mut camera.distance, 1.0..=30.0, d.distance, Fmt::METRES, help);
        kit::slider(ui, "Height", &mut camera.height, 0.0..=10.0, d.height, Fmt::METRES, help);
        kit::slider(ui, "Field of view", &mut camera.fov, 20.0..=120.0, d.fov, Fmt::unit("°"), help);
        let help = "Moves back and widens as you go faster.";
        kit::toggle(ui, "Zoom with speed", &mut camera.speed_zoom, d.speed_zoom, help);
        let help = "The car stays at the same spot of the picture when you leave a saved view or the free camera.";
        kit::toggle(ui, "Keep the framing", &mut camera.preserve_framing, d.preserve_framing, help);
    });
    kit::group(ui, "Looking around", |ui| {
        kit::toggle(ui, "Look ahead again by itself", &mut camera.auto_center, d.auto_center, "");
        kit::needs(ui, camera.auto_center, "It stays where you look.", |ui| {
            kit::slider(ui, "After", &mut camera.center_delay, 0.0..=30.0, d.center_delay, Fmt::SECONDS, "");
            kit::slider(ui, "Speed", &mut camera.center_speed, 0.1..=20.0, d.center_speed, Fmt::TIMES, "");
        });
        key_row(ui, "Key to look ahead", &mut camera.center_key, &["Home", "Insert", "End"], &d.center_key);
        if kit::action(ui, "Look ahead", "Now", "") {
            actions.push(Action::Center);
        }
    });
}

fn key_row(ui: &mut egui::Ui, label: &str, key: &mut String, keys: &[&str], default: &str) {
    let keys: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
    kit::pick_named(ui, label, key, &keys, default.to_owned(), String::clone, "");
}

fn camera_name(mode: CameraMode) -> String {
    if let CameraMode::Extra(key) = mode {
        return crate::modding::camera_views::name_of(key).unwrap_or_else(|| "Mod camera (not loaded)".into());
    }
    match mode {
        CameraMode::Chase => "Chase",
        CameraMode::DynamicFov => "Chase, wider with speed",
        CameraMode::Bumper => "Bumper (original)",
        CameraMode::Hood => "Hood (original)",
        CameraMode::Close => "Close (original)",
        CameraMode::Far => "Far (original)",
        CameraMode::SuperFar => "Extra far (original)",
        CameraMode::Drift => "Drift (original)",
        CameraMode::Pursuit => "Pursuit (original)",
        CameraMode::Extra(_) => unreachable!("handled above"),
    }
    .into()
}
