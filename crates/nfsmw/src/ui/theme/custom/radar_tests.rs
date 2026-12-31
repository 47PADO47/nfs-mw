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
    let skin = skin(CustomLook::of(&feed.settings), [255, 178, 30, 255]);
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

fn lights_of(nodes: &[UiNode], key: u32) -> Vec<&UiNode> {
    nodes
        .iter()
        .filter(|n| n.z == LIGHT_Z && matches!(n.kind, NodeKind::Image { texture, .. } if texture == key))
        .collect()
}

#[test]
fn the_two_rows_grow_and_brighten_at_the_same_distances_for_both_targets() {
    for (metres, columns) in [(260.0, 4), (200.0, 6), (65.1, 6), (65.0, 8)] {
        let police = built(&feed(cop(0.0, metres)));
        let trap = built(&feed(camera(0.0, metres)));
        let blocks = lights_of(&police, art::RADAR_LAMP);
        let lines = lights_of(&trap, art::RADAR_STRIP);
        assert!(
            police
                .iter()
                .chain(&trap)
                .all(|n| !matches!(n.kind, NodeKind::Image { texture: art::SHADE | art::GLOW, .. }))
        );
        assert_eq!(blocks.len(), 4 * columns - 2);
        assert_eq!(lines.len(), 4);
        assert!(lights_of(&police, art::RADAR_STRIP).is_empty());
        assert!(lights_of(&trap, art::RADAR_LAMP).is_empty());
        let span = |n: &UiNode| n.world.w_axis.x.abs() + n.world.x_axis.length() / 2.0;
        let edge = blocks.iter().map(|n| span(n)).fold(0.0, f32::max);
        assert!((edge - span(lines[0])).abs() < 0.5);
        assert_eq!(arrowheads(&police), 2);
        assert_eq!(arrowheads(&trap), 2);
    }
    for target in [cop, camera] {
        let brightest = |m| {
            built(&feed(target(0.0, m)))
                .into_iter()
                .filter(|n| matches!(n.kind, NodeKind::Image { texture: art::RADAR_LAMP | art::RADAR_STRIP, .. }))
                .map(|n| n.colour[..3].iter().map(|c| u32::from(*c)).sum::<u32>())
                .max()
                .unwrap()
        };
        assert!(brightest(45.0) > brightest(130.0) && brightest(130.0) > brightest(260.0));
    }
}

#[test]
fn the_sweep_reveals_from_the_centre_only_for_police() {
    for mirror in [false, true] {
        let at = |hud, radar_reveal| built(&CustomFeed { mirror, radar_reveal, ..feed(hud) });
        let extent = |reveal| {
            lights_of(&at(cop(-30.0, 130.0), reveal), art::RADAR_LAMP)
                .iter()
                .map(|n| n.world.w_axis.x.abs())
                .fold(0.0, f32::max)
        };
        assert!(extent(0.3) > 0.0 && extent(0.3) < extent(0.65) && extent(0.65) < extent(1.0));
        let steady = |reveal| {
            lights_of(&at(camera(25.0, 100.0), reveal), art::RADAR_STRIP)
                .into_iter()
                .map(|n| (n.world, n.colour))
                .collect::<Vec<_>>()
        };
        assert_eq!(steady(0.3), steady(1.0));
        let close = at(cop(12.0, 45.0), 0.3);
        let lamps = lights_of(&close, art::RADAR_LAMP);
        assert_eq!(lamps.len(), 30);
        assert!(lamps.iter().any(|n| n.colour[3] < 200) && lamps.iter().all(|n| n.colour[3] > 0));
    }
}

#[test]
fn only_the_pointer_turns_and_it_is_narrower_than_it_is_tall() {
    for degrees in [-60.0_f32, -38.0, 0.0, 12.0, 60.0] {
        let nodes = built(&feed(cop(degrees, 130.0)));
        let tip = nodes.iter().find(|n| matches!(n.kind, NodeKind::Image { texture: art::CHEVRON, .. })).unwrap();
        assert!(tip.world.x_axis.length() < tip.world.y_axis.length());
        let direction = -tip.world.y_axis.truncate().truncate().normalize();
        assert!(direction.distance(way(degrees.clamp(-45.0, 45.0))) < 0.001);
        let blocks = lights_of(&nodes, art::RADAR_LAMP);
        assert!(blocks.iter().map(|n| n.world.w_axis.x).sum::<f32>().abs() < 0.001);
    }
}

#[test]
fn the_idle_arc_has_no_lights_or_pointer() {
    let nodes = built(&feed(HudState { visible: true, ..HudState::default() }));
    assert!(!nodes.is_empty());
    assert_eq!(arrowheads(&nodes), 0);
    assert!(lights_of(&nodes, art::RADAR_LAMP).is_empty());
    assert!(lights_of(&nodes, art::RADAR_STRIP).is_empty());
    assert!(nodes.iter().all(|n| n.world_colour[3] < 120));
}

#[test]
fn the_light_pattern_survives_reduced_motion_and_every_palette() {
    use crate::settings::hud::HudPalette;
    for palette in [HudPalette::Default, HudPalette::Deuteranopia, HudPalette::Tritanopia] {
        for high_contrast in [false, true] {
            for (target, key, count) in
                [(cop as fn(f32, f32) -> HudState, art::RADAR_LAMP, 22), (camera, art::RADAR_STRIP, 4)]
            {
                let mut look = feed(target(-38.0, 130.0));
                look.settings.palette = palette;
                look.settings.high_contrast = high_contrast;
                look.settings.motion_reduction = true;
                look.radar_reveal = 0.3;
                let nodes = built(&look);
                let lamps = lights_of(&nodes, key);
                assert_eq!(lamps.len(), count);
                assert!(lamps.iter().all(|n| n.colour[3] > 200));
            }
        }
    }
}

#[test]
fn the_detector_clears_the_glass_and_calls_on_wide_windows_at_every_scale() {
    for width in [1920.0, 2560.0, 3840.0] {
        for scale in [0.75, 1.0, 1.5] {
            for mirror in [true, false] {
                let mut look = feed(cop(45.0, 40.0));
                look.screen.width = width;
                look.mirror = mirror;
                look.settings.scale = scale;
                let frame = look.frame();
                let top = match mirror {
                    true => mirror::glass(&frame).max_y(),
                    false => frame.safe().min_y(),
                };
                let bottom = frame.safe().min_y() + taken(&look) * frame.scale();
                let nodes = built(&look);
                let blocks = lights_of(&nodes, art::RADAR_LAMP);
                assert_eq!(blocks.len(), 30);
                for n in nodes.iter().filter(|n| n.z <= EDGE_Z) {
                    let half = (n.world.x_axis.y.abs() + n.world.y_axis.y.abs()) / 2.0;
                    let y = n.world.w_axis.y;
                    assert!(y - half > top && y + half < bottom, "{width} {scale} {mirror} {y} {half}");
                }
                for n in blocks {
                    let pos = n.world.w_axis;
                    assert!(pos.y > top && pos.y < bottom);
                    assert!(pos.x.abs() < 53.0 * frame.scale());
                    assert!((n.world.x_axis.length() - 3.65 * frame.scale() * DETECTOR_SCALE).abs() < 0.001);
                }
            }
        }
    }
}

#[test]
fn the_detector_leaves_and_returns_without_showing_a_stale_target() {
    for mirror in [false, true] {
        let cell = CustomFeedCell::new();
        let skin = skin(CustomLook::default(), [255, 178, 30, 255]);
        let mut radar = PoliceRadar::new(cell.clone(), None);
        let mut frame = |elapsed_s, hud| {
            cell.set(CustomFeed { elapsed_s, mirror, ..feed(hud) });
            radar.layout(&LayoutCx::new(&skin, elapsed_s), Rect::SCREEN);
            let mut out = DrawList::new();
            radar.build(&mut out);
            out.iter().cloned().collect::<Vec<_>>()
        };
        let chased = |cooldown| HudState {
            pursuit: Some(PursuitHud { secs: 3.0, cooldown, ..PursuitHud::default() }),
            ..cop(-24.0, 120.0)
        };
        assert_eq!(arrowheads(&frame(1.0, cop(0.0, 240.0))), 0);
        assert_eq!(arrowheads(&frame(1.5, cop(0.0, 240.0))), 2);
        assert_eq!(arrowheads(&frame(2.0, chased(false))), 0);
        let gone = frame(2.5, chased(false));
        assert!(gone.iter().all(|n| n.z > EDGE_Z));
        let chasing = CustomFeed { mirror, ..feed(chased(false)) };
        assert_eq!(taken(&chasing), mirror::down(&chasing));
        frame(3.0, chased(true));
        assert_eq!(arrowheads(&frame(3.5, chased(true))), 2);
        assert_eq!(arrowheads(&frame(4.0, HudState::default())), 0);
    }
}

#[test]
fn the_speed_trap_race_loses_and_reacquires_a_camera() {
    use crate::devtools::hud_scenarios::HudScenario;
    for mirror in [false, true] {
        let strips = |frame| {
            let hud = HudScenario::SpeedTrap.state(frame, [1920.0, 1080.0]);
            let nodes = built(&CustomFeed { mirror, ..feed(hud) });
            lights_of(&nodes, art::RADAR_STRIP).len()
        };
        assert_eq!([0, 120, 240, 480, 600].map(strips), [0, 4, 0, 4, 4]);
    }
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
