//! Tests for the Custom mirror: where it stands on any window, what covers what, and when it shows.

use blackbox_ui::{NodeKind, UiNode};

use super::super::tokens::{CustomLook, skin};
use super::*;
use crate::settings::hud::HudSettings;
use crate::ui::present::Screen;

const SCREENS: [(f32, f32); 4] = [(1440.0, 1080.0), (1920.0, 1080.0), (2560.0, 1080.0), (3840.0, 1080.0)];

fn frame((width, height): (f32, f32), scale: f32) -> HudBox {
    HudBox::new(Screen { width, height, pixels_per_point: 1.0 }, scale)
}

fn drawn(opacity: f32, settings: &HudSettings) -> Vec<UiNode> {
    let skin = skin(CustomLook::default(), [255, 178, 30, 255]);
    let cx = blackbox_ui::LayoutCx::new(&skin, 0.0);
    let frame = frame(SCREENS[1], 1.0);
    let mut parts = Parts::new(&cx, frame, settings);
    draw(&mut parts, &frame, opacity);
    let mut out = DrawList::new();
    parts.finish().build(&mut out);
    out.iter().cloned().collect()
}

fn textured(nodes: &[UiNode], key: u32) -> Vec<&UiNode> {
    nodes.iter().filter(|n| matches!(n.kind, NodeKind::Image { texture, .. } if texture == key)).collect()
}

#[test]
fn it_hangs_at_the_top_edge_in_the_middle_and_leaves_the_road_free() {
    for screen in SCREENS {
        for scale in [0.75, 1.0, 1.5] {
            let frame = frame(screen, scale);
            let glass = glass(&frame);
            assert!((glass.x - frame.content().x).abs() < 1e-3, "{screen:?} {scale}");
            assert!((glass.min_y() - frame.content().min_y() - TOP).abs() < 1e-3, "at the edge at every scale");
            let feed = CustomFeed { mirror: true, ..CustomFeed::default() };
            assert!(down(&feed) < detector_down(&feed.frame()));
        }
    }
    let frame = frame(SCREENS[1], 1.0);
    let foot = frame.safe().min_y() + detector_down(&frame);
    assert!((foot + 240.0) / 480.0 < 0.16, "with its detector it ends in the top sixth: {foot}");
}

#[test]
fn the_strips_cover_the_glass_once_and_carry_the_whole_picture() {
    let glass = Rect::new(3.0, 5.0, 180.0, 46.0);
    let mut strips = strips(glass, 8.0);
    strips.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    assert!((strips[0].0.min_y() - glass.min_y()).abs() < 1e-3);
    assert!((strips.last().unwrap().0.max_y() - glass.max_y()).abs() < 1e-3);
    for pair in strips.windows(2) {
        assert!((pair[0].0.max_y() - pair[1].0.min_y()).abs() < 1e-3, "no crack and no overlap");
        assert!((pair[0].1[3] - pair[1].1[1]).abs() < 1e-5, "the picture runs on");
    }
    // Every strip's corners lie under the rim, so its steps do not show.
    for (rect, _) in &strips {
        for y in [rect.min_y(), rect.max_y()] {
            let half = Vec2::new(glass.w, glass.h) / 2.0;
            let past = Vec2::new(rect.w / 2.0, (y - glass.y).abs()) - half + 8.0;
            let out = past.max(Vec2::ZERO).length() + past.max_element().min(0.0) - 8.0;
            assert!((-RIM.0..=RIM.1).contains(&out), "{out} at {y}");
        }
    }
}

#[test]
fn the_rim_is_thin_and_its_shadow_ends_inside_its_picture() {
    assert!(rim_at(0.0, 0.0) < 0.01 && rim_at(0.0, 1.0) < 0.01 && rim_at(1.0, 0.0) < 0.01);
    assert_eq!((rim_at(1.0, 1.0), line_at(1.0, 1.0)), (0.0, 0.0), "the glass is clear");
    // From the top edge down through the middle: the dark rim takes no more than three units.
    let dark = (0..1000).filter(|i| rim_at(1.0, *i as f32 / 1000.0) > 0.8).count() as f32 / 1000.0;
    assert!(dark * (GLASS.1 / 2.0 + MARGIN) < 3.0, "{dark}");
}

#[test]
fn it_is_solid_whatever_the_huds_opacity_and_fades_with_the_originals() {
    let faint = HudSettings { opacity: 0.4, ..HudSettings::default() };
    let nodes = drawn(1.0, &faint);
    let glass = textured(&nodes, MIRROR_PICTURE);
    assert_eq!(glass.len(), 2 * STRIPS + 1);
    assert!(glass.iter().all(|node| node.colour == [255; 4]));
    assert_eq!(textured(&nodes, art::MIRROR_RIM).len(), 4);
    let half = drawn(0.5, &faint);
    assert!(textured(&half, MIRROR_PICTURE).iter().all(|node| node.colour[3] == 128));
}

#[test]
fn the_row_of_lights_stays_under_the_glass() {
    for screen in SCREENS {
        let frame = frame(screen, 1.0);
        let glass = glass(&frame);
        for along in [-1.0, 0.0, 1.0] {
            let (light, arrow) = light_place(&frame, along);
            assert!(light.x.abs() < glass.w / 2.0 - CORNER * 0.5 && light.y > glass.max_y() + RIM.1);
            assert!(arrow.y > light.y && arrow.x == light.x);
        }
    }
}
