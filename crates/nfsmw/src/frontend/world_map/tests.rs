use super::camera::MAX_ZOOM;
use super::legend::VISIBLE_ROWS;
use super::*;
use crate::hud::{AUTO_SHOP, CAR_LOT, RACE_SPRINT, SAFE_HOUSE};

fn blip(style: &'static str, map: [f32; 2]) -> PlacedBlip {
    PlacedBlip { style, world: [map[0] * 1000.0, map[1] * 1000.0], map }
}

/// A safe house beside a sprint race (the race is exactly under the cursor, so a naive pick would take it), and a
/// car lot far away.
fn blips() -> Vec<PlacedBlip> {
    vec![blip(SAFE_HOUSE, [0.21, 0.2]), blip(RACE_SPRINT, [0.2, 0.2]), blip(CAR_LOT, [0.8, 0.8])]
}

fn hover(at: [f32; 2]) -> MapInput {
    MapInput { cursor: Some(at), ..Default::default() }
}

fn click(at: [f32; 2]) -> MapInput {
    MapInput { cursor: Some(at), click: true, ..Default::default() }
}

fn press_accept() -> MapInput {
    MapInput { accept: true, ..Default::default() }
}

#[test]
fn keyboard_selection_survives_a_stationary_mouse_until_it_moves() {
    let mut map = WorldMap::new();
    let icons = blips();
    let mouse = hover([0.5; 2]);
    map.frame(&mouse, &icons);
    map.frame(&MapInput { jump: 1, ..mouse }, &icons);
    map.frame(&mouse, &icons);
    assert_eq!(map.frame(&MapInput { accept: true, ..mouse }, &icons), Outcome::AskGps(0));
    map.frame(&hover([0.8; 2]), &icons);
    assert_eq!(map.attached, Some(2));
}

#[test]
fn the_map_opens_on_locations_zoomed_out() {
    let map = WorldMap::new();
    assert_eq!(map.filter, Filter::Locations);
    assert_eq!(map.camera, Camera::zoom_all());
    assert_eq!(map.attached, None);
    assert_eq!(map.cursor, None);
    assert_eq!(map.list_scroll, 0);
}

#[test]
fn the_filter_tabs_cycle_and_wrap_both_ways() {
    assert_eq!(Filter::Locations.next(), Filter::Races);
    assert_eq!(Filter::Races.next(), Filter::Pursuit);
    assert_eq!(Filter::Pursuit.next(), Filter::Locations);
    assert_eq!(Filter::Locations.previous(), Filter::Pursuit);
    assert_eq!(Filter::Races.previous(), Filter::Locations);
}

#[test]
fn each_filter_shows_only_its_own_styles() {
    assert!(Filter::Locations.contains(AUTO_SHOP));
    assert!(Filter::Locations.contains(SAFE_HOUSE));
    assert!(Filter::Locations.contains(CAR_LOT));
    assert!(!Filter::Locations.contains(RACE_SPRINT));
    assert!(Filter::Races.contains(RACE_SPRINT));
    assert!(!Filter::Races.contains(SAFE_HOUSE));
    assert!(Filter::Pursuit.contains(crate::hud::ROADBLOCK));
    assert!(!Filter::Races.contains(crate::hud::ROADBLOCK));
}

#[test]
fn the_list_is_the_blips_of_the_selected_type() {
    let mut map = WorldMap::new();
    assert_eq!(map.listed(&blips()), vec![0, 2]);
    map.frame(&MapInput { next_filter: true, ..Default::default() }, &blips());
    assert_eq!(map.listed(&blips()), vec![1]);
}

#[test]
fn zoom_all_is_the_whole_picture_and_zooming_stays_inside_it() {
    let mut camera = Camera::zoom_all();
    assert_eq!(camera.to_view([0.25, 0.75]), [0.25, 0.75]);
    camera.step(4.0);
    assert!(camera.zoom() > 1.0);
    camera.step(-100.0);
    assert_eq!(camera.zoom(), 1.0, "zooming out stops at Zoom All");
    camera.step(1000.0);
    assert_eq!(camera.zoom(), MAX_ZOOM, "zooming in stops at the maximum");
    let half = 0.5 / camera.zoom();
    assert!(camera.centre.iter().all(|c| *c >= half - 1e-6 && *c <= 1.0 - half + 1e-6));
}

#[test]
fn panning_cannot_leave_the_picture() {
    let mut camera = Camera::zoom_all();
    camera.step(3.0);
    camera.pan([-50.0, 50.0]);
    let half = 0.5 / camera.zoom();
    assert!((camera.centre[0] - half).abs() < 1e-6, "dragged to the left edge");
    assert!((camera.centre[1] - (1.0 - half)).abs() < 1e-6, "dragged to the top edge");
}

#[test]
fn hovering_a_blip_focuses_the_nearest_of_the_filter() {
    let mut map = WorldMap::new();
    map.frame(&hover([0.2, 0.2]), &blips());
    assert_eq!(map.cursor, Some([0.2, 0.2]), "the cursor follows the mouse");
    assert_eq!(map.attached, Some(0), "the race is nearer but another filter, so the safe house is focused");
}

#[test]
fn hovering_off_a_blip_on_the_picture_unfocuses() {
    let mut map = WorldMap::new();
    map.frame(&hover([0.2, 0.2]), &blips());
    assert_eq!(map.attached, Some(0));
    map.frame(&hover([0.5, 0.5]), &blips());
    assert_eq!(map.attached, None, "moving off a blip (still on the picture) unfocuses");
}

#[test]
fn clicking_a_blip_asks_for_gps() {
    let mut map = WorldMap::new();
    assert_eq!(map.frame(&click([0.2, 0.2]), &blips()), Outcome::AskGps(0), "a click on a blip asks for GPS");
    assert_eq!(map.attached, Some(0));
}

#[test]
fn nearest_picks_the_closest_within_the_radius_and_ties_go_early() {
    let points = [[0.5, 0.5], [0.52, 0.5], [0.9, 0.9]];
    assert_eq!(nearest(&points, [0.51, 0.5], PICK_RADIUS), Some(0), "tie: the earlier point");
    assert_eq!(nearest(&points, [0.53, 0.5], PICK_RADIUS), Some(1));
    assert_eq!(nearest(&points, [0.0, 0.0], PICK_RADIUS), None);
}

#[test]
fn enter_asks_for_gps_for_the_focused_blip() {
    let mut map = WorldMap::new();
    map.frame(&hover([0.2, 0.2]), &blips());
    assert_eq!(map.frame(&press_accept(), &blips()), Outcome::AskGps(0));
}

#[test]
fn right_click_asks_for_gps_too() {
    let mut map = WorldMap::new();
    map.frame(&hover([0.2, 0.2]), &blips());
    let secondary = MapInput { secondary: true, ..Default::default() };
    assert_eq!(map.frame(&secondary, &blips()), Outcome::AskGps(0));
}

#[test]
fn a_frame_with_no_cursor_keeps_the_focus() {
    let mut map = WorldMap::new();
    map.frame(&hover([0.2, 0.2]), &blips());
    map.frame(&MapInput::default(), &blips());
    assert_eq!(map.attached, Some(0), "a key frame (no cursor) keeps the focus");
    assert_eq!(map.frame(&press_accept(), &blips()), Outcome::AskGps(0));
}

#[test]
fn enter_with_nothing_focused_does_nothing() {
    let mut map = WorldMap::new();
    assert_eq!(map.frame(&press_accept(), &blips()), Outcome::Stay);
    assert_eq!(map.attached, None);
}

#[test]
fn scrolling_zooms_over_the_picture_and_scrolls_the_list_off_it() {
    let mut map = WorldMap::new();
    // Off the picture (over the legend) the wheel does not zoom.
    map.frame(&MapInput { cursor: Some([1.5, 0.5]), zoom_lines: 3.0, ..Default::default() }, &blips());
    assert_eq!(map.camera, Camera::zoom_all(), "scrolling off the picture does not zoom");
    // Over the picture it zooms.
    map.frame(&MapInput { cursor: Some([0.5, 0.5]), zoom_lines: 3.0, ..Default::default() }, &blips());
    assert!(map.camera.zoom() > 1.0, "scrolling over the picture zooms");
}

#[test]
fn scrolling_off_the_picture_moves_the_list_within_its_bounds() {
    let many: Vec<PlacedBlip> = (0..20).map(|i| blip(SAFE_HOUSE, [0.1, i as f32 / 20.0])).collect();
    let mut map = WorldMap::new();
    let off = |lines| MapInput { cursor: Some([1.5, 0.5]), zoom_lines: lines, ..Default::default() };
    map.frame(&off(-2.0), &many);
    assert_eq!(map.list_scroll, 2, "wheel down advances the list");
    map.frame(&off(1.0), &many);
    assert_eq!(map.list_scroll, 1, "wheel up goes back");
    map.frame(&off(-100.0), &many);
    assert_eq!(map.list_scroll, 20 - VISIBLE_ROWS, "the list stops at the last page");
}

#[test]
fn back_unfocuses_then_closes() {
    let mut map = WorldMap::new();
    map.frame(&hover([0.2, 0.2]), &blips());
    let back = MapInput { back: true, ..Default::default() };
    assert_eq!(map.frame(&back, &blips()), Outcome::Stay);
    assert_eq!(map.attached, None, "back unfocuses first");
    assert_eq!(map.frame(&back, &blips()), Outcome::Close, "then it closes");
}

#[test]
fn switching_the_tab_drops_the_focus_and_the_scroll() {
    let mut map = WorldMap::new();
    map.frame(&hover([0.2, 0.2]), &blips());
    map.list_scroll = 3;
    map.frame(&MapInput { next_filter: true, ..Default::default() }, &blips());
    assert_eq!(map.attached, None, "switching the tab unfocuses");
    assert_eq!(map.list_scroll, 0, "and resets the list scroll");
}

#[test]
fn zoom_all_puts_the_camera_back() {
    let mut map = WorldMap::new();
    map.frame(&MapInput { cursor: Some([0.5, 0.5]), zoom_lines: 3.0, ..Default::default() }, &blips());
    assert!(map.camera.zoom() > 1.0);
    map.frame(&MapInput { zoom_all: true, ..Default::default() }, &blips());
    assert_eq!(map.camera, Camera::zoom_all());
}

#[test]
fn the_distance_is_straight_line_metres() {
    let blip = PlacedBlip { style: CAR_LOT, world: [300.0, 400.0], map: [0.0, 0.0] };
    assert!((distance_metres([0.0, 0.0], &blip) - 500.0).abs() < 1e-3);
}

#[test]
fn every_map_icon_file_is_a_texture_of_the_install() {
    let Some(root) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let dir = game_install::GameDir::open(std::path::PathBuf::from(root)).unwrap();
    let assets = crate::ui::UiAssets::load(&dir).unwrap();
    for file in control::MAP_ICON_FILES {
        let key = blackbox_feng::resource_handle(file);
        assert!(assets.texture(key).is_some(), "{file} is not a texture of the install");
    }
}

#[test]
fn a_click_away_from_the_blips_asks_for_gps_there_only_in_a_joined_world() {
    let mut map = WorldMap::new();
    assert_eq!(map.frame(&click([0.5, 0.5]), &blips()), Outcome::Stay, "Rockport alone: nothing");
    map.free_pick = true;
    assert_eq!(map.frame(&click([0.5, 0.5]), &blips()), Outcome::AskGpsAt([0.5, 0.5]));
    assert_eq!(map.frame(&click([0.2, 0.2]), &blips()), Outcome::AskGps(0), "a blip still wins");
    assert_eq!(map.frame(&hover([0.5, 0.5]), &blips()), Outcome::Stay);
}

fn controller() -> MapInput {
    MapInput { pad_delta: Some([0.0; 2]), ..Default::default() }
}

#[test]
fn a_stationary_mouse_cannot_trap_back_on_an_icon() {
    let mut map = WorldMap::new();
    let pointer = hover([0.21, 0.2]);
    let back = MapInput { back: true, ..pointer };
    map.frame(&pointer, &blips());
    assert_eq!(map.frame(&back, &blips()), Outcome::Stay);
    map.frame(&pointer, &blips());
    assert_eq!(map.frame(&back, &blips()), Outcome::Close);
}

#[test]
fn held_stick_is_frame_rate_independent_and_can_leave_a_snap() {
    for hz in [30, 60, 120] {
        let mut map = WorldMap::new();
        let places = [blip(SAFE_HOUSE, [0.5; 2])];
        map.frame(&controller(), &places);
        assert_eq!(map.attached, Some(0));
        let input = MapInput {
            pad_delta: Some(pad::travel([1.0, 0.0], 1.0 / hz as f32)),
            cursor: Some([0.5; 2]),
            ..controller()
        };
        for _ in 0..hz / 2 {
            map.frame(&input, &places);
        }
        assert!(map.attached.is_none());
        assert!((map.cursor.unwrap()[0] - 0.925).abs() < 1e-4);
    }
    assert_eq!(pad::travel([0.09, 0.11], 0.1), [0.0; 2]);
    assert!(pad::travel([0.6, 0.0], 0.1)[0] < 0.03);
}

#[test]
fn dpad_wraps_through_overlapping_icons_and_zoom_keeps_the_destination() {
    let mut map = WorldMap::new();
    let mut places = blips();
    places.push(places[2]);
    let step = MapInput { jump: -1, ..controller() };
    map.frame(&step, &places);
    assert_eq!(map.attached, Some(3));
    map.frame(&controller(), &places);
    assert_eq!(map.attached, Some(3));
    map.frame(&step, &places);
    assert_eq!(map.attached, Some(2));
    map.frame(&step, &places);
    assert_eq!(map.attached, Some(0));
    map.frame(&MapInput { zoom_lines: 1.0, ..controller() }, &places);
    assert_eq!(map.camera.zoom(), 2.0);
    assert_eq!(map.frame(&MapInput { accept: true, ..controller() }, &places), Outcome::AskGps(0));
    assert_eq!(map.frame(&MapInput { clear: true, ..controller() }, &places), Outcome::AskClear);
    assert_eq!(map.frame(&MapInput { back: true, ..controller() }, &places), Outcome::Close);
}

#[test]
fn a_joined_world_pans_across_the_edge_and_accepts_a_free_destination() {
    let mut map = WorldMap::new();
    map.camera = Camera::home(camera::Home { scale: 2.0, centre: [0.25, 0.5] });
    map.free_pick = true;
    for _ in 0..14 {
        map.frame(&MapInput { pad_delta: Some([0.08, 0.0]), ..controller() }, &[]);
    }
    let at = map.camera.to_picture(map.cursor.unwrap());
    assert!(at[0] > 0.8 && at[0] <= 1.0);
    assert_eq!(map.frame(&MapInput { accept: true, ..controller() }, &[]), Outcome::AskGpsAt(at));
}

#[test]
fn physical_pad_inputs_do_not_share_the_viewer_zoom_or_menu_stick() {
    use crate::input::{ActionState, Bindings, InputDevice, Snapshot};
    use bevy_input::gamepad::{GamepadAxis, GamepadButton};
    let mut state = ActionState::default();
    let mut snapshot = Snapshot { dt: 1.0 / 60.0, ..Default::default() };
    let mut sample = |snapshot: &Snapshot| {
        state.update(&Bindings::default(), snapshot, false);
        let c = control::Controls { key: None, script: None, device: InputDevice::Xbox, dt: snapshot.dt };
        control::input(&state, &Default::default(), c, &Default::default(), None, 340.0, Chrome::Original)
    };
    snapshot.pad_axes.insert(GamepadAxis::LeftStickX, -0.8);
    let held = sample(&snapshot);
    assert!(held.pad_delta.unwrap()[0] < 0.0 && !held.previous_filter);
    snapshot.pad_axes.insert(GamepadAxis::RightStickY, 1.0);
    let right_stick = sample(&snapshot);
    assert!(right_stick.pad_delta.unwrap()[1] < 0.0 && right_stick.jump == 0);
    snapshot.pad_buttons.insert(GamepadButton::DPadLeft);
    let left = sample(&snapshot);
    assert!(left.previous_filter && !left.back);
    assert!(!sample(&snapshot).previous_filter);
    snapshot.pad_buttons.insert(GamepadButton::DPadDown);
    let down = sample(&snapshot);
    assert_eq!((down.jump, down.zoom_lines), (1, 0.0));
    snapshot.pad_buttons.insert(GamepadButton::West);
    let x = sample(&snapshot);
    assert!(x.visibility && !x.clear);
    snapshot.pad_buttons.insert(GamepadButton::Select);
    let view = sample(&snapshot);
    assert!(view.clear && !view.visibility);
    snapshot.pad_buttons.insert(GamepadButton::RightTrigger2);
    assert_eq!(sample(&snapshot).zoom_lines, 1.0);
    assert_eq!(sample(&snapshot).zoom_lines, 0.0);
}

#[test]
fn map_pad_hints_use_glyphs_and_only_offer_clear_with_a_route() {
    use crate::input::{Action, Bindings, InputDevice};
    use crate::ui::prompts::Prompt;
    for themed in [true, false] {
        for active in [true, false] {
            let hints = control::map_hints(&Bindings::default(), InputDevice::Xbox, active, true, themed, None);
            assert!(hints.iter().flat_map(|h| &h.0).all(|key| matches!(key, Prompt::Icon(_))));
            assert!(hints.iter().any(|h| h.2 == Some(Action::MenuButton2)));
            assert_eq!(hints.iter().any(|h| h.2 == Some(Action::MenuQuit)), active);
        }
    }
}

#[test]
fn visibility_editor_toggles_icons_without_requesting_a_route_or_trapping_back() {
    let places = blips();
    let mut map = WorldMap::new();
    let x = MapInput { visibility: true, ..controller() };
    let down = MapInput { jump: 1, ..controller() };
    let accept = MapInput { accept: true, ..controller() };
    let back = MapInput { back: true, ..controller() };
    assert_eq!(map.frame(&x, &places), Outcome::Stay);
    map.frame(&down, &places);
    assert_eq!(map.editing_style(), Some((SAFE_HOUSE, false)));
    assert_eq!(map.frame(&accept, &places), Outcome::Stay);
    assert_eq!(map.editing_style(), Some((SAFE_HOUSE, true)));
    assert_eq!(map.listed(&places), [2]);
    assert_eq!(map.frame(&back, &places), Outcome::Stay);
    map.frame(&down, &places);
    assert_eq!(map.attached, Some(2));
    assert_eq!(map.frame(&back, &places), Outcome::Close);
}
