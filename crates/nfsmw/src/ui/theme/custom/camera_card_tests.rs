//! Tests for the speed camera's card: which cameras it tells, how it reads in both units, and what it stays clear of.

use std::sync::Arc;

use blackbox_ui::{BuildCx, DrawList, LayoutCx, Rect, Theme, UiNode};

use super::*;
use crate::devtools::hud_scenarios::{CAMERAS, HudScenario};
use crate::settings::hud::HudSettings;
use crate::ui::present::Screen;
use crate::ui::theme::ElementId;
use crate::ui::theme::custom::tokens::{CustomLook, skin};
use crate::ui::theme::custom::{CustomFeed, CustomFeedCell, CustomTheme, RadioFeedCell, strike};

const SCREEN: Screen = Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 };

fn frame(frame: u64, camera: Option<(f32, bool)>) -> HudState {
    let events = camera.map(|(kmh, passed)| HudEvent::SpeedTrap { kmh, passed });
    HudState { events: events.into_iter().collect(), events_frame: frame, ..HudState::default() }
}

/// What the `Banner` slot draws after `frames` of `scenario`, sixty a second.
fn banner(scenario: HudScenario, frames: std::ops::RangeInclusive<u64>, look: &CustomFeed) -> Vec<UiNode> {
    let cell = CustomFeedCell::new();
    for frame in frames {
        let hud = Arc::new(scenario.state(frame, [SCREEN.width, SCREEN.height]));
        cell.set(CustomFeed { hud, screen: SCREEN, elapsed_s: frame as f32 / 60.0, ..look.clone() });
        cell.memory().frame(&cell.get());
    }
    let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
    let theme = CustomTheme::new(RadioFeedCell::default(), cell, Default::default());
    let mut component = theme.element(ElementId::Banner.slot(), &BuildCx::new(&skin)).expect("a component");
    component.layout(&LayoutCx::new(&skin, 0.0), Rect::SCREEN);
    let mut out = DrawList::new();
    component.build(&mut out);
    out.iter().cloned().collect()
}

fn words(nodes: &[UiNode]) -> Vec<String> {
    nodes.iter().filter_map(|node| node.text.as_deref().map(str::to_owned)).collect()
}

#[test]
fn each_camera_is_told_once_and_a_quick_second_one_strikes_the_same_card() {
    let first = shot(None, &frame(1, Some((312.0, true))), 10.0).unwrap();
    assert_eq!((first.kmh, first.passed, first.chained), (312.0, true, false));
    assert_eq!(shot(Some(first), &frame(1, Some((312.0, true))), 10.5), Some(first), "the same events again");
    assert_eq!(shot(Some(first), &frame(2, None), 10.6), Some(first), "a frame without a camera");
    let second = shot(Some(first), &frame(3, Some((347.0, true))), 11.0).unwrap();
    assert!(second.chained && second.kmh == 347.0);
    assert!(second.opacity(11.0, &Motion::FULL) > 0.99, "the card does not go away in between");
    let later = shot(Some(second), &frame(4, Some((200.0, true))), 20.0).unwrap();
    assert!(!later.chained, "the card had left");
    assert!(!later.up(20.01 + CARD_S) && later.opacity(30.0, &Motion::FULL) == 0.0);
}

#[test]
fn the_camera_flashes_again_once_the_card_stands() {
    let at = |age| second_flash(age, &Motion::FULL);
    assert_eq!(at(SECOND_S - 0.01), 0.0);
    assert_eq!(at(SECOND_S), 1.0);
    assert_eq!(at(SECOND_S + SECOND_FLASH_S), 0.0);
    assert_eq!(second_flash(SECOND_S, &Motion::REDUCED), 0.0);
}

#[test]
fn a_race_shows_the_speed_in_the_players_unit_and_no_second_line_of_it() {
    let (when, _) = CAMERAS[0];
    let metric = words(&banner(HudScenario::SpeedTrap, when - 1..=when + 30, &CustomFeed::default()));
    assert!(metric.contains(&"+312".to_owned()) && metric.contains(&"SPEED CAMERA".to_owned()), "{metric:?}");
    assert!(!metric.iter().any(|text| text.contains("+312 ")), "the race's own line stays away: {metric:?}");
    let look = CustomFeed { units: SpeedUnits::Imperial, ..CustomFeed::default() };
    let imperial = words(&banner(HudScenario::SpeedTrap, when - 1..=when + 30, &look));
    assert!(imperial.contains(&"+194".to_owned()), "{imperial:?}");
    let gone = words(&banner(HudScenario::SpeedTrap, when - 1..=when + 150, &CustomFeed::default()));
    assert!(!gone.contains(&"+312".to_owned()), "{gone:?}");
}

#[test]
fn a_miss_in_free_roam_says_so_with_the_speed() {
    let missed = words(&banner(HudScenario::CameraMiss, 170..=210, &CustomFeed::default()));
    assert!(missed.contains(&"128".to_owned()) && missed.contains(&"TOO SLOW!".to_owned()), "{missed:?}");
}

#[test]
fn it_stays_above_the_road_and_clear_of_the_mirror() {
    let (when, _) = CAMERAS[1];
    for (text_size, mirror) in [(0.8, false), (1.0, false), (1.3, false), (1.0, true)] {
        let settings = HudSettings { text_size, ..HudSettings::default() };
        let look = CustomFeed { settings, mirror, ..CustomFeed::default() };
        for frame in [when + 1, when + 7, when + 40] {
            let nodes = banner(HudScenario::SpeedTrap, when - 1..=frame, &look);
            let texts: Vec<_> = nodes.iter().filter(|node| node.text.is_some()).collect();
            assert!(!texts.is_empty());
            assert!(texts.iter().all(|node| node.world.w_axis.y < -40.0), "at text size {text_size}, mirror {mirror}");
        }
        let look = CustomFeed { screen: SCREEN, ..look };
        let top = strike::middle(&look, HEIGHT) - HEIGHT / 2.0;
        let mirror_foot = super::super::radar::down(&look, &look.frame());
        assert!(top >= mirror_foot, "{top} under {mirror_foot}");
    }
}
