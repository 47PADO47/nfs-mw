//! Tests for the takedown card: the rhythm it shares with the original's line, the combo, and what it stays clear of.

use std::sync::Arc;

use blackbox_pursuit::EndReason;
use blackbox_ui::{BuildCx, DrawList, LayoutCx, Theme, UiNode};

use super::*;
use crate::devtools::hud_scenarios::HudScenario;
use crate::hud::{HudState, PursuitEndCard};
use crate::settings::hud::HudSettings;
use crate::ui::present::Screen;
use crate::ui::theme::ElementId;
use crate::ui::theme::custom::strike::CARD_S;
use crate::ui::theme::custom::tokens::{CustomLook, skin};
use crate::ui::theme::custom::{CustomFeed, CustomFeedCell, CustomTheme, RadioFeedCell};

const SCREEN: Screen = Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 };

fn message(serial: u32, combo: u32) -> Message {
    let wreck = Wreck { car: "Civic Cruiser".into(), bounty: 2_500 * combo, combo };
    Message::takedown(serial, "Civic Cruiser\nCombo Bounty", wreck)
}

fn chase(message: Option<Message>, wrecked: u32) -> HudState {
    let mut state = HudScenario::PursuitActive.state(5, [1920.0, 1080.0]);
    state.pursuit.as_mut().expect("a chase").cops_destroyed = wrecked;
    HudState { message, ..state }
}

/// The total a frame tells: the state's, as one that came up at its first second.
fn total(state: &HudState, now: f32) -> Option<(u32, f32)> {
    state.total_bounty.map(|total| (total, now - 1.0))
}

/// What `slot` draws after the frames of `states`, each its time in seconds and what the HUD shows then.
fn drawn(slot: ElementId, states: &[(f32, HudState)], settings: &HudSettings) -> Vec<UiNode> {
    let cell = CustomFeedCell::new();
    for (now, state) in states {
        cell.set(CustomFeed {
            hud: Arc::new(state.clone()),
            settings: *settings,
            screen: SCREEN,
            elapsed_s: *now,
            total_bounty: total(state, *now),
            ..CustomFeed::default()
        });
        cell.memory().frame(&cell.get());
    }
    let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
    let theme = CustomTheme::new(RadioFeedCell::default(), cell, Default::default());
    let mut component = theme.element(slot.slot(), &BuildCx::new(&skin)).expect("a component");
    component.layout(&LayoutCx::new(&skin, 0.0), Rect::SCREEN);
    let mut out = DrawList::new();
    component.build(&mut out);
    out.iter().cloned().collect()
}

fn words(nodes: &[UiNode]) -> Vec<String> {
    nodes.iter().filter_map(|node| node.text.as_deref().map(str::to_owned)).collect()
}

fn height_of(nodes: &[UiNode], text: &str) -> f32 {
    let node = nodes.iter().find(|node| node.text.as_deref() == Some(text));
    node.unwrap_or_else(|| panic!("{text} is drawn")).world.y_axis.y.abs()
}

#[test]
fn it_is_on_screen_at_once_and_leaves_when_the_originals_line_does() {
    let at = |age| pose(age, 1, false, &Motion::FULL);
    assert!(at(0.0).opacity > 0.3, "seen on its first frame");
    assert_eq!(at(0.04).opacity, 1.0);
    assert!(at(0.0).size > 1.7, "it falls from large");
    assert!((at(FALL_S).size - 1.0).abs() < 1e-4, "and has landed after a tenth of a second");
    for age in [0.35, 1.0, 2.2] {
        assert_eq!(at(age), Pose { opacity: 1.0, size: 1.0, shake: (0.0, 0.0), flash: 0.0, slashes: 1.0 });
    }
    assert!((at(2.31).opacity - 0.5).abs() < 0.01);
    assert_eq!(at(CARD_S).opacity, 0.0);
}

#[test]
fn each_wreck_of_a_combo_hits_harder() {
    let falls = [1, 2, 3].map(|combo| pose(0.02, combo, combo > 1, &Motion::FULL).size);
    assert!(falls[0] < falls[1] && falls[1] < falls[2]);
    let furthest = |combo| {
        let shakes = (0..60).map(|i| pose(i as f32 * 0.005, combo, combo > 1, &Motion::FULL).shake.0.abs());
        shakes.fold(0.0, f32::max)
    };
    assert!(furthest(1) < furthest(2) && furthest(2) < furthest(3));
}

#[test]
fn without_motion_it_only_fades() {
    for age in [0.0, 0.05, 0.1, 0.2, 1.0] {
        let still = pose(age, 3, false, &Motion::REDUCED);
        assert_eq!((still.size, still.shake, still.flash), (1.0, (0.0, 0.0), 0.0));
    }
    assert_eq!(pose(0.0, 1, false, &Motion::REDUCED).opacity, 0.0);
    assert_eq!(pose(0.2, 1, false, &Motion::REDUCED).opacity, 1.0);
}

#[test]
fn a_second_wreck_strikes_the_card_that_is_up() {
    let first = hit(None, Some(&message(1, 1)), 10.0);
    assert_eq!(first, Some(Hit { serial: 1, since: 10.0, chained: false }));
    assert_eq!(hit(first, Some(&message(1, 1)), 10.5), first, "the same wreck");
    let second = hit(first, Some(&message(2, 2)), 11.0);
    assert_eq!(second, Some(Hit { serial: 2, since: 11.0, chained: true }));
    assert_eq!(pose(0.0, 2, true, &Motion::FULL).opacity, 1.0, "the card does not go away in between");
    assert_eq!(hit(second, Some(&Message::new(3, "Lap 2")), 11.5), None, "a race line takes its place");
    assert_eq!(hit(second, None, 14.0), None);
}

#[test]
fn it_says_the_car_and_the_bounty_and_the_multiplier_only_in_a_combo() {
    let shown = |combo| {
        let frames =
            [(1.0, chase(None, 1)), (1.1, chase(Some(message(1, combo)), 2)), (1.6, chase(Some(message(1, combo)), 2))];
        words(&drawn(ElementId::Banner, &frames, &HudSettings::default()))
    };
    let single = shown(1);
    assert!(single.contains(&"CIVIC CRUISER".to_owned()) && single.contains(&"+2,500".to_owned()), "{single:?}");
    assert!(!single.iter().any(|text| text.starts_with('x')), "no combo for one wreck: {single:?}");
    let triple = shown(3);
    assert!(triple.contains(&"+7,500".to_owned()) && triple.contains(&"x3".to_owned()), "{triple:?}");
}

#[test]
fn it_stays_above_the_road_at_every_text_size() {
    for text_size in [0.8, 1.0, 1.3] {
        let settings = HudSettings { text_size, ..HudSettings::default() };
        for age in [0.0, 0.05, 0.12, 0.6] {
            let frames = [(1.0, chase(Some(message(1, 3)), 2)), (1.0 + age, chase(Some(message(1, 3)), 2))];
            for node in drawn(ElementId::Banner, &frames, &settings).iter().filter(|node| node.text.is_some()) {
                assert!(node.world.w_axis.y < -60.0, "{:?} at {}", node.text, node.world.w_axis.y);
            }
        }
    }
}

#[test]
fn the_wrecked_count_in_the_panel_jumps_with_it() {
    let settings = HudSettings::default();
    let rest = drawn(ElementId::PursuitMeter, &[(1.0, chase(None, 7)), (9.0, chase(None, 7))], &settings);
    let struck = [(1.0, chase(None, 6)), (9.0, chase(Some(message(1, 1)), 7)), (9.03, chase(Some(message(1, 1)), 7))];
    let struck = drawn(ElementId::PursuitMeter, &struck, &settings);
    assert!(height_of(&struck, "7") > 1.2 * height_of(&rest, "7"));
}

#[test]
fn a_bust_tells_the_total_bounty_and_the_escape_card_has_it_itself() {
    let shown = |state: HudState| {
        let state = HudState { total_bounty: Some(34_150), ..state };
        words(&drawn(ElementId::Banner, &[(1.0, state.clone()), (1.5, state)], &HudSettings::default()))
    };
    let busted = shown(chase(None, 1));
    assert_eq!(busted.iter().filter(|word| *word == "TOTAL BOUNTY: 34,150").count(), 1, "{busted:?}");
    let mut away = chase(None, 1);
    let end = PursuitEndCard { reason: EndReason::Evaded, cops_destroyed: 1, secs: 75.0, since_end: 0.5 };
    away.context.pursuit_end = Some(end);
    let away = shown(away);
    assert!(away.iter().all(|word| word != "TOTAL BOUNTY: 34,150"), "{away:?}");
    assert!(away.iter().any(|word| word.contains("Total 34,150") || word.contains("TOTAL 34,150")), "{away:?}");
}
