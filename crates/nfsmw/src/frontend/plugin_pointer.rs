//! Where a pointer press lands on the front end: the world map picture and the screens' buttons.

use super::*;

/// What the world map needs, grouped so the frame system stays within Bevy's parameter limit.
#[derive(SystemParam)]
pub(super) struct MapParams<'w, 's> {
    pub(super) overlay: ResMut<'w, WorldMapOverlay>,
    pub(super) mouse: Res<'w, ButtonInput<MouseButton>>,
    /// The theme registry: whether the active theme draws the map chrome, and the feed that chrome reads.
    pub(super) themes: Res<'w, UiThemes>,
    /// The mods, for the rows of the options' Mods page (`bb.menus`); absent without mods.
    pub(super) mods: Option<NonSend<'w, crate::modding::Mods>>,
    /// The keys typed this frame, for a screen that takes text.
    pub(super) typed: ResMut<'w, TypedKeys>,
    /// Split screen: the device whose Start went down, and the seats of a race (`flow_split.rs`).
    pub(super) split: ResMut<'w, crate::input::SplitInput>,
    /// The connected pads, for a co-op guest on a pad.
    pub(super) pads: Query<'w, 's, (Entity, &'static Gamepad)>,
}

/// Whether the pointer is over the world map's picture, where the map draws its own cross cursor. Outside it (the
/// buttons, the list) the system pointer shows, so it can click. `app::cursor::update` owns the pointer's visibility
/// and asks this.
pub fn map_pointer_on_picture(fe: &Frontend, window: &Window) -> bool {
    let map_on_top =
        matches!(fe.stage, Stage::Map) && fe.screens.top() == Some(crate::frontend::ids::screen::WORLD_MAP);
    if !map_on_top {
        return false;
    }
    // The themed full-screen map draws its own cursor over the whole window.
    if fe.map_chrome == Chrome::Drawn {
        return true;
    }
    feng_point(window)
        .map(layout::view_of)
        .is_some_and(|view| (0.0..=1.0).contains(&view[0]) && (0.0..=1.0).contains(&view[1]))
}

/// What a click on the menus presses.
pub(super) enum Press {
    /// Accept, held while the button is held.
    Accept,
    /// Back, once.
    Back,
    /// Quit, once, as the quit action does on the main menu.
    Quit,
    /// A face button, once, as the pad mask it presses (Game Stats on the main menu, Randomize on the Quick Play brief, Defaults,
    /// View Tutorial, Showcase).
    Button(u32),
    /// A screen's own part (an option row or its arrow), with what it queued.
    Screen(Vec<Command>),
    Nothing,
}

/// What a click at a point of the menus presses: a footer hint first, then the screen's own parts, then a button.
pub(super) fn press_at(
    fe: &mut Frontend,
    point: Vec2,
    bindings: &Bindings,
    device: InputDevice,
    env: &mut Env,
) -> Press {
    match fe.screens.hint_at(point, bindings, device) {
        Some(Action::MenuAccept) => return Press::Accept,
        Some(Action::MenuBack) => return Press::Back,
        Some(Action::MenuQuit) => return Press::Quit,
        Some(Action::MenuButton1) => return Press::Button((pad::BUTTON0 << 1) | (pad::BUTTON0 << 5)),
        Some(Action::MenuButton2) => return Press::Button(pad::BUTTON0 << 4),
        Some(Action::MenuButton3) => return Press::Button(pad::BUTTON0),
        Some(Action::JukeboxGrab) => return Press::Button(pad::BUTTON0 << 5),
        Some(Action::MenuTriggerLeft) => return Press::Button(pad::LTRIGGER),
        Some(Action::MenuTriggerRight) => return Press::Button(pad::RTRIGGER),
        _ => {}
    }
    if let Some(commands) = fe.screens.click(point, env) {
        return Press::Screen(commands);
    }
    if fe.screens.focus_button_at(point) {
        return Press::Accept;
    }
    if fe.screens.release_at(point, crate::frontend::ids::MOUSE_LEFT_RELEASED) {
        return Press::Nothing;
    }
    Press::Nothing
}

/// The full-screen themes each keep a frozen frame under the confirmation dialog.
pub(super) fn present_map(map: &MapParams, chrome: Chrome, bindings: &Bindings, device: InputDevice, aspect: f32) {
    let (custom, view) = (map.themes.custom_world_map(), map.themes.world_map_view());
    match (chrome, map.overlay.open) {
        (Chrome::Drawn, true) => {
            // Each theme reads its own cell; the one not active is never drawn, so both carry the same frame.
            let hints = control::hints(bindings, device, &map.overlay);
            let frame = map.overlay.frame(chrome);
            let mut tabbed = match frame.session.editing {
                Some(_) => hints.clone(),
                None => control::with_tabs(hints.clone(), frame.session.filter, bindings, device),
            };
            crate::frontend::screens::legend::in_order(&mut tabbed);
            custom.set(FullMapSnapshot { frame: frame.clone(), hints: tabbed, aspect });
            view.set(MapSnapshot { frame, hints, aspect });
        }
        _ => {
            custom.clear();
            view.clear();
        }
    }
}

#[cfg(test)]
#[path = "plugin_pointer_jukebox_tests.rs"]
mod jukebox_tests;
