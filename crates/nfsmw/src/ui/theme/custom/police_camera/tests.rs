//! Tests for the police camera: what it says for an arrest and for another scene, its flash, its news line, and that each
//! showing starts afresh.

use std::sync::Arc;

use blackbox_feng::fe_hash_upper;
use blackbox_ui::{BuildCx, DrawList, Skin, Theme, UiNode};

use super::memory::CameraCell;
use super::*;
use crate::hud::{ChaseSummary, HudState};
use crate::settings::hud::HudPalette;
use crate::ui::present::Screen;
use crate::ui::theme::ElementId;
use crate::ui::theme::custom::tokens::{CustomLook, skin};
use crate::ui::theme::custom::{CustomTheme, RadioFeedCell};

fn arrest() -> HudState {
    HudState {
        visible: false,
        busted_overlay: true,
        busted_summary: Some(ChaseSummary::default()),
        ..HudState::default()
    }
}

/// The nodes of `hud` at `now` through `cell`, with the HUD's opacity turned down.
fn built(cell: &CustomFeedCell, hud: HudState, now: f32) -> Vec<UiNode> {
    let skin: Skin = skin(CustomLook { palette: HudPalette::Default, high_contrast: false }, [255, 200, 80, 255]);
    cell.set(CustomFeed {
        hud: Arc::new(hud),
        settings: HudSettings { opacity: 0.2, ..HudSettings::default() },
        screen: Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 },
        elapsed_s: now,
        delta_s: 1.0 / 60.0,
        ..CustomFeed::default()
    });
    let theme = CustomTheme::new(RadioFeedCell::default(), cell.clone(), Default::default());
    let mut drawn = theme.element(ElementId::BustedOverlay.slot(), &BuildCx::new(&skin)).expect("the camera");
    drawn.layout(&LayoutCx::new(&skin, 0.0), Rect::SCREEN);
    let mut out = DrawList::new();
    drawn.build(&mut out);
    let nodes: Vec<UiNode> = out.iter().cloned().collect();
    assert!(nodes.iter().all(|node| node.z > 0.0), "a node at no depth is never drawn");
    nodes
}

/// The nodes a second after `hud` came up.
fn settled(hud: HudState) -> Vec<UiNode> {
    let cell = CustomFeedCell::new();
    built(&cell, hud.clone(), 5.0);
    built(&cell, hud, 6.0)
}

fn said(nodes: &[UiNode]) -> Vec<&str> {
    nodes.iter().filter_map(|node| node.text.as_deref()).collect()
}

#[test]
fn an_arrest_says_busted_beside_the_recording_and_the_camera() {
    let nodes = settled(arrest());
    let drawn = said(&nodes);
    // The camera's name is one line in the game's texts and two without them.
    let all = drawn.join(" ");
    for words in ["REC", "ROCKPORT POLICE", "VID CAM 01", "BUSTED"] {
        assert!(all.contains(words), "{words:?} in {drawn:?}");
    }
    let word = nodes.iter().rev().find(|node| node.text.as_deref() == Some("BUSTED")).unwrap();
    assert_eq!(word.colour[3], 255, "the HUD's opacity is not the camera's");
}

#[test]
fn another_scene_the_police_filmed_is_no_arrest() {
    let scene = HudState { busted_overlay_text: Some(0x1234), busted_summary: None, ..arrest() };
    let nodes = settled(scene);
    assert!(said(&nodes).contains(&"REC") && !said(&nodes).contains(&"BUSTED"));
}

#[test]
fn nothing_is_drawn_while_the_camera_is_down() {
    assert!(settled(HudState::default()).is_empty());
}

#[test]
fn a_flash_is_taken_once_and_every_showing_starts_afresh() {
    let cell = CameraCell::default();
    let cue = |serial| HudState { busted_overlay_cue: Some((fe_hash_upper("FLASHTRIGGER"), serial)), ..arrest() };
    assert_eq!(cell.step(&arrest(), 10.0).unwrap().flash, None);
    assert_eq!(cell.step(&cue(1), 12.0).unwrap().flash, Some(0.0));
    let later = cell.step(&cue(1), 12.5).unwrap();
    assert_eq!((later.flash, later.age), (Some(0.5), 2.5), "the same message");
    assert_eq!(cell.step(&cue(2), 13.0).unwrap().flash, Some(0.0));
    let other = HudState { busted_overlay_cue: Some((7, 3)), ..arrest() };
    assert_eq!(cell.step(&other, 13.5).unwrap().flash, Some(0.5), "another message is no flash");
    assert_eq!(cell.step(&HudState::default(), 14.0), None);
    let again = cell.step(&arrest(), 20.0).unwrap();
    assert_eq!((again.age, again.flash), (0.0, None));
    cell.end();
    assert_eq!(cell.step(&arrest(), 30.0).unwrap().age, 0.0);
}

#[test]
fn the_flash_rises_fast_and_is_gone_in_a_quarter_second() {
    let motion = Motion::for_settings(&HudSettings::default());
    let share = |age| flash(age, &motion);
    assert_eq!((share(0.0), share(0.3)), (0.0, 0.0));
    assert!((share(0.07) - FLASH_SHARE).abs() < 1e-5);
    assert!(share(0.16) < FLASH_SHARE && share(0.16) > 0.0);
    let still = Motion::for_settings(&HudSettings { motion_reduction: true, ..HudSettings::default() });
    assert!(flash(0.07, &still) <= FLASH_REDUCED);
}

#[test]
fn the_news_line_crosses_the_whole_window_in_its_time() {
    let whole = Rect::new(0.0, 0.0, 800.0, 480.0);
    assert_eq!(crawl(whole, 300.0, 0.0), 400.0, "it comes in at the right edge");
    assert!((crawl(whole, 300.0, NEWS_S * 0.9999) + 700.0).abs() < 1.0, "and leaves past the left one");
}

#[test]
fn the_flash_is_drawn_over_the_whole_picture() {
    let cell = CustomFeedCell::new();
    let cue = HudState { busted_overlay_cue: Some((fe_hash_upper("FLASHTRIGGER"), 1)), ..arrest() };
    built(&cell, arrest(), 5.0);
    let before = built(&cell, arrest(), 9.0).len();
    built(&cell, cue.clone(), 9.1);
    let during = built(&cell, cue, 9.17);
    assert!(during.len() > before);
    let front = during.iter().min_by(|a, b| a.z.total_cmp(&b.z)).unwrap();
    assert_eq!((front.text.as_deref(), front.z), (None, FLASH_Z));
}
