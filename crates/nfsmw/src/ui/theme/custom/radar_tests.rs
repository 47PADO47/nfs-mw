//! Tests for the detector: when it is there, what the lights and the arrowhead say, and where it sits.

use std::sync::Arc;

use blackbox_pursuit::EndReason;
use blackbox_ui::{NodeKind, UiNode};

use super::*;
use crate::hud::{HudContext, PursuitEndCard, PursuitHud};
use crate::settings::hud::HudSettings;
use crate::ui::present::Screen;
use crate::ui::theme::custom::tokens::{CustomLook, skin};

const SCREEN: Screen = Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 };

fn cop(degrees_right: f32, distance: f32) -> HudState {
    let radar = Some(RadarHud::cop(-degrees_right.to_radians(), distance));
    HudState { visible: true, radar, ..HudState::default() }
}

fn feed(hud: HudState) -> CustomFeed {
    let settings = HudSettings { opacity: 1.0, scale: 1.0, ..HudSettings::default() };
    CustomFeed { hud: Arc::new(hud), settings, screen: SCREEN, ..CustomFeed::default() }
}

fn camera(degrees_right: f32, distance: f32) -> HudState {
    let radar = Some(RadarHud::camera(-degrees_right.to_radians(), distance));
    HudState { visible: true, radar, ..HudState::default() }
}

/// The nodes after the detector has faded in.
fn built(feed: &CustomFeed) -> Vec<UiNode> {
    let cell = CustomFeedCell::new();
    let mut radar = PoliceRadar::new(cell.clone(), None);
    let skin = skin(CustomLook::default(), [255, 178, 30, 255]);
    let mut out = DrawList::new();
    for elapsed_s in [10.0, 12.0] {
        cell.set(CustomFeed { elapsed_s, ..feed.clone() });
        radar.layout(&LayoutCx::new(&skin, elapsed_s), Rect::SCREEN);
        out = DrawList::new();
        radar.build(&mut out);
    }
    out.iter().cloned().collect()
}

fn arrowheads(nodes: &[UiNode]) -> usize {
    nodes.iter().filter(|n| matches!(n.kind, NodeKind::Image { texture, .. } if texture == art::CHEVRON)).count()
}

/// The lights of the arcs or of the row that shine in the colour of `key`, where each stands.
fn lit(nodes: &[UiNode], key: &str) -> Vec<Vec2> {
    let skin = skin(CustomLook::default(), [255, 178, 30, 255]);
    let hue = skin.colour(key).unwrap();
    let hue = match key {
        keys::POLICE => mix(hue, skin.colour(keys::TEXT).unwrap(), CALM_WHITE),
        keys::DANGER => fuller(hue),
        _ => hue,
    };
    let light = |n: &&UiNode| n.z == LIGHT_Z && n.colour[..3] == hue[..3] && n.colour[3] > 0;
    nodes.iter().filter(light).map(|n| n.world.w_axis.truncate().truncate()).collect()
}

fn sight(degrees: f32, metres: f32, beat: f32) -> Sight {
    Sight::of(cop(degrees, metres).radar.unwrap(), beat, None, 10.0)
}

#[test]
fn it_is_there_while_driving_free_and_in_the_cool_down_and_not_in_a_chase() {
    assert_eq!(Detector::of(&HudState::default()), Detector::Idle, "it is on without a cop");
    assert_eq!(Detector::of(&cop(0.0, 200.0)), Detector::Seen);
    let chased = |cooldown| {
        let pursuit = Some(PursuitHud { secs: 3.0, cooldown, ..PursuitHud::default() });
        Detector::of(&HudState { pursuit, ..cop(0.0, 200.0) })
    };
    assert_eq!(chased(false), Detector::Off);
    assert_eq!(chased(true), Detector::Seen);
    assert_eq!(Detector::of(&HudState { second_world: true, ..HudState::default() }), Detector::Off);
    let end = PursuitEndCard { reason: EndReason::Evaded, cops_destroyed: 0, secs: 60.0, since_end: 1.0 };
    let context = HudContext { pursuit_end: Some(end), ..HudContext::default() };
    let escaped = HudState { context, ..cop(0.0, 200.0) };
    assert_eq!(Detector::of(&escaped), Detector::Off, "the escape card has the place");
    assert!(built(&feed(HudState { drag: true, visible: true, ..HudState::default() })).is_empty());
}

#[test]
fn a_nearer_cop_has_more_arcs_and_the_last_one_is_hot() {
    let seen = |metres| (sight(0.0, metres, 0.0).arcs, sight(0.0, metres, 0.0).hot());
    assert_eq!([290.0, 180.0, 100.0, 50.0].map(seen), [(1, false), (2, false), (3, false), (4, true)]);
    let camera = Sight::of(camera(0.0, 50.0).radar.unwrap(), 0.0, None, 10.0);
    assert_eq!((camera.arcs, camera.hot()), (4, false), "a camera is near and never hot");
    assert_eq!(arcs_of(&HudState::default()), None);
}

#[test]
fn hot_is_more_than_a_colour() {
    let area = |metres: f32, key: &str| {
        let nodes = built(&CustomFeed { radar_beat: 9.0, ..feed(cop(0.0, metres)) });
        let widest = nodes.iter().filter(|n| n.z == LIGHT_Z).map(|n| n.world.x_axis.length()).fold(0.0, f32::max);
        (lit(&nodes, key).len(), widest)
    };
    let (far, near) = (area(290.0, keys::POLICE), area(40.0, keys::DANGER));
    assert!(near.0 > 2 * far.0, "more lights: {far:?} {near:?}");
    assert!(built(&feed(cop(0.0, 40.0))).len() > built(&feed(cop(0.0, 100.0))).len());
}

#[test]
fn the_hot_red_loses_its_grey_and_a_pure_hue_stays_as_it_is() {
    let [r, g, b, a] = fuller([240, 68, 82, 255]);
    assert!(r == 240 && g < 40 && b < 60 && a == 255, "{:?}", [r, g, b, a]);
    let vermilion = [0xD5, 0x5E, 0x00, 255];
    assert_eq!(fuller(vermilion), vermilion);
}

#[test]
fn the_lights_slide_with_the_cop() {
    let middle = |degrees: f32| {
        let lights = lit(&built(&CustomFeed { radar_beat: 9.0, ..feed(cop(degrees, 290.0)) }), keys::POLICE);
        lights.iter().map(|at| at.x).sum::<f32>() / lights.len() as f32
    };
    let places = [-60.0, -40.0, -20.0, -19.0, 0.0, 1.0, 30.0].map(middle);
    assert!(places.windows(2).all(|two| two[0] < two[1] - 0.05), "a degree moves them too: {places:?}");
    assert!(middle(0.0).abs() < 0.1);
    assert_eq!(sight(80.0, 100.0, 0.0).bearing, OPEN, "past its side it stays at the end");
}

#[test]
fn an_arc_lands_and_a_lost_one_goes() {
    let change = |from: u8, metres: f32, since: f32| {
        let arcs = arcs(metres / 300.0);
        let mark = Mark { value: arcs, since: 10.0, previous: Some(from) };
        Sight::of(cop(0.0, metres).radar.unwrap(), 0.0, Some(mark), 10.0 + since)
    };
    let nearer = change(1, 180.0, 0.05);
    assert_eq!(nearer.arc(0), (1.0, 1.0), "the ones that were there stand still");
    assert!(nearer.arc(1).0 > 0.0 && nearer.arc(1).1 < 1.0);
    assert_eq!(change(1, 180.0, 1.0).arc(1), (1.0, 1.0));
    let away = change(3, 180.0, 0.05).arc(2).0;
    assert!(away > 0.0 && away < 1.0);
    assert_eq!(change(3, 180.0, 1.0).arc(2).0, 0.0);
}

#[test]
fn a_click_runs_down_the_arcs_before_the_next_one_comes() {
    let brightest = |beat: f32| {
        let sight = sight(0.0, 40.0, beat);
        (0..ARCS.len()).max_by(|a, b| sight.flash(*a).total_cmp(&sight.flash(*b))).filter(|i| sight.flash(*i) > 0.0)
    };
    assert_eq!(brightest(0.01), Some(0));
    assert_eq!(brightest(0.12), Some(3), "a cop at 40 metres clicks five times a second");
    assert_eq!(brightest(0.19), None);
    assert!(sight(0.0, 290.0, 0.2).pulse < sight(0.0, 40.0, 0.12).pulse);
}

#[test]
fn it_is_hardly_there_without_a_cop() {
    let idle = built(&feed(HudState { visible: true, ..HudState::default() }));
    let alpha = |n: &UiNode| n.corner_colours.map_or(n.colour[3], |c| c.iter().map(|c| c[3]).max().unwrap_or_default());
    let strongest = |nodes: &[UiNode]| nodes.iter().map(alpha).max().unwrap();
    assert!(!idle.is_empty() && strongest(&idle) < 120, "{}", strongest(&idle));
    let seen = built(&feed(cop(-30.0, 150.0)));
    assert!(strongest(&seen) > 200);
    assert_eq!((arrowheads(&idle), arrowheads(&seen)), (2, 2), "the car's mark and its edge");
}

#[test]
fn a_camera_has_its_sign_and_the_accent_even_close_by() {
    let quiet = |hud| built(&CustomFeed { radar_beat: 9.0, ..feed(hud) });
    let nodes = quiet(camera(0.0, 40.0));
    assert!(!lit(&nodes, keys::ACCENT).is_empty() && lit(&nodes, keys::DANGER).is_empty(), "no danger in a camera");
    assert_eq!(arrowheads(&nodes), 0, "its sign has the place of the car's mark");
    assert!(lit(&quiet(cop(0.0, 40.0)), keys::ACCENT).is_empty());
}

#[test]
fn the_row_under_the_mirror_lights_more_for_a_nearer_cop_and_slides() {
    let on = |sight: Sight| lights().map(|at| row_light(sight, at)).sum::<f32>();
    let near = [290.0, 180.0, 100.0, 40.0].map(|metres| on(sight(0.0, metres, 0.0)));
    assert!(near.windows(2).all(|two| two[0] + 1.0 < two[1]), "{near:?}");
    let (a, b) = (sight(10.0, 180.0, 0.0), sight(11.0, 180.0, 0.0));
    assert!(lights().any(|at| row_light(a, at) != row_light(b, at)), "one degree is seen");
}

#[test]
fn it_stays_beside_a_cameras_card_with_and_without_the_mirror() {
    let events = vec![crate::hud::HudEvent::SpeedTrap { kmh: 300.0, passed: true }];
    for mirror in [false, true] {
        let cell = CustomFeedCell::new();
        let skin = skin(CustomLook::default(), [255, 178, 30, 255]);
        let mut radar = PoliceRadar::new(cell.clone(), None);
        let quiet = camera(0.0, 100.0);
        let shot = HudState { events: events.clone(), events_frame: 2, ..quiet.clone() };
        for (now, hud) in [(8.0, &quiet), (10.0, &shot), (11.0, &shot)] {
            cell.set(CustomFeed { elapsed_s: now, mirror, ..feed(hud.clone()) });
            radar.layout(&LayoutCx::new(&skin, now), Rect::SCREEN);
        }
        let mut out = DrawList::new();
        radar.build(&mut out);
        assert!(out.iter().any(|node| node.z == LIGHT_Z), "mirror {mirror}");
        let look = CustomFeed { mirror, ..feed(quiet) };
        let card = super::super::camera_card::HEIGHT;
        let top = super::super::strike::middle(&look, card) - card / 2.0;
        assert!(taken(&look) < top, "the card is under it: {} {top}", taken(&look));
    }
}

#[test]
fn with_the_mirror_the_lights_are_a_row_in_its_edge_and_the_calls_go_under_it() {
    let feed = feed(cop(30.0, 200.0));
    let mirrored = CustomFeed { mirror: true, ..feed.clone() };
    let lights = |feed: &CustomFeed| -> Vec<_> {
        built(feed).into_iter().filter(|n| n.z == LIGHT_Z).map(|n| n.world.w_axis.truncate()).collect()
    };
    let safe = feed.frame().safe().min_y();
    assert!(lights(&feed).iter().all(|at| at.y >= safe - 0.01 && at.y < safe + SIZE.1));
    let foot = mirror::glass(&mirrored.frame()).max_y();
    assert!(lights(&mirrored).iter().all(|at| at.y > foot && at.y < safe + taken(&mirrored)));
    let lip = mirror::lip(&mirrored.frame());
    let frame = mirrored.frame();
    for at in super::lights() {
        let (middle, _) = mirror::light_place(&frame, at / OPEN);
        let (w, h) = mirror::light_size(true);
        let over = [Vec2::new(-w, -h), Vec2::new(w, h)].map(|half| middle + half / 2.0 * frame.scale());
        assert!(over.iter().all(|at| lip.contains(at.x, at.y)), "the light at {at} has the dark strip behind it");
    }
    let heads =
        built(&mirrored).into_iter().filter(|n| matches!(n.kind, NodeKind::Image { texture: art::CHEVRON, .. }));
    assert!(heads.into_iter().all(|n| n.world.w_axis.x > 20.0), "the arrowhead is on the cop's side");
    assert_eq!(taken(&feed), SIZE.1);
    assert!(taken(&mirrored) > taken(&feed) && taken(&mirrored) < 60.0, "{}", taken(&mirrored));
    let chase = PursuitHud { secs: 3.0, ..PursuitHud::default() };
    let chased = HudState { pursuit: Some(chase), ..HudState::default() };
    let chased = CustomFeed { hud: Arc::new(chased), ..feed };
    assert_eq!(taken(&chased), 0.0, "no room is kept in a chase");
    let with_mirror = CustomFeed { mirror: true, ..chased };
    assert!(taken(&with_mirror) > 0.0 && taken(&with_mirror) < taken(&mirrored), "but the mirror stays clear");
}

#[test]
fn the_mirror_shows_without_a_detector_and_goes_with_the_originals() {
    let chase = Some(PursuitHud { secs: 3.0, ..PursuitHud::default() });
    let chased = HudState { visible: true, pursuit: chase, ..HudState::default() };
    let picture = |nodes: &[UiNode]| {
        let key = crate::ui::present::blackbox::MIRROR_PICTURE;
        nodes.iter().any(|n| matches!(n.kind, NodeKind::Image { texture, .. } if texture == key))
    };
    assert!(picture(&built(&CustomFeed { mirror: true, ..feed(chased.clone()) })));
    assert!(!picture(&built(&feed(chased))), "the setting is off");
    assert_eq!(mirror::opacity(&DrawList::new()), 0.0, "a package without its mirror has none");
}
