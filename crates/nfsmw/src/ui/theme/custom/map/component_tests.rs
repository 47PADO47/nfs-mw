//! Tests for the map component on synthetic feeds: what each mode builds, that the roads are clipped to the field,
//! that the cached roads are not queried again every frame, and the turn.

use std::sync::Arc;

use blackbox_feng::fe_hash_upper;
use blackbox_minimap::{Calibration, Orientation};
use blackbox_ui::{Component, DrawList, LayoutCx, NodeKind, Rect, Skin, UiNode, UiTree};
use glam::{Mat4, Vec3};

use super::CustomMap;
use crate::hud::{
    HudState, MapFace, MapPicture, MapPosition, MapRoad, MapRoads, MapRoadsHandle, MapSource, NavRoute, PoliceIntel,
    RaceRoute, RaceRouteHandle, RoadClass, next_turn,
};
use crate::settings::hud::{HudSettings, MapMode};
use crate::ui::present::Screen;
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::feed::{CustomFeed, CustomFeedCell};
use crate::ui::theme::custom::tokens::{CustomLook, skin};
use crate::ui::theme::original::{FengSource, FrameCell};

const SCREEN: Screen = Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 };

fn token_skin() -> Skin {
    skin(CustomLook::default(), [255, 200, 80, 255])
}

fn car() -> MapPosition {
    MapPosition { position: [0.0, 0.0], heading: [1.0, 0.0], orientation: Orientation::North }
}

fn roads(points: Vec<Vec<[f32; 2]>>) -> MapRoadsHandle {
    let roads = points.into_iter().map(|points| MapRoad { class: RoadClass::Side, points }).collect();
    MapRoadsHandle::new(MapRoads::from_roads(roads))
}

fn feed(hud: HudState, mode: MapMode) -> CustomFeed {
    CustomFeed {
        hud: Arc::new(hud),
        settings: HudSettings { map_mode: mode, ..HudSettings::default() },
        screen: SCREEN,
        ..CustomFeed::default()
    }
}

/// The nodes the map builds for `feed` in `cell`, whose map memory carries over from the frames before.
fn built(cell: &CustomFeedCell, feed: CustomFeed) -> Vec<UiNode> {
    cell.set(feed);
    let skin = token_skin();
    let mut map = CustomMap::new(cell.clone());
    map.layout(&LayoutCx::new(&skin, 0.0), Rect::SCREEN);
    let mut out = DrawList::new();
    map.build(&mut out);
    out.iter().cloned().collect()
}

fn on_map(roads: Option<MapRoadsHandle>) -> HudState {
    HudState { map_car: Some(car()), map_roads: roads, ..HudState::default() }
}

#[test]
fn off_draws_nothing_and_centered_draws_at_least_the_arrow() {
    assert!(built(&CustomFeedCell::new(), feed(on_map(None), MapMode::Off)).is_empty());
    let arrow = built(&CustomFeedCell::new(), feed(on_map(None), MapMode::Centered));
    assert!(!arrow.is_empty(), "the player's arrow");
    let hidden = HudState { visible: false, ..on_map(None) };
    assert!(built(&CustomFeedCell::new(), feed(hidden, MapMode::Centered)).is_empty());
    let nowhere = HudState { map_car: None, ..on_map(None) };
    assert!(built(&CustomFeedCell::new(), feed(nowhere, MapMode::Centered)).is_empty(), "no car, no overlay");
}

#[test]
fn roads_are_clipped_to_the_field() {
    // The Centered field is as wide as its base radius: at zoom 1 a road 900 m to the east is outside it.
    let beside = vec![vec![[900.0, -20.0], [900.0, 20.0]]];
    let through = vec![vec![[-100.0, 0.0], [100.0, 0.0]]];
    let bare = built(&CustomFeedCell::new(), feed(on_map(None), MapMode::Centered)).len();
    let outside = built(&CustomFeedCell::new(), feed(on_map(Some(roads(beside))), MapMode::Centered)).len();
    assert_eq!(outside, bare, "a road past the field's side draws nothing");
    let crossed = built(&CustomFeedCell::new(), feed(on_map(Some(roads(through))), MapMode::Centered)).len();
    assert!(crossed > bare, "a road through the middle draws");
}

#[test]
fn the_roads_far_away_are_not_drawn() {
    let far = vec![vec![[5000.0, 0.0], [5100.0, 0.0]]];
    let bare = built(&CustomFeedCell::new(), feed(on_map(None), MapMode::Centered)).len();
    assert_eq!(built(&CustomFeedCell::new(), feed(on_map(Some(roads(far))), MapMode::Centered)).len(), bare);
}

/// How far the on-screen map can show at zoom 1: half its diagonal, metres.
const REACH_M: f32 = 975.0;

#[test]
fn a_still_car_keeps_its_cached_roads() {
    let cell = CustomFeedCell::new();
    let network = roads(vec![vec![[-100.0, 0.0], [100.0, 0.0]]]);
    built(&cell, feed(on_map(Some(network.clone())), MapMode::Centered));
    // The car moves a little each frame: the set is not queried again (`refresh` says so), and the roads still draw.
    for step in 1..5 {
        let moved = MapPosition { position: [step as f32 * 5.0, 0.0], ..car() };
        let hud = HudState { map_car: Some(moved), ..on_map(Some(network.clone())) };
        assert!(!built(&cell, feed(hud, MapMode::Centered)).is_empty());
        let queried =
            cell.map_memory().with(|memory| memory.local.refresh(&network, [step as f32 * 5.0, 0.0], REACH_M));
        assert!(!queried, "frame {step} reused the cached set");
    }
}

#[test]
fn the_turn_is_told_only_with_a_route() {
    let texts = |nodes: &[UiNode]| nodes.iter().filter_map(|node| node.text.clone()).collect::<Vec<_>>();
    let path = vec![[0.0, 0.0], [347.0, 0.0], [347.0, 100.0]];
    let route = NavRoute { next_turn: next_turn(&path, &[1], [0.0, 0.0]), target: [347.0, 100.0], path };
    let hud = HudState { route: Some(route), ..on_map(None) };
    for mode in [MapMode::Compact, MapMode::Centered] {
        let bare = built(&CustomFeedCell::new(), feed(on_map(None), mode));
        assert!(!bare.is_empty() && texts(&bare).is_empty(), "no route, no words: only the map and the arrow");
        let quiet = texts(&built(&CustomFeedCell::new(), feed(hud.clone(), mode)));
        assert!(quiet.is_empty(), "the original tells no turn: {quiet:?}");
        let mut asked = feed(hud.clone(), mode);
        asked.settings.free_roam_extras = true;
        let told = texts(&built(&CustomFeedCell::new(), asked));
        assert!(told.iter().any(|text| text.eq_ignore_ascii_case("350 m")), "{mode:?}: {told:?}");
    }
}

#[test]
fn the_race_route_is_drawn_on_every_overlay() {
    let samples = vec![([-100.0, 0.0], 0.0), ([100.0, 0.0], 200.0), ([100.0, 100.0], 300.0)];
    let lap = RaceRouteHandle::new(RaceRoute::from_samples(samples, 300.0, 300.0, true).unwrap());
    let racing = HudState { race_route: Some(lap), ..on_map(None) };
    let bare = built(&CustomFeedCell::new(), feed(on_map(None), MapMode::Centered)).len();
    assert!(built(&CustomFeedCell::new(), feed(racing.clone(), MapMode::Centered)).len() > bare);
    assert!(built(&CustomFeedCell::new(), feed(racing.clone(), MapMode::Expanded)).len() > bare);
    let compact_bare = built(&CustomFeedCell::new(), feed(on_map(None), MapMode::Compact)).len();
    assert!(built(&CustomFeedCell::new(), feed(racing, MapMode::Compact)).len() > compact_bare);
}

fn picture() -> Arc<MapPicture> {
    Arc::new(MapPicture::new("MINI_MAP", Calibration { origin: [-3000.0, -3000.0], width: 6400.0 }))
}

/// How many nodes draw one of the picture's 64 tiles.
fn tile_nodes(nodes: &[UiNode]) -> usize {
    let tiles: Vec<u32> = (0..64).map(|n| fe_hash_upper(&format!("MINI_MAP_CHOP{n}"))).collect();
    let is_tile = |node: &&UiNode| matches!(node.kind, NodeKind::Image { texture, .. } if tiles.contains(&texture));
    nodes.iter().filter(is_tile).count()
}

#[test]
fn the_games_picture_is_drawn_from_its_tiles_in_place_of_the_roads() {
    let through = vec![vec![[-100.0, 0.0], [100.0, 0.0]]];
    let both = HudState { map_picture: Some(picture()), ..on_map(Some(roads(through))) };
    let pictured = HudState { map_picture: Some(picture()), ..on_map(None) };
    for mode in [MapMode::Centered, MapMode::Compact] {
        let nodes = built(&CustomFeedCell::new(), feed(pictured.clone(), mode));
        assert!(tile_nodes(&nodes) > 0, "the tiles under the car draw");
        let with_roads = built(&CustomFeedCell::new(), feed(both.clone(), mode));
        assert_eq!(with_roads.len(), nodes.len(), "and the road lines do not");
    }
    let hidden = HudState { map_picture: Some(picture()), ..on_map(None) };
    assert_eq!(tile_nodes(&built(&CustomFeedCell::new(), feed(hidden, MapMode::Off))), 0, "off draws nothing");
}

#[test]
fn a_picture_the_car_is_off_draws_no_tiles() {
    let far = MapPosition { position: [90_000.0, 90_000.0], ..car() };
    let hud = HudState { map_car: Some(far), map_picture: Some(picture()), ..HudState::default() };
    assert_eq!(tile_nodes(&built(&CustomFeedCell::new(), feed(hud, MapMode::Centered))), 0);
}

fn icon_node(name: &str, texture: u32) -> UiNode {
    UiNode {
        name_hash: fe_hash_upper(name),
        kind: NodeKind::Image {
            texture,
            uv: [0.0, 0.0, 1.0, 1.0],
            mask: None,
            mask_rotation: [0.5, 0.5, 0.0],
            mask_uv: [0.0, 0.0, 1.0, 1.0],
        },
        world: Mat4::from_scale(Vec3::new(14.0, 16.0, 1.0)),
        colour: [255; 4],
        ..UiNode::default()
    }
}

/// The nodes the map builds for `feed`, with the game's icons from a HUD tree that holds `icons`.
fn built_with_icons(feed: CustomFeed, icons: Vec<UiNode>) -> Vec<UiNode> {
    let frame = FrameCell::new();
    frame.set(FengSource::Hud, UiTree { nodes: icons, draw_order: Vec::new() });
    let cell = CustomFeedCell::new();
    cell.set(feed);
    let skin = token_skin();
    let mut map = CustomMap::new(cell).with_frame(frame);
    map.layout(&LayoutCx::new(&skin, 0.0), Rect::SCREEN);
    let mut out = DrawList::new();
    map.build(&mut out);
    out.iter().cloned().collect()
}

#[test]
fn the_games_icons_draw_the_marks_but_not_the_arrow_where_the_package_has_them() {
    let path = vec![[0.0, 0.0], [100.0, 0.0]];
    let route = NavRoute { next_turn: None, target: [100.0, 0.0], path };
    let hud = HudState { route: Some(route), ..on_map(None) };
    let uses = |nodes: &[UiNode], key: u32| {
        nodes.iter().any(|node| matches!(node.kind, NodeKind::Image { texture, .. } if texture == key))
    };
    let icons = vec![icon_node("MMICON_CHECKPOINT", 4242), icon_node("PLAYERCARINDICATOR", 777)];
    let with = built_with_icons(feed(hud.clone(), MapMode::Centered), icons);
    assert!(uses(&with, 4242), "the route's end is the checkpoint icon");
    assert!(!uses(&with, 777), "the arrow is the look's own");
    let without = built_with_icons(feed(hud, MapMode::Centered), Vec::new());
    assert!(!uses(&without, 4242), "no package icon: the shapes");
    assert!(!without.is_empty());
}

/// Where [`game_feed`]'s tree has the middle of the original's window.
const WINDOW_AT: [f32; 2] = [-341.0, 139.0];

/// A feed whose HUD has the game's minimap, showing `stem`, in `hud`.
fn game_feed(hud: HudState, stem: &str) -> CustomFeed {
    let picture = Arc::new(MapPicture::new(stem, Calibration { origin: [-3000.0, -3000.0], width: 6400.0 }));
    let face = MapFace { picture, centre: WINDOW_AT.into(), unit: 1.0, zoom: 1.0 };
    CustomFeed { map_face: Some(face), ..feed(hud, MapMode::Compact) }
}

fn placed(name: &str, texture: u32, at: [f32; 2]) -> UiNode {
    let place = Mat4::from_translation(Vec3::new(WINDOW_AT[0] + at[0], WINDOW_AT[1] + at[1], 0.0));
    let node = icon_node(name, texture);
    UiNode { world: place * node.world, visible: true, z: 30.0, world_colour: [0, 0, 255, 255], ..node }
}

fn drawing(nodes: &[UiNode], key: u32) -> Vec<&UiNode> {
    let uses = |node: &&UiNode| matches!(node.kind, NodeKind::Image { texture, .. } if texture == key);
    nodes.iter().filter(uses).collect()
}

#[test]
fn the_corner_shows_the_games_own_tiles_icons_and_arrow() {
    use super::modes::Overlay;
    use super::place::Area;

    // A cop 30 HUD units right of the car, and one the HUD does not show.
    let hidden = UiNode { visible: false, ..placed("MMICON_COPCAR_1", 11, [0.0, 0.0]) };
    let objects = vec![
        placed("MMICON_COPCAR_0", 10, [30.0, 0.0]),
        UiNode { index: 1, ..hidden },
        UiNode { index: 2, z: 20.0, ..placed("PLAYERCARINDICATOR", 12, [-1.0, 0.0]) },
    ];
    // The redrawn map and our own marks have no part in it.
    let seen = PoliceIntel { sightings: vec![[10.0, 0.0]], ..Default::default() };
    let hud = HudState { map_picture: Some(redrawn()), police_intel: seen, ..on_map(None) };
    let nodes = built_with_icons(game_feed(hud, "MINI_MAP"), objects);
    assert!(tile_nodes(&nodes) > 0, "the original's tiles");
    assert!(drawing(&nodes, fe_hash_upper("INK_CHOP27")).is_empty());
    assert!(drawing(&nodes, 11).is_empty() && drawing(&nodes, crate::ui::theme::custom::art::CHEVRON).is_empty());
    let (cop, arrow) = (drawing(&nodes, 10), drawing(&nodes, 12));
    let [cop] = cop[..] else { panic!("one cop: {cop:?}") };
    let [arrow] = arrow[..] else { panic!("one arrow: {arrow:?}") };
    assert_eq!(cop.world_colour[..3], [0, 0, 255], "in the light bar's colour");
    assert!(arrow.z < cop.z, "the player's arrow stays over the icons");
    let frame = CustomFeed { screen: SCREEN, ..Default::default() }.frame();
    let area = Area::of(&Overlay::of(MapMode::Compact, 0.35), &frame, true);
    assert_eq!(area.car, area.centre, "the car is in the middle, as in the original");
    let scale = area.half.x / 63.0;
    let place = cop.world.w_axis;
    assert!((place.x - (area.centre.x + 30.0 * scale)).abs() < 1e-2 && (place.y - area.centre.y).abs() < 1e-2);
    assert!((cop.world.x_axis.x - 14.0 * scale).abs() < 1e-3, "as large on the face as on the original's window");
}

fn redrawn() -> Arc<MapPicture> {
    Arc::new(MapPicture::new("INK", Calibration { origin: [-3000.0, -3000.0], width: 6400.0 }))
}

#[test]
fn a_races_own_map_has_its_route_and_another_map_gets_it_drawn() {
    let samples = vec![([-100.0, 0.0], 0.0), ([100.0, 0.0], 200.0), ([100.0, 100.0], 300.0)];
    let lap = RaceRouteHandle::new(RaceRoute::from_samples(samples, 300.0, 300.0, true).unwrap());
    let hud = |race_route| HudState { race_route, map_source: MapSource::Event("10.2.1".into()), ..on_map(None) };
    let count = |route: Option<RaceRouteHandle>, stem| built_with_icons(game_feed(hud(route), stem), Vec::new()).len();
    assert_eq!(count(Some(lap.clone()), "MINI_MAP_10_2_1"), count(None, "MINI_MAP_10_2_1"));
    assert!(count(Some(lap), "MINI_MAP") > count(None, "MINI_MAP"), "until the race's tiles are read");
}

/// A race of Palmont has no picture of its own, so its line is drawn: like the line on a race's own picture it is all that
/// is drawn, with no dot on the way that would read as a checkpoint.
#[test]
fn a_race_of_palmont_shows_its_line_and_nothing_at_its_checkpoints() {
    let samples = vec![([-100.0, 0.0], 0.0), ([0.0, 0.0], 100.0), ([0.0, 60.0], 160.0), ([60.0, 60.0], 220.0)];
    for (event, lap_race) in [("palmont.2.1.1", true), ("palmont.3.3.1", true), ("palmont.4.2.2", false)] {
        let lap = RaceRoute::from_samples(samples.clone(), 220.0, 220.0, lap_race).unwrap();
        let hud = |race_route| HudState { race_route, map_source: MapSource::Event(event.into()), ..on_map(None) };
        let nodes = |route| built_with_icons(game_feed(hud(route), "MINI_MAP"), Vec::new());
        let of = |nodes: &[UiNode], name: u32| {
            nodes.iter().filter(|n| matches!(n.kind, NodeKind::Image { texture, .. } if texture == name)).count()
        };
        let (with, without) = (nodes(Some(RaceRouteHandle::new(lap))), nodes(None));
        assert!(with.len() > without.len(), "{event}: the line is there");
        assert_eq!(of(&with, art::DISC), of(&without, art::DISC), "{event}: and no dots");
    }
}
