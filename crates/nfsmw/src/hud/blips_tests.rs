//! Map blips on the widescreen HUD: a blip is drawn on the minimap, so it moves with the minimap's group and stays
//! registered to it at every aspect ratio (`docs/specs/hud-minimap.md`, sections 7 and 8).

use blackbox_feng::package::ObjectKind;
use blackbox_feng::{PackageId, Runtime, UiTree, fe_hash_upper};
use blackbox_minimap::{Calibration, Orientation};
use glam::Vec3;

use super::MapBlip;
use super::bind::HudBinding;
use super::blip_styles::{self, COP, RACE_SPRINT, SAFE_HOUSE};
use super::minimap::MinimapBinding;
use super::minimap_tests;
use super::state::{HudState, MapPosition};
use super::viewport::{HudViewport, parameters};
use crate::settings::HudLayout;
use crate::ui::present::Screen;

const MAP: Calibration = Calibration { origin: [0.0; 2], width: 8000.0 };
const PLAYER: [f32; 2] = [1250.0, 6750.0];
const COP_ICON: &str = "MMICON_COPCAR_0";
const SAFE_HOUSE_ICON: &str = "SAFEHOUSEINDICATOR_0";
/// The minimap's picture radius at which an element is pinned (`blip::place`'s EDGE, 0.06 of 1024 HUD units).
const RIM: f32 = 0.06 * 1024.0;

fn setup() -> (Runtime, PackageId, HudBinding) {
    let mut package = minimap_tests::package();
    package.objects.push(minimap_tests::object(ObjectKind::Image, 60, COP_ICON, None, [0.0; 2]));
    let mut rt = Runtime::new();
    let id = rt.load(package);
    let minimap = MinimapBinding::new(&rt, id, MAP, "MINI_MAP");
    assert!(minimap.is_some(), "the minimap objects are found");
    let binding = HudBinding::new(&mut rt, id).with_minimap(minimap);
    (rt, id, binding)
}

/// Where a node is on the picture: the minimap's centre is the group's local point (32, 32).
fn at(tree: &UiTree, name: &str, local: Vec3) -> Vec3 {
    let node = tree.nodes.iter().find(|n| n.name_hash == fe_hash_upper(name)).unwrap();
    node.world.transform_point3(local)
}

/// The object's place relative to the minimap's centre, in HUD units.
fn offset_from_centre(tree: &UiTree, icon: &str) -> Vec3 {
    at(tree, icon, Vec3::ZERO) - at(tree, "TRACK_MAP", Vec3::new(32.0, 32.0, 0.0))
}

/// The binding with the map's race and interior styles registered on a package that has their objects, as the HUD
/// plugin does (before the viewport).
fn setup_with_map_icons() -> (Runtime, PackageId, HudBinding) {
    let mut package = minimap_tests::package();
    package.objects.push(minimap_tests::object(ObjectKind::Image, 60, COP_ICON, None, [0.0; 2]));
    let styles = blip_styles::map_icon_styles();
    let mut guid = 1000;
    for style in &styles {
        for icon in style.icons() {
            package.objects.push(minimap_tests::object(ObjectKind::Image, guid, &icon, None, [0.0; 2]));
            guid += 1;
        }
    }
    let mut rt = Runtime::new();
    let id = rt.load(package);
    let minimap = MinimapBinding::new(&rt, id, MAP, "MINI_MAP");
    assert!(minimap.is_some(), "the minimap objects are found");
    let mut binding = HudBinding::new(&mut rt, id).with_minimap(minimap);
    for style in styles {
        binding.add_blip_style(&mut rt, id, style);
    }
    (rt, id, binding)
}

/// Whether the object is shown this frame (not hidden, and its alpha is above zero).
fn drawn(tree: &UiTree, icon: &str) -> bool {
    let hash = fe_hash_upper(icon);
    tree.nodes.iter().any(|n| n.name_hash == hash && n.visible)
}

fn on_the_map(blips: Vec<MapBlip>) -> HudState {
    HudState {
        minimap: Some(MapPosition { position: PLAYER, heading: [0.0, 1.0], orientation: Orientation::North }),
        blips,
        ..HudState::default()
    }
}

fn race_start(at: [f32; 2]) -> MapBlip {
    MapBlip { style: RACE_SPRINT, position: at, active: false, heading: None }
}

#[test]
fn a_blip_past_the_rim_stays_registered_to_the_minimap_at_wide_aspects() {
    let (mut rt, id, mut binding) = setup_with_map_icons();
    // A safe house 900 m east of the player: always eligible, so it is pinned to the edge of the disc.
    let state = on_the_map(vec![MapBlip {
        style: SAFE_HOUSE,
        position: [PLAYER[0] + 900.0, PLAYER[1]],
        active: false,
        heading: None,
    }]);
    binding.apply(&mut rt, &state);
    let before = rt.tree(id);
    let unshifted = offset_from_centre(&before, SAFE_HOUSE_ICON);
    assert!((unshifted.length() - RIM).abs() < 0.01, "pinned to the rim at 4:3: {unshifted:?}");
    for (width, layout) in [(1920.0, HudLayout::Pc), (2560.0, HudLayout::Pc), (1920.0, HudLayout::Xbox360)] {
        let screen = Screen { width, height: 1080.0, pixels_per_point: 1.0 };
        let mut after = before.clone();
        HudViewport::new(&before, &binding.blip_icon_hashes()).apply(&mut after, screen, layout);
        let (scale, _) = parameters(screen, layout);
        let shifted = offset_from_centre(&after, SAFE_HOUSE_ICON);
        let expected = unshifted * scale;
        assert!(
            (shifted.x - expected.x).abs() < 0.01 && (shifted.y - expected.y).abs() < 0.01,
            "{width} wide, {layout:?}: the blip is {shifted:?}, the minimap says {expected:?}"
        );
        assert!(shifted.truncate().length() <= RIM * scale + 0.01, "inside the disc: {shifted:?}");
    }
}

#[test]
fn a_race_start_inside_the_disc_is_drawn_on_the_minimap() {
    let (mut rt, id, mut binding) = setup_with_map_icons();
    binding.apply(&mut rt, &on_the_map(vec![race_start([PLAYER[0] + 50.0, PLAYER[1]])]));
    let tree = rt.tree(id);
    assert!(drawn(&tree, "MMICON_SPRINT_0"), "the first race icon is drawn");
    let offset = offset_from_centre(&tree, "MMICON_SPRINT_0");
    assert!(offset.truncate().length() <= RIM + 0.01, "inside the disc: {offset:?}");
}

#[test]
fn a_race_start_far_off_the_disc_takes_no_icon() {
    // The far start is listed first: it is off the disc, so it must not take the icon the near one needs.
    let (mut rt, id, mut binding) = setup_with_map_icons();
    let blips = vec![race_start([PLAYER[0] + 5000.0, PLAYER[1]]), race_start([PLAYER[0] + 50.0, PLAYER[1]])];
    binding.apply(&mut rt, &on_the_map(blips));
    let tree = rt.tree(id);
    assert!(drawn(&tree, "MMICON_SPRINT_0"), "the near start has the first icon");
    assert!(!drawn(&tree, "MMICON_SPRINT_1"), "the far start takes no icon");
}

fn cop(at: [f32; 2], active: bool) -> MapBlip {
    MapBlip { style: COP, position: at, active, heading: None }
}

#[test]
fn a_cop_outside_the_disc_is_not_drawn_when_not_pursuing() {
    let (mut rt, id, mut binding) = setup();
    binding.apply(&mut rt, &on_the_map(vec![cop([PLAYER[0] + 900.0, PLAYER[1]], false)]));
    assert!(!drawn(&rt.tree(id), COP_ICON), "a car outside the view is not on the map");
}

#[test]
fn a_cop_inside_the_disc_is_drawn_when_not_pursuing() {
    let (mut rt, id, mut binding) = setup();
    binding.apply(&mut rt, &on_the_map(vec![cop([PLAYER[0] + 50.0, PLAYER[1]], false)]));
    let tree = rt.tree(id);
    assert!(drawn(&tree, COP_ICON), "a car inside the view is drawn");
    let offset = offset_from_centre(&tree, COP_ICON);
    assert!(offset.truncate().length() <= RIM + 0.01, "inside the disc: {offset:?}");
}

#[test]
fn a_pursuing_cop_outside_the_disc_is_not_drawn() {
    let (mut rt, id, mut binding) = setup();
    binding.apply(&mut rt, &on_the_map(vec![cop([PLAYER[0] + 900.0, PLAYER[1]], true)]));
    assert!(!drawn(&rt.tree(id), COP_ICON), "a pursuing car is never pinned to the rim");
}

#[test]
fn a_pursuing_cop_inside_the_disc_is_drawn_with_the_light_bar() {
    let (mut rt, id, mut binding) = setup();
    binding.apply(&mut rt, &on_the_map(vec![cop([PLAYER[0] + 50.0, PLAYER[1]], true)]));
    assert!(drawn(&rt.tree(id), COP_ICON), "a pursuing car inside the view is drawn");
}

#[test]
fn a_car_outside_the_view_takes_no_icon_from_one_inside_it() {
    // The far car is listed first. It is not drawn, so it must not take the one icon the near car needs.
    let (mut rt, id, mut binding) = setup();
    let blips = vec![cop([PLAYER[0] + 5000.0, PLAYER[1]], false), cop([PLAYER[0] + 50.0, PLAYER[1]], false)];
    binding.apply(&mut rt, &on_the_map(blips));
    assert!(drawn(&rt.tree(id), COP_ICON), "the near car has the icon");
}

#[test]
fn a_tinted_blip_keeps_its_fade() {
    // A safe house is tinted, so its colour is set too. 1440 m is 0.18 of the picture: part way through the fade,
    // 1 - (0.18 - 0.125) * 9.52 = 0.48 opaque.
    let (mut rt, id, mut binding) = setup_with_map_icons();
    binding.apply(
        &mut rt,
        &on_the_map(vec![MapBlip {
            style: SAFE_HOUSE,
            position: [PLAYER[0] + 1440.0, PLAYER[1]],
            active: false,
            heading: None,
        }]),
    );
    let object = rt.find(id, fe_hash_upper(SAFE_HOUSE_ICON)).expect("the safe house icon");
    let alpha = rt.alpha(object).expect("the object's alpha");
    assert!((120..=123).contains(&alpha), "{alpha}");
}

/// The icon's turn on the screen, in degrees, from the rotation the binding gave its object.
fn icon_angle(rt: &Runtime, id: PackageId, icon: &str) -> f32 {
    let object = rt.find(id, fe_hash_upper(icon)).expect("the icon");
    let x = rt.object(object).expect("the icon's state").data.rotation() * Vec3::X;
    x.y.atan2(x.x).to_degrees()
}

#[test]
fn a_fixed_blip_stays_upright_and_a_moving_one_points_its_own_way() {
    let (mut rt, id, mut binding) = setup();
    let ahead = [PLAYER[0] + 50.0, PLAYER[1]];
    binding.apply(&mut rt, &on_the_map(vec![cop(ahead, false)]));
    assert!(icon_angle(&rt, id, COP_ICON).abs() < 1.0, "a fixed blip is upright on a north-facing arrow");
    // The player turns east: on a north-up map the arrow turns, the fixed blip does not; on a turning map neither does.
    for orientation in [Orientation::North, Orientation::Heading] {
        let mut state = on_the_map(vec![cop(ahead, false)]);
        state.minimap = Some(MapPosition { position: PLAYER, heading: [1.0, 0.0], orientation });
        binding.apply(&mut rt, &state);
        let turn = icon_angle(&rt, id, COP_ICON).abs();
        assert!(turn < 1.0, "a fixed blip stays upright on a {orientation:?} map: {turn}");
    }
    let moving = MapBlip { heading: Some([1.0, 0.0]), ..cop(ahead, false) };
    binding.apply(&mut rt, &on_the_map(vec![moving]));
    let turn = icon_angle(&rt, id, COP_ICON).abs();
    assert!((turn - 90.0).abs() < 1.0, "a car facing east is turned a quarter: {turn}");
}

fn cop_colour(rt: &Runtime, id: PackageId) -> [u8; 4] {
    let h = fe_hash_upper(COP_ICON);
    rt.tree(id).nodes.iter().find(|n| n.name_hash == h).expect("the cop icon").world_colour
}

#[test]
fn the_light_bar_moves_with_time_not_with_frames() {
    let (mut rt, id, mut binding) = setup();
    let state = on_the_map(vec![cop([PLAYER[0] + 50.0, PLAYER[1]], true)]);
    // Frames alone do not move it: six frames at tick 0 are still blue.
    for _ in 0..6 {
        binding.apply(&mut rt, &state);
    }
    assert_eq!(cop_colour(&rt, id), [0, 0, 255, 255]);
    // 3.5 frames at 60 fps is tick 3, the fourth step: grey.
    binding.advance_blips(3.5 / 60.0);
    binding.apply(&mut rt, &state);
    assert_eq!(cop_colour(&rt, id), [204, 204, 204, 255]);
}

#[test]
fn a_cop_that_is_not_pursuing_is_steady_light_grey_on_the_map() {
    let (mut rt, id, mut binding) = setup();
    let state = on_the_map(vec![cop([PLAYER[0] + 50.0, PLAYER[1]], false)]);
    for _ in 0..4 {
        binding.apply(&mut rt, &state);
        assert_eq!(cop_colour(&rt, id), [204, 204, 204, 255], "the original's 0xffcccccc, not white");
        binding.advance_blips(0.1);
    }
}

#[test]
fn a_helicopter_blip_places_the_helicopter_group_and_its_blades() {
    // As in the install: the helicopter's group sits in the package's icon group with the cop icons, which no feature
    // of the layout shows on its own.
    const GROUP: &str = blip_styles::HELICOPTER_GROUP;
    let mut package = minimap_tests::package();
    package.objects.push(minimap_tests::object(ObjectKind::Group, 69, "ICONS", None, [0.0; 2]));
    package.objects.push(minimap_tests::object(ObjectKind::Image, 60, COP_ICON, Some(69), [0.0; 2]));
    package.objects.push(minimap_tests::object(ObjectKind::Group, 70, GROUP, Some(69), [0.0; 2]));
    package.objects.push(minimap_tests::object(ObjectKind::Image, 71, "HELI_BLADES", Some(70), [0.0; 2]));
    let mut rt = Runtime::new();
    let id = rt.load(package);
    let minimap = MinimapBinding::new(&rt, id, MAP, "MINI_MAP");
    let mut binding = HudBinding::new(&mut rt, id).with_minimap(minimap);
    let heli = |x: f32| MapBlip {
        style: blip_styles::HELICOPTER,
        position: [PLAYER[0] + x, PLAYER[1]],
        active: true,
        heading: None,
    };
    binding.apply(&mut rt, &on_the_map(vec![heli(50.0)]));
    let tree = rt.tree(id);
    assert!(drawn(&tree, GROUP) && drawn(&tree, "HELI_BLADES"), "the group and its blades are shown");
    assert!(offset_from_centre(&tree, GROUP).truncate().length() > 1.0, "placed off the centre, where it flies");
    // Far away it is held on the rim, as in the original, not hidden.
    binding.apply(&mut rt, &on_the_map(vec![heli(700.0)]));
    let tree = rt.tree(id);
    assert!(drawn(&tree, GROUP), "a far helicopter is pinned to the rim");
    assert!((offset_from_centre(&tree, GROUP).truncate().length() - RIM).abs() < 0.01);
    binding.apply(&mut rt, &on_the_map(vec![]));
    assert!(!drawn(&rt.tree(id), GROUP), "no blip, no helicopter");
}

#[test]
fn the_helicopter_cone_is_placed_with_the_helicopter_and_tracks_while_it_sees_the_player() {
    use blackbox_feng::package::Script;
    const CONE: &str = blip_styles::HELICOPTER_CONE_ICON;
    let script = |id| Script { id, length: 0, flags: 0, chain: None, tracks: Vec::new(), events: Vec::new() };
    let mut package = minimap_tests::package();
    let mut cone = minimap_tests::object(ObjectKind::Image, 80, CONE, None, [0.0; 2]);
    cone.scripts = vec![script(blip_styles::CONE_IDLE), script(blip_styles::CONE_TRACKING)];
    package.objects.push(cone);
    package.objects.push(minimap_tests::object(ObjectKind::Group, 70, blip_styles::HELICOPTER_GROUP, None, [0.0; 2]));
    let mut rt = Runtime::new();
    let id = rt.load(package);
    let minimap = MinimapBinding::new(&rt, id, MAP, "MINI_MAP");
    let mut binding = HudBinding::new(&mut rt, id).with_minimap(minimap);
    let at = [PLAYER[0] + 50.0, PLAYER[1]];
    let blips = |sees: bool| {
        vec![
            MapBlip { style: blip_styles::HELICOPTER_CONE, position: at, active: sees, heading: Some([1.0, 0.0]) },
            MapBlip { style: blip_styles::HELICOPTER, position: at, active: true, heading: Some([1.0, 0.0]) },
        ]
    };
    binding.apply(&mut rt, &on_the_map(blips(true)));
    let object = rt.find(id, fe_hash_upper(CONE)).expect("the cone");
    assert_eq!(rt.script_of(object), Some(blip_styles::CONE_TRACKING), "it sees the player: tracking");
    assert_eq!(rt.alpha(object), Some(160), "the cone keeps its translucency");
    let tree = rt.tree(id);
    assert!(drawn(&tree, CONE));
    let offset = offset_from_centre(&tree, CONE) - offset_from_centre(&tree, blip_styles::HELICOPTER_GROUP);
    assert!(offset.truncate().length() < 0.01, "the cone sits on the helicopter");
    binding.apply(&mut rt, &on_the_map(blips(false)));
    assert_eq!(rt.script_of(object), Some(blip_styles::CONE_IDLE), "the sight is lost: its idle script");
    binding.apply(&mut rt, &on_the_map(vec![]));
    assert!(!drawn(&rt.tree(id), CONE), "no helicopter, no cone");
}

#[test]
fn the_icon_at_the_end_of_the_route_glows_and_stays_on_the_rim() {
    let mut package = minimap_tests::package();
    for (guid, name) in [(60, "GPS_GLOW"), (61, "MMICON_CHECKPOINT"), (62, "MMICON_SPRINT_0")] {
        package.objects.push(minimap_tests::object(ObjectKind::Image, guid, name, None, [0.0; 2]));
    }
    let mut rt = Runtime::new();
    let id = rt.load(package);
    let minimap = MinimapBinding::new(&rt, id, MAP, "MINI_MAP");
    let mut binding = HudBinding::new(&mut rt, id).with_minimap(minimap);
    for style in blip_styles::map_icon_styles() {
        binding.add_blip_style(&mut rt, id, style);
    }
    let far = [PLAYER[0] + 3000.0, PLAYER[1]];
    let route = MapBlip { style: blip_styles::GPS, position: far, active: true, heading: None };
    let race = race_start([far[0] + 15.0, far[1]]);

    binding.apply(&mut rt, &on_the_map(vec![race, route]));
    let tree = rt.tree(id);
    assert!(drawn(&tree, "GPS_GLOW") && drawn(&tree, "MMICON_SPRINT_0"), "far away, the race and its glow are drawn");
    assert!(!drawn(&tree, "MMICON_CHECKPOINT"), "the race's own icon marks the end");
    assert!((offset_from_centre(&tree, "MMICON_SPRINT_0").truncate().length() - RIM).abs() < 0.01);

    binding.apply(&mut rt, &on_the_map(vec![route]));
    let tree = rt.tree(id);
    assert!(
        drawn(&tree, "GPS_GLOW") && drawn(&tree, "MMICON_CHECKPOINT"),
        "an end without an icon gets the checkpoint's"
    );

    binding.apply(&mut rt, &on_the_map(vec![race]));
    let tree = rt.tree(id);
    assert!(!drawn(&tree, "GPS_GLOW") && !drawn(&tree, "MMICON_SPRINT_0"), "without the route the far race is hidden");
}
