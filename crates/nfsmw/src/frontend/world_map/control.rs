//! The map's inputs and the open and close flow: what the keys, the mouse and the wheel ask for this frame, and the
//! frontend stage the map runs in (the world is paused behind it, as behind the pause menu). The map's screen is
//! `WorldMapMain.fng` (`screen/`), opened as a screen over the frozen world.

use bevy_input::ButtonInput;
use bevy_input::keyboard::KeyCode;
use bevy_input::mouse::MouseButton;
use nfsmw_career::regions::MapVariant;

use super::screen::WorldMapLogic;
use super::{Chrome, Filter, MapInput, Outcome};
use crate::app::Host;
use crate::frontend::confirm::{Confirm, ConfirmLogic, Look};
use crate::frontend::flow::{Frontend, Stage};
use crate::frontend::ids::screen::DIALOG;
use crate::frontend::logic::{Command, Env};
use crate::frontend::world_map::overlay::WorldMapOverlay;
use crate::hud::{
    AUTO_SHOP, AUTO_SHOP_TINT, CAR_LOT, CAR_LOT_TINT, RACE_CIRCUIT, RACE_DRAG, RACE_KNOCKOUT, RACE_RIVAL,
    RACE_SPEEDTRAP, RACE_SPRINT, RACE_TOLLBOOTH, ROADBLOCK, SAFE_HOUSE, SAFE_HOUSE_TINT, SPEED_CAMERA,
};
use crate::i18n::{Args, t};
use crate::input::{Action, ActionState, Bindings, InputDevice};
use crate::ui::Text;
use crate::ui::prompts::{self, Prompt};
use crate::ui::theme::{MenuHint, Tabs};

pub struct Controls {
    pub key: Option<KeyCode>,
    pub script: Option<u32>,
    pub device: InputDevice,
    pub dt: f32,
}

/// This frame's map input. `cursor` is the cursor in view units (see [`super::layout::Picture::view_of`]), `side` the
/// picture's size in points (a drag of that many points pans a full view). `script_key` is a key a scripted run pressed
/// this frame (`--ui-script "key L"`), which counts as that key being pressed.
pub fn input(
    actions: &ActionState,
    keys: &ButtonInput<KeyCode>,
    controls: Controls,
    mouse: &ButtonInput<MouseButton>,
    cursor: Option<[f32; 2]>,
    side: f32,
    chrome: Chrome,
) -> MapInput {
    use blackbox_feng::runtime::pad;
    let pressed = |key: KeyCode| keys.just_pressed(key) || controls.key == Some(key);
    let button = |action, bit| controls.script.map_or_else(|| actions.just_pressed(action), |bits| bits & bit != 0);
    let [left, right, up, down] = controls
        .script
        .map_or(actions.map_edges, |bits| [pad::LEFT, pad::RIGHT, pad::UP, pad::DOWN].map(|bit| bits & bit != 0));
    let zoom = i8::from(button(Action::MenuTriggerRight, pad::RTRIGGER))
        - i8::from(button(Action::MenuTriggerLeft, pad::LTRIGGER));
    let gamepad = controls.device == InputDevice::Xbox;
    // A drag moves the picture with the pointer, so the view moves the other way.
    let drag = [-actions.value(Action::OrbitX) / side, -actions.value(Action::OrbitY) / side];
    MapInput {
        cursor,
        drag,
        zoom_lines: actions.menu_scroll() + f32::from(zoom),
        pad_delta: gamepad.then(|| super::pad::travel(actions.map_stick, controls.dt)),
        jump: i8::from(down) - i8::from(up),
        visibility: button(Action::MenuButton2, pad::BUTTON0 << 4),
        clear: actions.just_pressed(Action::MenuQuit) || controls.key == Some(KeyCode::KeyQ),
        zoom_all: pressed(KeyCode::KeyZ),
        toggle_legend: pressed(KeyCode::KeyL) || button(Action::MenuButton1, pad::BUTTON0 << 5),
        full_screen: chrome == Chrome::Drawn,
        next_filter: right,
        previous_filter: left,
        filter: None,
        // A left click focuses the blip under the cursor (or unfocuses); Enter opens the GPS prompt on the focused blip.
        click: actions.just_pressed(Action::Click),
        accept: button(Action::MenuAccept, pad::ACCEPT),
        secondary: mouse.just_pressed(MouseButton::Right),
        back: button(Action::MenuBack, pad::BACK)
            || (!gamepad && actions.just_pressed(Action::Map))
            || controls.key == Some(KeyCode::KeyM),
    }
}

/// The game's "Filter" (`OL_FILTER`), the hint of the tab keys.
const FILTER: u32 = 0x4B61_40BF;

/// The package and full-screen maps use the same physical bindings.
pub(in crate::frontend) fn map_hints(
    bindings: &Bindings,
    device: InputDevice,
    route: bool,
    target: bool,
    themed: bool,
    editor: Option<(&'static str, bool)>,
) -> Vec<crate::frontend::prompts::Hint> {
    use crate::frontend::prompts::HintLabel as L;
    use crate::ui::input_icons::Glyph;
    let key = |action| vec![prompts::for_action(bindings, action, device)];
    let pair = |a, b| prompts::pair(bindings, a, b, device);
    let mut hints = vec![(key(Action::MenuBack), L::Back, Some(Action::MenuBack))];
    if let Some((style, hidden)) = editor {
        hints.push((pair(Action::MenuUp, Action::MenuDown), L::MapIcon, None));
        hints.push((key(Action::MenuAccept), L::Visibility(style, hidden), Some(Action::MenuAccept)));
        return hints;
    }
    if themed {
        let legend = match device {
            InputDevice::Keyboard => vec![Prompt::Key("L".into())],
            InputDevice::Xbox => key(Action::MenuButton1),
        };
        hints.push((legend, L::Legend, None));
    }
    hints.push((pair(Action::MenuLeft, Action::MenuRight), L::Game(FILTER), None));
    if device == InputDevice::Xbox {
        hints.push((vec![Prompt::Icon(Glyph::Rs)], L::Move, None));
        hints.push((pair(Action::MenuTriggerLeft, Action::MenuTriggerRight), L::Zoom, None));
    }
    hints.push((pair(Action::MenuUp, Action::MenuDown), L::MapIcon, None));
    hints.push((key(Action::MenuButton2), L::Icons, Some(Action::MenuButton2)));
    if target {
        hints.push((key(Action::MenuAccept), L::MapGps, Some(Action::MenuAccept)));
    }
    if route {
        hints.push((key(Action::MenuQuit), L::MapClear, Some(Action::MenuQuit)));
    }
    hints
}

pub fn hints(bindings: &Bindings, device: InputDevice, overlay: &WorldMapOverlay) -> Vec<MenuHint> {
    let target = overlay.session.attached.is_some() || overlay.session.free_pick;
    map_hints(bindings, device, overlay.route.is_some(), target, true, overlay.session.editing_style())
        .into_iter()
        .map(|(keys, label, action)| MenuHint { keys, label: label.text(), action, ..MenuHint::default() })
        .collect()
}

/// Where the filter's keys are among [`hints`].
const FILTER_HINT: usize = 2;

/// `hints` with the filter's tabs between their keys in place of its pair at the foot, which is the third of [`hints`].
pub fn with_tabs(mut hints: Vec<MenuHint>, open: Filter, bindings: &Bindings, device: InputDevice) -> Vec<MenuHint> {
    if hints.len() > FILTER_HINT {
        hints.remove(FILTER_HINT);
    }
    let names = Filter::ALL.iter().map(|filter| filter.label()).collect();
    let tabs = Tabs { names, open: Filter::ALL.iter().position(|f| *f == open).unwrap_or(0), stops: false };
    let key = |action| (prompts::for_action(bindings, action, device), action);
    hints.extend(tabs.hints([key(Action::MenuLeft), key(Action::MenuRight)]));
    hints
}

/// Every icon file [`icon_name`] can return, so the themed legend can register them as textures up front.
pub const MAP_ICON_FILES: [&str; 10] = [
    "Minimap_Icon_Car.tga",
    "Minimap_Icon_Chop_Shop.tga",
    "Minimap_Icon_Car_Lot.tga",
    "Minimap_Icon_Safe_House.tga",
    "Minimap_Icon_Speedtrap.tga",
    "Minimap_Icon_Circuit.tga",
    "Minimap_Icon_Event.tga",
    "Minimap_Icon_Event_Rival.tga",
    HELICOPTER_ICON,
    CHECKPOINT_ICON,
];

/// The police helicopter's icon, as the HUD package draws it.
pub const HELICOPTER_ICON: &str = "Helicopter_Minimap_Icon.tga";
/// The race's next checkpoint: the HUD's own `MMICON_CHECKPOINT` is the first icon after the player's arrow in
/// `HUD_SingleRace.fng` and uses `Minimap_Icon_Circuit.tga` **[inferred]**.
pub const CHECKPOINT_ICON: &str = "Minimap_Icon_Circuit.tga";

/// The icon file of a blip style, from the map's own legend (the first screenshot's Shop, Safe House and Car Lot
/// icons are the package's `Minimap_Icon_*` textures).
pub fn icon_name(style: &str) -> &'static str {
    match style {
        AUTO_SHOP => "Minimap_Icon_Chop_Shop.tga",
        CAR_LOT => "Minimap_Icon_Car_Lot.tga",
        SAFE_HOUSE => "Minimap_Icon_Safe_House.tga",
        RACE_RIVAL => "Minimap_Icon_Event_Rival.tga",
        SPEED_CAMERA => "Minimap_Icon_Speedtrap.tga",
        _ => "Minimap_Icon_Event.tga",
    }
}

/// The tint of a blip style: the HUD's own colours for the interiors (`hud/blip_styles.rs`), none for the races.
pub fn tint_of(style: &str) -> Option<[u8; 3]> {
    let rgba = match style {
        AUTO_SHOP => AUTO_SHOP_TINT,
        CAR_LOT => CAR_LOT_TINT,
        SAFE_HOUSE => SAFE_HOUSE_TINT,
        _ => return None,
    };
    Some([rgba[0], rgba[1], rgba[2]])
}

/// The icon colour of a blip style as the themed legend draws it: the HUD interior tints, and amber for the races.
pub fn blip_rgba(style: &str) -> [u8; 4] {
    // The roadblock's icon is tinted `0xffffed00` by the original's icon builder (`docs/specs/hud-minimap.md` section 7).
    if style == ROADBLOCK {
        return [0xff, 0xed, 0x00, 0xff];
    }
    match tint_of(style) {
        Some([r, g, b]) => [r, g, b, 255],
        None => [255, 196, 64, 255],
    }
}

/// The name of a blip style as the list shows it.
pub fn style_name(style: &str) -> String {
    let id = match style {
        AUTO_SHOP => "map-style-auto-shop",
        CAR_LOT => "map-style-car-lot",
        SAFE_HOUSE => "map-style-safe-house",
        SPEED_CAMERA => return crate::i18n::game_or_error(0xcf51_ce4c),
        RACE_RIVAL => return crate::i18n::game_or_error(0xc9f9_ef7b),
        RACE_SPRINT => "map-style-sprint",
        RACE_DRAG => "map-style-drag",
        RACE_CIRCUIT => "map-style-circuit",
        RACE_KNOCKOUT => "map-style-knockout",
        RACE_TOLLBOOTH => "map-style-tollbooth",
        RACE_SPEEDTRAP => "map-style-speed-trap",
        ROADBLOCK => "map-style-roadblock",
        _ => "map-style-blip",
    };
    crate::i18n::text(id, &Args::new())
}

/// A distance in metres as the card and the list show it.
pub fn format_metres(metres: f32) -> String {
    match metres {
        m if m < 1000.0 => t!("map-distance-metres", m = format!("{m:.0}")),
        m => t!("map-distance-km", km = format!("{:.1}", m / 1000.0)),
    }
}

/// Opens the map over the frozen world. The blips and the player are read before the world freezes (a paused scene
/// reports no blips), and stay as they were while it is paused.
pub fn open(fe: &mut Frontend, overlay: &mut WorldMapOverlay, host: &mut Host, env: &mut Env) {
    overlay.from_pause = fe.stage == Stage::Paused;
    let hud = host.scene.world_map_state();
    let (blips, player, second, event) = match &hud {
        Some(hud) => (hud.blips.clone(), hud.minimap, hud.second_player, hud.map_source.event().map(str::to_owned)),
        None => (Vec::new(), None, None, None),
    };
    let calibration = match nfsmw_data::minimap::open_city_calibration(&fe.dir) {
        Ok(calibration) => Some(calibration),
        Err(e) => {
            log::warn!("world map: no city calibration, so no blips: {e:#}");
            None
        }
    };
    overlay.open(calibration);
    // The career stage picks the map; outside career mode (no career handle) it is the full map.
    let variant = fe.career.with(|c| MapVariant::of_stage(c.stage())).unwrap_or(MapVariant::Full);
    // A race of Palmont is on none of the game's pictures: it is on the map of both cities, with its route drawn.
    let racing = event.is_some();
    let event = event.filter(|event| !crate::palmont::is_ours(event));
    if event.is_none() {
        super::joined::open(overlay, variant, racing, player.map(|at| at.position));
        overlay.race_route = hud.as_ref().and_then(|hud| hud.race_route.clone());
    }
    // A theme that draws the map itself (Custom) draws the roads and the GPS route too: the scene's handle to the roads
    // (a reference count, not a copy) and the route, taken with the blips before the world freezes.
    overlay.roads = hud.as_ref().and_then(|hud| hud.map_roads.clone());
    overlay.route = hud.and_then(|hud| hud.route);
    overlay.refresh(&blips, player.as_ref(), second.as_ref());
    let helicopters = overlay.live.iter().filter(|blip| blip.style == crate::hud::HELICOPTER).count();
    log::info!(
        "world map open: {} blips, {} moving ({helicopters} helicopter)",
        overlay.blips.len(),
        overlay.live.len()
    );
    // In a race the picture is the race's own, with its route in white.
    if let Some(event) = event {
        overlay.show_event(&fe.dir, &event);
    }
    overlay.texture = variant.world_map_texture();
    fe.open_map(
        Box::new(WorldMapLogic {
            variant,
            last_attached: None,
            editor: None,
            route: overlay.route.is_some(),
            free_pick: overlay.session.free_pick,
        }),
        host,
        env,
    );
}

/// One frame of the open map: the input goes to the session, and its outcome closes the map, sets the GPS, or draws
/// the map's screen with the session's new state.
pub fn step(
    fe: &mut Frontend,
    overlay: &mut WorldMapOverlay,
    input: MapInput,
    dt: f32,
    chrome: Chrome,
    host: &mut Host,
    env: &mut Env,
) {
    overlay.tick(dt);
    overlay.poll_pictures(fe.screens.assets());
    let outcome = overlay.session.frame(&input, &overlay.blips);
    match outcome {
        Outcome::Stay => draw(fe, overlay, dt, chrome, host, env),
        Outcome::Close => {
            let from_pause = overlay.from_pause;
            close(fe, overlay);
            if from_pause {
                fe.pause(host, env);
            }
        }
        Outcome::AskClear if overlay.route.is_some() => {
            let confirm =
                Confirm::new(Text::Game(blackbox_text::label_hash("WM_DLG_DEACTIVATE_GPS")), Command::ClearWaypoint)
                    .looking(Look::Selection);
            show_confirm(fe, overlay, confirm, dt, chrome, host, env)
        }
        Outcome::AskClear => draw(fe, overlay, dt, chrome, host, env),
        Outcome::AskGps(index) => {
            let target = overlay.blips.get(index).map(|blip| blip.world);
            ask_gps(fe, overlay, target, dt, chrome, host, env)
        }
        Outcome::AskGpsAt(map) => ask_gps(fe, overlay, super::joined::place(overlay, map), dt, chrome, host, env),
    }
}

/// Opens the game's own `Dialog.fng` Yes/No confirm over the map. Yes sets the route to the focused blip, then closes
/// the map and goes on driving; No pops the dialog and the map continues with the blip still focused. `target` is the
/// focused blip's place, or the place clicked in a joined world.
fn ask_gps(
    fe: &mut Frontend,
    overlay: &WorldMapOverlay,
    target: Option<[f32; 2]>,
    dt: f32,
    chrome: Chrome,
    host: &mut Host,
    env: &mut Env,
) {
    let Some(target) = target else {
        return draw(fe, overlay, dt, chrome, host, env);
    };
    let question = Text::Game(blackbox_text::label_hash("WM_DLG_ACTIVATE_GPS"));
    let confirm = Confirm::new(question, Command::SetWaypoint(target)).looking(Look::Selection);
    show_confirm(fe, overlay, confirm, dt, chrome, host, env)
}

fn show_confirm(
    fe: &mut Frontend,
    overlay: &WorldMapOverlay,
    confirm: Confirm,
    dt: f32,
    chrome: Chrome,
    host: &mut Host,
    env: &mut Env,
) {
    fe.latch = true;
    let commands = fe.screens.open_with(DIALOG, Box::new(ConfirmLogic::new(confirm)), false, env);
    fe.apply(commands, host, env);
    draw(fe, overlay, dt, chrome, host, env);
}

/// Gives the map's screen this frame's state and runs the screens one step (the package's animations and the logic
/// that writes the state into its objects).
fn draw(fe: &mut Frontend, overlay: &WorldMapOverlay, dt: f32, chrome: Chrome, host: &mut Host, env: &mut Env) {
    if !matches!(fe.stage, Stage::Map) {
        return;
    }
    fe.screens.set_world_map(Some(overlay.frame(chrome)));
    let commands = fe.screens.update(dt, 0, env);
    fe.apply(commands, host, env);
}

fn close(fe: &mut Frontend, overlay: &mut WorldMapOverlay) {
    log::info!("world map closed");
    overlay.close(fe.screens.assets());
    fe.screens.set_world_map(None);
    fe.resume();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_has_a_map_icon_file() {
        for style in [
            AUTO_SHOP,
            CAR_LOT,
            SAFE_HOUSE,
            RACE_SPRINT,
            RACE_SPEEDTRAP,
            RACE_CIRCUIT,
            RACE_DRAG,
            RACE_RIVAL,
            SPEED_CAMERA,
        ] {
            assert!(MAP_ICON_FILES.contains(&icon_name(style)));
            assert!(icon_name(style).starts_with("Minimap_Icon_") && icon_name(style).ends_with(".tga"), "{style}");
        }
    }

    #[test]
    fn the_interiors_keep_the_hud_tints_and_the_races_have_none() {
        assert_eq!(tint_of(AUTO_SHOP), Some([0xff, 0xed, 0x00]));
        assert_eq!(tint_of(CAR_LOT), Some([0x00, 0x00, 0xff]));
        assert_eq!(tint_of(SAFE_HOUSE), Some([0x00, 0xff, 0x00]));
        assert_eq!(tint_of(RACE_SPRINT), None);
    }

    #[test]
    fn distances_read_in_metres_then_kilometres() {
        assert_eq!(format_metres(42.4), "42 m");
        assert_eq!(format_metres(1500.0), "1.5 km");
    }
}
