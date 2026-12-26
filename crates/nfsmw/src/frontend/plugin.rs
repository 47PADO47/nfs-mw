//! The Bevy side of the front end: drives the flow every frame and draws the screens.

use bevy_app::{App, AppExit, Plugin, Update};
use bevy_asset::Assets;
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;
use bevy_image::Image;
use bevy_input::keyboard::KeyCode;
use bevy_input::mouse::MouseButton;
use bevy_input::{ButtonInput, gamepad::Gamepad};
use bevy_time::Time;
use bevy_window::{PrimaryWindow, Window};
use blackbox_feng::runtime::pad;
use game_install::GameDir;
use glam::Vec2;

use super::flow::{Boot, Frontend, Stage, Start};
use super::logic::{Command, Env};
use super::plugin_keys::{TypedKeys, collect_typed, pad_mask, text_mask};
use super::pointer::{self, feng_point};
use super::screens::{MenuLayers, Presented};
use super::script::{self, UiScript};
use super::world_map::{Chrome, WorldMapOverlay, control, layout};
use super::{browse::Browse, career_settings};
use crate::app::{FrameSet, Host};
use crate::devtools::Console;
use crate::gui::UiOutput;
use crate::hud::HudPresent;
use crate::input::{Action, ActionState, Bindings, InputDevice, InputPresentation, MouseCapture};
use crate::settings::Settings;
use crate::ui::present::{FENG_HEIGHT, Screen};
use crate::ui::theme::custom::FullMapSnapshot;
use crate::ui::theme::remastered::MapSnapshot;
use crate::ui::theme::{ElementId, UiThemes, slot_layer};
use crate::ui::{Presenter, SharedAssets};

#[path = "plugin_pointer.rs"]
mod pointer_input;
pub use pointer_input::map_pointer_on_picture;
use pointer_input::{Press, press_at};

/// Longest step the screens' clock takes, so a stall does not skip animations.
const MAX_STEP: f32 = 0.1;

pub struct FrontendPlugin {
    pub dir: GameDir,
    pub start: Start,
    /// A scripted pad that replaces the real input (`--ui-script`).
    pub script: Option<UiScript>,
    /// The sidebar that picks the screens, for `feng-viewer` (`Start::Browse`).
    pub browse: Option<Browse>,
    /// The career being played: the same handle the HUD and the world hold.
    pub career: crate::career::CareerHandle,
    /// A backdrop look that stays whatever the screens ask for (`view-screen --look`, for checking the looks offscreen).
    pub look: Option<super::look::Look>,
    /// The camera of the backdrop the command line puts in the window, which the screens move (`view-screen`). Other
    /// runs build their backdrops themselves and leave it empty.
    pub camera: super::camera_rig::CameraRig,
}

impl Plugin for FrontendPlugin {
    fn build(&self, app: &mut App) {
        super::jukebox::prime(&self.dir);
        super::credits::prime(&self.dir);
        // The screens and the UI assets load on background threads, so the window opens at once. The systems below wait
        // for what they draw with (`pending.rs`).
        super::pending::install(app, self);
        let (ready, assets) = (resource_exists::<Frontend>, resource_exists::<SharedAssets>);
        app.init_resource::<WorldMapOverlay>()
            .init_resource::<Assets<Image>>()
            .init_resource::<TypedKeys>()
            .add_systems(Update, collect_typed.before(update).run_if(ready))
            .add_systems(Update, (update, career_settings::follow).chain().in_set(FrameSet::Frontend).run_if(ready))
            .add_systems(Update, present.in_set(FrameSet::Hud).before(HudPresent).run_if(ready).run_if(assets))
            .add_systems(Update, pointer::apply.run_if(assets));
        super::lan::build(app);
    }
}

/// What the world map needs, grouped so the frame system stays within Bevy's parameter limit.
#[derive(SystemParam)]
struct MapParams<'w, 's> {
    overlay: ResMut<'w, WorldMapOverlay>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    /// The theme registry: whether the active theme draws the map chrome, and the feed that chrome reads.
    themes: Res<'w, UiThemes>,
    /// The mods, for the rows of the options' Mods page (`bb.menus`); absent without mods.
    mods: Option<NonSend<'w, crate::modding::Mods>>,
    /// The keys typed this frame, for a screen that takes text.
    typed: ResMut<'w, TypedKeys>,
    /// Split screen: the device whose Start went down, and the seats of a race (`flow_split.rs`).
    split: ResMut<'w, crate::input::SplitInput>,
    /// The connected pads, for a co-op guest on a pad.
    pads: Query<'w, 's, (Entity, &'static Gamepad)>,
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut fe: ResMut<Frontend>,
    mut host: NonSendMut<Host>,
    actions: Res<ActionState>,
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<Settings>,
    time: Res<Time>,
    mut console: ResMut<Console>,
    mut capture: ResMut<MouseCapture>,
    mut exit: MessageWriter<AppExit>,
    input: Res<InputPresentation>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut bindings: ResMut<Bindings>,
    mut clicking: Local<bool>,
    mut wheel: Local<f32>,
    overlays: (ResMut<crate::garage::Overlay>, ResMut<crate::devtools::GraphicsLab>, ResMut<crate::input::UiFocus>),
    mut map: MapParams,
) {
    let _trace = blackbox_trace::scope("Frontend: update");
    let (mut garage, mut lab, mut focus) = overlays;
    if fe.graphics_requested {
        fe.graphics_requested = false;
        fe.latch = true;
        lab.open_from_menu(&mut capture, &mut focus);
    }
    if lab.open {
        if !fe.graphics_visible {
            let mut pending = std::mem::take(&mut fe.changed);
            fe.save_settings(&mut pending);
            fe.changed = pending;
        }
        fe.graphics_visible = true;
        *clicking = false;
        *wheel = 0.0;
        return;
    }
    if fe.graphics_visible {
        fe.graphics_visible = false;
        fe.latch = true;
    }
    if garage.open || garage.had_input {
        fe.advance_parked_career_clock(time.delta_secs().min(MAX_STEP), settings.appearance.lighting.freeze_sun);
        *clicking = false;
        *wheel = 0.0;
        return;
    }
    let (fe, host) = (&mut *fe, &mut *host);
    fe.screens.set_aspect(window.width() / window.height());
    fe.screens.set_list_geometry(super::screens::ListGeometry::of(&settings));
    let Some(caps) = host.renderer.as_ref().map(|r| *r.capabilities()) else { return };
    let mut changed = std::mem::take(&mut fe.changed);
    // The screens work on a copy so the resource is only marked as changed when a setting really changed.
    let mut current = *settings;
    let mut env = Env { settings: &mut current, changed: &mut changed, caps, mods: map.mods.as_deref() };
    fe.begin(host, &mut env);
    fe.poll_garage(host, &mut env, &mut garage);
    if fe.menu_garage_requested || garage.menu_requested {
        let mut pending_mask = pad_mask(&actions);
        if actions.just_pressed(Action::Click)
            && feng_point(&window)
                .is_some_and(|point| fe.screens.hint_at(point, &bindings, input.device) == Some(Action::MenuBack))
        {
            pending_mask |= pad::BACK;
        }
        let dt = time.delta_secs().min(MAX_STEP);
        fe.advance_parked_career_clock(dt, settings.appearance.lighting.freeze_sun);
        fe.garage_loading_frame(dt, pending_mask, host, &mut env, &mut garage);
        fe.changed = changed;
        return;
    }
    if garage.menu {
        capture.0 = false;
        focus.0 = false;
    }
    if super::lan::gate(fe, host, &mut env) {
        return;
    }
    // The sidebar's pick is shown on the frame after it was clicked (its scene runs after this system).
    let picked = fe.browse.as_ref().and_then(Browse::take);
    if let Some(name) = picked {
        fe.show_browsed(&name, host, &mut env);
    }
    // Escape belongs to the front end unless the console had it (it closes the console on the same press).
    let console_had_it = console.open || fe.console_was_open;
    fe.console_was_open = console.open;
    host.cancel_handled = !console.open;
    host.flow_driven = true;
    let top = fe.screens.top().map(str::to_owned);
    let scripted = fe.script.as_mut().and_then(|script| script.next_mask_on(top.as_deref()));
    // A screenshot waits for the world while the loading screen is up (the world is not in the window until it is built).
    host.hold_capture = fe.script.as_ref().is_some_and(|s| !s.is_over()) || fe.stage == Stage::Loading;
    let dt = if scripted.is_some() { script::STEP } else { time.delta_secs().min(MAX_STEP) };
    fe.advance_parked_career_clock(dt, settings.appearance.lighting.freeze_sun);
    // A slot waiting for its key takes the next key pressed; Escape cancels the wait.
    let script_key = fe.script.as_mut().and_then(UiScript::take_key);
    // The pointer on the screen (FEng units): a scripted run sets it (`pointer X Y`), else it is the window's.
    let pointer = fe.script.as_ref().and_then(UiScript::pointer).or_else(|| feng_point(&window));
    let device = fe.script.as_ref().and_then(|s| s.device).unwrap_or(input.device);
    fe.screens.set_input_device(device);
    fe.screens.trace_device(device, input.active_pad.is_some(), input.disconnected, scripted.is_some());
    let remapping = super::controller_remap::update(fe, &mut bindings, &keys, script_key, input.active_pad, &map.pads);
    let controller_wait = fe.controller_remap.as_ref().map(|capture| (capture.control, capture.slot, capture.hint()));
    fe.screens.set_key_texts(super::controls_pages::texts(&bindings, fe.remap, controller_wait));
    let mut mask = scripted.unwrap_or_else(|| pad_mask(&actions));
    if fe.jukebox_active() && scripted.is_none() {
        mask &= !((pad::BUTTON0 << 1) | (pad::BUTTON0 << 5));
        if actions.pressed(Action::JukeboxGrab) {
            mask |= pad::BUTTON0 << 5;
        }
    }
    if fe.garage_ui.is_some() && (keys.pressed(KeyCode::Digit4) || script_key == Some(KeyCode::Digit4)) {
        mask |= pad::START;
    }
    // A click does what accept does while the game boots: it skips a movie and continues from the title screen.
    if matches!(fe.stage, Stage::Boot(_)) && actions.pressed(Action::Click) {
        mask |= pad::ACCEPT;
    }
    // On the menus a click presses what is under the pointer and holds accept while a button is held. A sidebar's
    // list takes its own clicks and wheel turns, so none of them reach the screen under it.
    let (mut press_back, mut press_quit, mut press_buttons) = (false, false, 0);
    let on_list = fe.browse.as_ref().is_some_and(Browse::over_panel);
    // The GPS Yes/No dialog is the one menu that opens over the map; it takes the menu click and pad handling too.
    let dialog_over_map = matches!(fe.stage, Stage::Map) && fe.screens.top() == Some(super::ids::screen::DIALOG);
    // The GPS dialog follows the pointer with its focus, so the answer under it shows as selected before a click.
    if dialog_over_map && let Some(point) = pointer {
        fe.screens.hover(point, &mut env);
    }
    if !remapping && (matches!(fe.stage, Stage::Menus | Stage::Paused) || dialog_over_map) {
        // A vertical menu follows the pointer's movement: the row under it is selected, as the keys would.
        if !on_list {
            fe.screens.hover_row(pointer, &mut env);
        }
        if actions.just_pressed(Action::Click)
            && !on_list
            && let Some(point) = pointer
        {
            match press_at(fe, point, &bindings, device, &mut env) {
                Press::Accept => *clicking = true,
                Press::Back => press_back = true,
                Press::Quit => press_quit = true,
                Press::Button(bits) => press_buttons |= bits,
                Press::Screen(commands) => fe.apply(commands, host, &mut env),
                Press::Nothing => {}
            }
        }
        if !actions.pressed(Action::Click) {
            *clicking = false;
        }
        if *clicking {
            mask |= pad::ACCEPT;
        }
        if press_back {
            mask |= pad::BACK;
        }
        mask |= press_buttons;
    }
    if let Some(line) = fe.script.as_mut().and_then(UiScript::take_console) {
        console.queue_lines(vec![line]);
    }
    // A screen that takes text (the alias name prompt) gets the typed characters, and only Enter and Escape press its pad.
    if matches!(fe.stage, Stage::Menus | Stage::Paused) && fe.screens.wants_text() {
        let typed = std::mem::take(&mut map.typed.0).into_iter();
        let scripted_text = fe.script.as_mut().and_then(UiScript::take_text).unwrap_or_default();
        // In a script `~` is Backspace.
        let from_script = scripted_text.chars().map(|c| match c {
            '~' => super::name_entry::TextKey::Backspace,
            c => super::name_entry::TextKey::Char(c),
        });
        for key in typed.chain(from_script) {
            let commands = fe.screens.type_key(key, &mut env);
            fe.apply(commands, host, &mut env);
        }
        if scripted.is_none() {
            mask = text_mask(&keys);
        }
    } else {
        map.typed.0.clear();
    }
    // The wheel scrolls the menus a notch at a time; the fraction of a notch waits for the next frame.
    let remapping = remapping || fe.remap.is_some() || fe.controller_remap.is_some();
    let menus = matches!(fe.stage, Stage::Menus | Stage::Paused) && !on_list && !remapping;
    let notches = super::plugin_keys::menu_wheel_steps(&actions, &mut wheel, menus);
    if notches != 0 {
        let commands = fe.screens.scroll(notches, &mut env);
        fe.apply(commands, host, &mut env);
    }
    mask = super::plugin_keys::after_transition(fe, mask, remapping, env.custom_look());
    match fe.stage {
        Stage::Boot(Boot::Movie { bypass, .. }) => {
            let skip = bypass
                && (actions.just_pressed(Action::MenuAccept)
                    || actions.just_pressed(Action::MenuStart)
                    || actions.just_pressed(Action::Click));
            if host.scene.finished() || skip {
                fe.next_boot(host, &mut env);
            }
        }
        Stage::Movie { .. } => fe.movie_frame(&actions, host, &mut env),
        // Nothing pauses or skips the loading screen: the pad only drives its animation (mask 0 below).
        Stage::Loading => fe.loading_frame(dt, host, &mut env),
        Stage::Playing => {
            // The GPS dialog's Yes resumes the game; the map overlay it left open is cleared here.
            if map.overlay.open {
                map.overlay.close(fe.screens.assets());
                map.themes.custom_world_map().clear();
                map.themes.world_map_view().clear();
            }
            fe.poll_race_cover(host, &mut env);
            fe.poll_bust(host, &mut env);
            fe.poll_race(host, &mut env);
            fe.poll_career(host, &mut env);
            // An auto shop asks the garage to open on the next frame (`cursor.rs` opens it, as the start request does).
            if std::mem::take(&mut fe.auto_shop_requested) {
                garage.menu_requested = true;
                fe.poll_garage(host, &mut env, &mut garage);
            }
            let scripted_start = mask & pad::START != 0 && fe.last_mask & pad::START == 0;
            // The loading screen may have covered a race start just now: nothing pauses it.
            let playing = fe.stage == Stage::Playing;
            let pause = playing
                && (input.disconnected
                    || (!console_had_it
                        && (actions.just_pressed(Action::Cancel)
                            || actions.just_pressed(Action::MenuStart)
                            || scripted_start)));
            if pause {
                capture.0 = false;
                fe.pause(host, &mut env);
            }
            let map_key = actions.just_pressed(Action::Map) || script_key == Some(KeyCode::KeyM);
            if playing && !pause && !console_had_it && map_key {
                control::open(fe, &mut map.overlay, host, &mut env);
            }
            fe.poll_hud_keys(playing && !pause && !console_had_it && !map_key, &actions, script_key, host, &mut env);
        }
        Stage::Map if dialog_over_map => {
            // The GPS Yes/No dialog is over the map: it takes the input (handled above), the map stays frozen behind.
            let commands = fe.screens.update(dt, mask, &mut env);
            fe.apply(commands, host, &mut env);
        }
        Stage::Map => {
            // How the active theme dresses the map: Remastered and Custom draw the whole map themselves and the FEng
            // screen only runs underneath.
            let chrome = map.themes.world_map_chrome();
            fe.map_chrome = chrome;
            let picture = chrome.picture();
            let side = picture.side * window.height() / FENG_HEIGHT;
            let cursor = pointer.map(|point| picture.view_of(point));
            let map_input = control::input(&actions, &keys, script_key, &map.mouse, cursor, side, chrome);
            let (custom, view) = (map.themes.custom_world_map(), map.themes.world_map_view());
            let map_input = custom.take_click(map_input, pointer.filter(|_| env.custom_look()));
            control::step(fe, &mut map.overlay, map_input, dt, chrome, host, &mut env);
            match (chrome, map.overlay.open) {
                (Chrome::Drawn, true) => {
                    // Each theme reads its own cell; the one not active is never drawn, so both carry the same frame.
                    let (hints, aspect) = (control::hints(&bindings, device), window.width() / window.height());
                    let frame = map.overlay.frame(chrome);
                    let tabbed = control::with_tabs(hints.clone(), frame.session.filter, &bindings, device);
                    custom.set(FullMapSnapshot { frame: frame.clone(), hints: tabbed, aspect });
                    view.set(MapSnapshot { frame, hints, aspect });
                }
                _ => {
                    custom.clear();
                    view.clear();
                }
            }
        }
        Stage::Boot(Boot::Splash) | Stage::Menus | Stage::Paused => {
            if (actions.just_pressed(Action::MenuQuit) || press_quit)
                && fe.screens.top() == Some(super::ids::screen::MAIN_MENU)
            {
                fe.screens.post_to_top(super::ids::QUIT_BUTTON, super::ids::MOUSE_LEFT_RELEASED);
            }
            let mut phases = super::step_budget::Phases::start();
            let top = fe.screens.top().map(str::to_owned);
            // The split-screen Press Start screens seat the device that pressed Start (not while the gesture that opened them is held).
            let press = super::plugin_keys::start_press(scripted.is_some(), script_key, map.split.start_press);
            fe.screens.set_start_press(press.filter(|_| !fe.latch));
            let commands = fe.screens.update(dt, mask, &mut env);
            phases.end("screens");
            fe.apply(commands, host, &mut env);
            phases.end("commands");
            // The profile step of the boot flow is over when its last screen closed: the main menu follows.
            fe.garage_requests(host, &mut env, &mut garage);
            phases.end("garage");
            fe.poll_startup(host, &mut env);
            phases.end("startup");
            fe.end_game_frame(host, &mut env);
            phases.end("end of game");
            fe.frame_backdrop(host, env.settings.ui_style);
            fe.sync_car_loading(host);
            phases.end("backdrop");
            // A menu step that stalls the frame is worth a line in the log: it says which screen it started on and which
            // phase of the step took the time (`docs/architecture.md`, "Menu step budget").
            if let Some(warning) = phases.warning(top.as_deref()) {
                log::warn!("{warning}");
            }
        }
    }
    fe.last_mask = mask;
    fe.trace_career_state();
    // The input layer seats both players while a split-screen race or a co-op session (`input::coop_seats`) is on.
    let seats = fe.split_seats().or_else(|| {
        crate::input::coop_seats(host.scene.coop_second_device(), map.pads.iter().map(|(entity, _)| entity))
    });
    if map.split.devices() != seats {
        map.split.seat(seats);
    }
    if current != *settings {
        *settings = current;
    }
    if fe.quit {
        exit.write(AppExit::Success);
    }
    fe.changed = changed;
}

/// Draws the screens through the theme composer. Each screen with a menu slot fills that slot's cell once per frame
/// (the tree the presenter gets), and a slot another screen already took keeps its own tree. The menu slots are cleared
/// first, so a closed screen leaves no tree behind (`docs/specs/ui-themes-menus.md`, section 4).
#[allow(clippy::too_many_arguments)]
fn present(
    fe: Res<Frontend>,
    assets: Res<SharedAssets>,
    mut presenter: ResMut<Presenter>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut out: ResMut<UiOutput>,
    bindings: Res<Bindings>,
    input: Res<InputPresentation>,
    themes: Res<UiThemes>,
    time: Res<Time>,
    mut layers: Local<MenuLayers>,
) {
    let _trace = blackbox_trace::scope("Frontend: present");
    let screen = Screen { width: window.width(), height: window.height(), pixels_per_point: window.scale_factor() };
    // The presenter puts what it draws below what is already there, so the top screen goes first.
    let device = fe.script.as_ref().and_then(|s| s.device).unwrap_or(input.device);
    let frame = themes.frame();
    let lists = themes.menu_lists();
    lists.clear();
    let time_s = time.elapsed_secs();
    // A theme that recolours the FEng map draws its chrome over it. The presenter puts each call below the calls before
    // it (`movie` inserts its backdrop at the front for the same reason), so the chrome is presented FIRST to sit on top
    // of the map screen, which the loop presents after it. A screen stacked over the map (the GPS Yes/No `Dialog.fng`)
    // must stay on top, so the chrome is skipped while the map is not the top screen; the frozen map shows behind it.
    // No built-in theme recolours the map today: Remastered and Custom draw it whole (below).
    let map_on_top = fe.screens.top() == Some(super::ids::screen::WORLD_MAP);
    let chrome = themes.world_map_chrome();
    if chrome == Chrome::Recoloured && matches!(fe.stage, Stage::Map) && map_on_top {
        let legend = slot_layer(&themes, ElementId::WorldMapChrome, time_s);
        if !legend.nodes.is_empty() {
            presenter.0.present(&legend, &assets.0, screen, &mut out);
        }
    }
    // A LAN page covers the front end: it is drawn, the screens under it are composed (their cells stay current) but not
    // presented (`frontend/lan`).
    let lan_page = frame.lan().has_page();
    if lan_page {
        presenter.0.present(&slot_layer(&themes, ElementId::LanMenu, time_s), &assets.0, screen, &mut out);
    }
    let mut claimed: Vec<ElementId> = Vec::new();
    let reusable = themes.menus_are_static();
    let mut dumped = crate::parity::fe_dump::enabled().then(Vec::new);
    for Presented { tree, serial, slot, list, name } in fe.screens.presented(&bindings, device).into_iter().rev() {
        // The themed full-screen map replaces the FEng map screen, in its place in the stack (a dialog over it stays on top).
        if chrome == Chrome::Drawn && name.eq_ignore_ascii_case(super::ids::screen::WORLD_MAP) {
            presenter.0.present(&slot_layer(&themes, ElementId::WorldMapChrome, time_s), &assets.0, screen, &mut out);
            continue;
        }
        let layer = match slot {
            // The topmost screen on a slot takes it. A screen under it on the same slot is drawn as its own tree.
            Some(slot) if !claimed.contains(&slot) => {
                claimed.push(slot);
                if let Some(list) = list {
                    lists.set(slot.slot(), list);
                }
                frame.set_menu(slot.slot(), tree);
                // Under the Original theme the layer is the screen's tree, so it is composed again only for a new tree.
                layers.layer(slot, serial, reusable, || slot_layer(&themes, slot, time_s))
            }
            _ => tree,
        };
        if lan_page {
            continue;
        }
        presenter.0.present(&layer, &assets.0, screen, &mut out);
        if let Some(d) = dumped.as_mut() {
            d.insert(0, (name, layer));
        }
    }
    dumped.iter().for_each(|d| fe.screens.dump_frame(d));
    // A closed screen leaves no tree behind: the menu slots no screen took this frame are emptied (a slot that is not
    // set leaves the cell, and its generation, as it was).
    layers.keep_only(&claimed);
    for slot in ElementId::ALL.iter().filter(|slot| slot.is_menu() && !claimed.contains(slot)) {
        frame.clear_menu(slot.slot());
    }
}
