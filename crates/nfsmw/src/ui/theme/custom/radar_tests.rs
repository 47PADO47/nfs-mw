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

/// The nodes after the fan has faded in.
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

fn bearings_lit(run: Run) -> Vec<f32> {
    lights().filter(|&at| run.light(at) > 0.0).collect()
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
fn the_lights_start_at_the_cop_and_run_to_both_ends() {
    let run = |degrees, beat| Run::of(cop(degrees, 300.0).radar.unwrap(), beat);
    let ahead = bearings_lit(run(0.0, 0.0));
    assert!(ahead.len() < 2 * SIDE + 1 && ahead.contains(&0.0));
    assert!((ahead[0] + ahead[ahead.len() - 1]).abs() < 1e-3, "as far to the left as to the right");
    let right = bearings_lit(run(40.0, 0.0));
    assert!(right.iter().all(|at| *at > 0.0), "a cop at the right starts them there: {right:?}");
    // The period at the edge of the range is a second and a half, and a run ends a little before it.
    assert_eq!(bearings_lit(run(40.0, 1.4)).len(), 2 * SIDE + 1, "all of them at the end of a run");
    assert!(run(40.0, 1.49).light(40.0) > run(40.0, 1.49).light(-40.0), "and its side stays the brightest");
}

#[test]
fn a_near_cop_runs_the_lights_faster_and_in_the_danger_colour() {
    let run = |metres| Run::of(cop(0.0, metres).radar.unwrap(), 0.2);
    assert!(run(60.0).share > run(290.0).share);
    assert_eq!((run(290.0).danger, run(40.0).danger), (0.0, 1.0));
    let middle = run(110.0).danger;
    assert!(middle > 0.0 && middle < 1.0);
}

#[test]
fn a_cop_past_the_end_of_the_fan_lights_its_end() {
    let run = Run::of(cop(80.0, 100.0).radar.unwrap(), 0.0);
    assert_eq!(run.bearing, OPEN);
    assert!(run.light(OPEN) > 0.99);
}

#[test]
fn the_band_lies_under_every_light_and_ends_inside_its_picture() {
    let place = |at: Vec2| band_at(at.x / BAND_BOX.0 + 0.5, (at.y + BAND_TOP) / BAND_BOX.1);
    for at in lights() {
        for radius in [RADIUS, RADIUS - LIGHT.1] {
            assert!(place(way(at) * radius) > 0.99, "{at} {radius}");
        }
    }
    assert!(place(Vec2::new(0.0, ARROW_DOWN - RADIUS)) < 0.05, "nothing behind the arrowhead");
    for i in 0..=20 {
        let i = i as f32 / 20.0;
        for (u, v) in [(i, 0.0), (i, 1.0), (0.0, i), (1.0, i)] {
            assert!(band_at(u, v) < 0.01, "its edge at {u} {v}");
        }
    }
}

#[test]
fn the_arrowhead_shows_only_with_a_cop() {
    let idle = built(&feed(HudState { visible: true, ..HudState::default() }));
    assert!(!idle.is_empty(), "the dark fan is there");
    assert_eq!(arrowheads(&idle), 0);
    assert_eq!(arrowheads(&built(&feed(cop(-30.0, 150.0)))), 2, "the head and its edge");
}

#[test]
fn a_camera_has_its_sign_and_the_accent_even_close_by() {
    // Straight ahead a light stands right at the bearing, so it has the whole colour.
    let nodes = built(&feed(camera(0.0, 40.0)));
    let accent = [255, 178, 30, 255];
    assert!(nodes.iter().any(|node| node.z == LIGHT_Z && node.colour[..3] == accent[..3]), "no danger in a camera");
    assert_eq!(arrowheads(&nodes), 2, "the small head and its edge");
    let cop = built(&feed(cop(0.0, 40.0)));
    assert!(nodes.len() > cop.len(), "the sign is more than a colour");
    assert!(!cop.iter().any(|node| node.colour[..3] == accent[..3]));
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
