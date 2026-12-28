//! Tests for free roam: the discovery chips' memory (nearest first, at most two, never twice), the chips' words and the
//! extras line.

use std::sync::Arc;

use blackbox_ui::{BuildCx, DrawList, LayoutCx, Rect, Theme};
use nfsmw_data::gameplay::RaceType;

use super::chips::chip_words;
use super::discovery::{Discovery, MAX_CHIPS, RADIUS_M};
use super::extras::ExtrasLine;
use crate::hud::{EntryPrompt, HudContext, HudState, NavMarker, NavMarkerKind};
use crate::ui::present::Screen;
use crate::ui::prompts::Prompt;
use crate::ui::theme::ElementId;
use crate::ui::theme::custom::tokens::{CustomLook, skin};
use crate::ui::theme::custom::{CustomFeed, CustomFeedCell, CustomTheme, RadioFeedCell};

const FADE: f32 = 0.25;

fn race(at: [f32; 2], event: &str) -> NavMarker {
    NavMarker { kind: NavMarkerKind::Race(RaceType::Sprint), position: at, name: Some(event.into()), discovered: true }
}

fn shop(at: [f32; 2]) -> NavMarker {
    NavMarker { kind: NavMarkerKind::AutoShop, position: at, name: None, discovered: true }
}

/// The names (or kinds) of the chips still staying.
fn staying(discovery: &Discovery) -> Vec<f32> {
    discovery.chips().iter().filter(|chip| chip.left.is_none()).map(|chip| chip.distance_m).collect()
}

#[test]
fn the_nearest_places_within_the_radius_come_up_at_most_two() {
    let markers =
        [race([100.0, 0.0], "1.1"), shop([50.0, 0.0]), race([200.0, 0.0], "1.2"), shop([RADIUS_M + 1.0, 0.0])];
    let mut discovery = Discovery::default();
    discovery.update(&markers, Some([0.0, 0.0]), false, 1.0, FADE);
    assert_eq!(staying(&discovery), vec![50.0, 100.0], "the nearest two, nearest first");
    assert_eq!(discovery.chips().len(), MAX_CHIPS);
}

#[test]
fn a_place_the_player_cannot_go_to_or_with_no_car_has_no_chip() {
    let locked = NavMarker { discovered: false, ..race([10.0, 0.0], "1.1") };
    let mut discovery = Discovery::default();
    discovery.update(&[locked], Some([0.0, 0.0]), false, 1.0, FADE);
    assert!(discovery.chips().is_empty(), "a locked race is not announced");
    discovery.update(&[shop([10.0, 0.0])], None, false, 2.0, FADE);
    assert!(discovery.chips().is_empty(), "no car, no distance");
}

#[test]
fn a_chip_follows_the_car_then_leaves_and_never_comes_back() {
    let markers = [shop([100.0, 0.0])];
    let mut discovery = Discovery::default();
    discovery.update(&markers, Some([0.0, 0.0]), false, 1.0, FADE);
    discovery.update(&markers, Some([40.0, 0.0]), false, 2.0, FADE);
    assert_eq!(staying(&discovery), vec![60.0], "the distance follows the car");
    // The car drives away: the chip leaves, fades out, and is gone.
    discovery.update(&markers, Some([1000.0, 0.0]), false, 3.0, FADE);
    assert_eq!(discovery.chips()[0].left, Some(3.0));
    discovery.update(&markers, Some([1000.0, 0.0]), false, 3.0 + FADE, FADE);
    assert!(discovery.chips().is_empty());
    // It comes back near: the place was announced already.
    discovery.update(&markers, Some([0.0, 0.0]), false, 10.0, FADE);
    assert!(discovery.chips().is_empty(), "a discovered place is never announced again");
}

#[test]
fn reaching_a_place_hands_over_to_the_entry_card_and_counts_as_announced() {
    let markers = [shop([20.0, 0.0])];
    let mut discovery = Discovery::default();
    discovery.update(&markers, Some([0.0, 0.0]), false, 1.0, FADE);
    discovery.update(&markers, Some([19.0, 0.0]), true, 2.0, FADE);
    assert!(staying(&discovery).is_empty(), "the entry card takes over");
    discovery.update(&markers, Some([0.0, 0.0]), false, 5.0, FADE);
    assert!(discovery.chips().is_empty());
}

#[test]
fn outside_free_roam_no_place_is_offered_so_the_chips_leave() {
    let markers = [shop([20.0, 0.0])];
    let mut discovery = Discovery::default();
    discovery.update(&markers, Some([0.0, 0.0]), false, 1.0, FADE);
    discovery.update(&[], Some([0.0, 0.0]), false, 2.0, FADE);
    assert!(staying(&discovery).is_empty());
}

#[test]
fn a_chip_says_a_races_type_or_that_a_place_is_near() {
    let mut discovery = Discovery::default();
    discovery.update(&[race([10.0, 0.0], "9.9.9"), shop([20.0, 0.0])], Some([0.0, 0.0]), false, 1.0, FADE);
    let words: Vec<(String, String)> = discovery.chips().iter().map(chip_words).collect();
    // No language table in the tests: the track reads as its event id.
    assert_eq!(words[0], ("Sprint".to_owned(), "9.9.9".to_owned()));
    assert_eq!(words[1], ("Nearby".to_owned(), "Auto shop".to_owned()));
}

#[test]
fn the_extras_line_shows_only_what_the_game_has() {
    assert!(ExtrasLine::of(&HudState::default()).is_empty(), "outside a career, no cash or bounty");
    let career = HudState { cash: Some(12500), career_bounty: Some(4500), ..HudState::default() };
    assert_eq!(ExtrasLine::of(&career), ExtrasLine { cash: Some(12500), bounty: Some(4500) });
    assert!(!ExtrasLine { cash: Some(0), bounty: None }.is_empty(), "no money is a value");
}

/// The words at the bottom centre `after` seconds in the state `arrived`, which came after its opposite.
fn letter_words(arrived: bool, after: f32, entry: Option<EntryPrompt>) -> Vec<String> {
    let cell = CustomFeedCell::new();
    let screen = Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 };
    for (now, message_arrived) in [(10.0, !arrived), (11.0, arrived), (11.0 + after, arrived)] {
        let context = HudContext { message_arrived, entry: entry.clone(), ..HudContext::default() };
        let hud = Arc::new(HudState { visible: true, context, ..HudState::default() });
        let inbox = Some(Prompt::Key("Tab".into()));
        cell.set(CustomFeed { hud, inbox, screen, elapsed_s: now, ..CustomFeed::default() });
        cell.memory().frame(&cell.get());
    }
    let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
    let theme = CustomTheme::new(RadioFeedCell::default(), cell, Default::default());
    let mut banner = theme.element(ElementId::Banner.slot(), &BuildCx::new(&skin)).expect("a component");
    banner.layout(&LayoutCx::new(&skin, 0.0), Rect::SCREEN);
    let mut out = DrawList::new();
    banner.build(&mut out);
    out.iter().filter_map(|node| node.text.as_deref().map(str::to_owned)).collect()
}

#[test]
fn a_new_message_shows_its_key_and_gives_way_to_a_places_prompt() {
    let up = letter_words(true, 1.0, None);
    for text in ["NEW MESSAGE", "READ"] {
        assert!(up.iter().any(|word| word == text), "{text} in {up:?}");
    }
    let gone = letter_words(false, 1.0, None);
    assert!(!gone.iter().any(|word| word == "NEW MESSAGE"), "{gone:?}");
    let place = EntryPrompt { title: "Shop".into(), line: "Closed".into(), action: None, opacity: 1.0 };
    let beside = letter_words(true, 1.0, Some(place));
    assert!(beside.iter().any(|word| word == "SHOP") && !beside.iter().any(|word| word == "NEW MESSAGE"), "{beside:?}");
}
