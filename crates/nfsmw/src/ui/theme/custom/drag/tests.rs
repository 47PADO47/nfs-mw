//! Tests for the drag strip's instruments: how the lamps close as the revs near the window, the calls, the heat, and
//! when anything is drawn at all.

use std::sync::Arc;

use blackbox_ui::{BuildCx, DrawList, NodeKind, Skin, Theme, UiNode};

use super::calls::Calls;
use super::*;
use crate::hud::{HudState, HudTelemetry, RaceHud};
use crate::settings::hud::{HudPalette, HudSettings};
use crate::ui::present::Screen;
use crate::ui::theme::ElementId;
use crate::ui::theme::custom::tokens::{Colours, CustomLook, colours, skin};
use crate::ui::theme::custom::{CustomTheme, RadioFeedCell};

const WINDOW: DragWindow = DragWindow { good: 6000.0, perfect: 6500.0 };
const RED_LINE: f32 = 7000.0;
const C: Colours = Colours::BRIEF;

fn readout(potential: Option<DragShift>) -> DragReadout {
    DragReadout { heat: 0.0, potential, last: None, window: Some(WINDOW) }
}

/// A car in `gear` at `rpm` in a drag race, its gearbox saying `drag`.
fn racing(gear: i32, rpm: f32, drag: DragReadout) -> HudState {
    HudState {
        drag: true,
        gear,
        rpm,
        red_line: RED_LINE,
        max_rpm: 8000.0,
        race: Some(RaceHud { place: 1, racers: 2, lap: None, clock: 4.0, progress: 0.2, count: None }),
        telemetry: HudTelemetry { drag: Some(drag), ..HudTelemetry::default() },
        ..HudState::default()
    }
}

/// The nodes of `hud` at `now`, through `cell`, whose memory carries over between frames.
fn built(cell: &CustomFeedCell, hud: HudState, now: f32) -> Vec<UiNode> {
    let skin: Skin = skin(CustomLook { palette: HudPalette::Default, high_contrast: false }, [255, 200, 80, 255]);
    cell.set(CustomFeed {
        hud: Arc::new(hud),
        settings: HudSettings { opacity: 1.0, ..HudSettings::default() },
        screen: Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 },
        elapsed_s: now,
        delta_s: 1.0 / 60.0,
        ..CustomFeed::default()
    });
    let theme = CustomTheme::new(RadioFeedCell::default(), cell.clone(), Default::default());
    let mut drawn = theme.element(ElementId::DragInstruments.slot(), &BuildCx::new(&skin)).expect("the instruments");
    drawn.layout(&LayoutCx::new(&skin, 0.0), Rect::SCREEN);
    let mut out = DrawList::new();
    drawn.build(&mut out);
    out.iter().cloned().collect()
}

fn of_colour(nodes: &[UiNode], colour: [u8; 4]) -> usize {
    nodes.iter().filter(|node| node.colour == colour).count()
}

#[test]
fn the_lamps_close_on_the_middle_as_the_window_nears() {
    let lit = [3000.0, 5000.0, 5999.0, 6000.0, 6499.0, 6500.0, 8000.0].map(|rpm| lit_pairs(rpm, WINDOW));
    assert_eq!(lit, [0, 0, GOOD_PAIRS - 1, GOOD_PAIRS, PAIRS - 1, PAIRS, PAIRS]);
    let rising: Vec<usize> = (40..80).map(|rpm| lit_pairs(rpm as f32 * 100.0, WINDOW)).collect();
    assert!(rising.windows(2).all(|pair| pair[0] <= pair[1]), "{rising:?}");
}

#[test]
fn only_a_perfect_shift_or_too_many_revs_close_the_row() {
    let lamps_at = |rpm, verdict| lamps(readout(verdict), rpm, RED_LINE);
    assert_eq!(lamps_at(6600.0, Some(DragShift::Perfect)), (PAIRS, DragShift::Perfect));
    assert_eq!(lamps_at(7100.0, Some(DragShift::OverRev)), (PAIRS, DragShift::OverRev));
    assert_eq!(lamps_at(6600.0, Some(DragShift::Good)), (PAIRS - 1, DragShift::Good), "the gearbox decides");
    assert_eq!(lamps_at(6600.0, None).0, 0, "no verdict during a shift");
    let top = DragReadout { window: None, ..readout(None) };
    assert_eq!([6900.0, 7100.0].map(|rpm| lamps(top, rpm, RED_LINE).0), [0, PAIRS], "the top gear over-revs too");
}

#[test]
fn the_lit_lamps_have_the_verdicts_colour() {
    let count = |verdict, rpm, colour| {
        of_colour(&built(&CustomFeedCell::new(), racing(2, rpm, readout(Some(verdict))), 5.0), colour)
    };
    assert!(count(DragShift::Perfect, 6600.0, C.success) >= LAMPS);
    assert!(count(DragShift::Good, 6100.0, colours::POLICE) >= 2 * GOOD_PAIRS);
    assert_eq!(count(DragShift::Good, 6100.0, C.success), 0);
}

#[test]
fn a_shift_up_is_called_once_and_the_call_leaves() {
    let mut calls = Calls::default();
    let after = |verdict| DragReadout { last: Some(verdict), ..readout(None) };
    calls.update(&racing(1, 6600.0, readout(Some(DragShift::Perfect))), 1.0);
    assert_eq!(calls.up(1.0), None);
    calls.update(&racing(2, 5000.0, after(DragShift::Perfect)), 2.0);
    let (call, age) = calls.up(2.5).expect("a call");
    assert_eq!((call.verdict, age), (DragShift::Perfect, 0.5));
    calls.update(&racing(2, 5200.0, after(DragShift::Perfect)), 3.0);
    assert_eq!(calls.up(3.0).map(|(_, age)| age), Some(1.0), "the same call");
    calls.update(&racing(1, 5200.0, after(DragShift::Perfect)), 3.5);
    assert!(calls.up(2.0 + CALL_S).is_none(), "a shift down calls nothing, and the last call left");
    calls.update(&HudState::default(), 3.6);
    assert_eq!(calls, Calls::default(), "out of the drag race nothing is kept");
}

#[test]
fn the_call_and_the_heat_are_drawn_when_there_are_any() {
    let cell = CustomFeedCell::new();
    let words = |nodes: &[UiNode]| nodes.iter().filter(|node| node.text.is_some()).count();
    let cold = built(&cell, racing(1, 6600.0, readout(Some(DragShift::Perfect))), 1.0);
    assert_eq!(words(&cold), 0);
    built(&cell, racing(2, 5000.0, DragReadout { last: Some(DragShift::Perfect), ..readout(None) }), 1.1);
    let called = built(&cell, racing(2, 5000.0, DragReadout { last: Some(DragShift::Perfect), ..readout(None) }), 1.6);
    assert!(words(&called) > 0);
    let hot = built(&cell, racing(2, 5000.0, DragReadout { heat: 0.4, ..readout(None) }), 9.0);
    assert!(hot.len() > built(&cell, racing(2, 5000.0, readout(None)), 9.1).len(), "the heat bar");
}

#[test]
fn nothing_is_drawn_outside_a_drag_race() {
    let sprint = HudState { drag: false, ..racing(2, 6600.0, readout(Some(DragShift::Perfect))) };
    assert!(built(&CustomFeedCell::new(), sprint, 1.0).is_empty());
}

#[test]
fn the_lamps_come_with_the_go() {
    let counting = |count| {
        let state = racing(1, 6100.0, readout(None));
        HudState { race: state.race.map(|race| RaceHud { count, ..race }), ..state }
    };
    let cell = CustomFeedCell::new();
    for (now, count) in [(1.0, Count::Three), (2.0, Count::Two), (3.0, Count::One)] {
        assert!(built(&cell, counting(Some(count)), now).is_empty(), "{count:?}: no shift counts yet");
    }
    built(&cell, counting(Some(Count::Go)), 4.0);
    let go = built(&cell, counting(Some(Count::Go)), 4.5).len();
    assert!(go > LAMPS);
    assert_eq!(built(&cell, counting(None), 5.0).len(), go);
}

#[test]
fn a_soft_shade_lies_behind_the_lamps_and_the_call() {
    let is_shade = |node: &UiNode| matches!(node.kind, NodeKind::Image { texture: art::SHADE, .. });
    let shades = |nodes: &[UiNode]| nodes.iter().filter(|node| is_shade(node)).count();
    let cell = CustomFeedCell::new();
    let waiting = built(&cell, racing(1, 6600.0, readout(Some(DragShift::Perfect))), 1.0);
    assert_eq!(shades(&waiting), 1);
    assert!(waiting.first().is_some_and(is_shade), "behind the lamps");
    let after = DragReadout { last: Some(DragShift::Perfect), ..readout(None) };
    built(&cell, racing(2, 5000.0, after), 1.1);
    assert_eq!(shades(&built(&cell, racing(2, 5000.0, after), 1.6)), 2);
}
