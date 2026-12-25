//! Tests for the cluster as drawn: what it writes, the rev row's colours, the charges, the parts per state and the place in
//! the content box. They build the cluster through the theme's `Speedometer` slot from a feed set by
//! hand, with no game data and no GPU.

use std::sync::Arc;

use blackbox_ui::{BuildCx, DrawList, LayoutCx, NodeKind, Rect, Skin, Theme, UiNode};

use super::super::tokens::{Colours, CustomLook, skin};
use super::super::{CustomFeed, CustomFeedCell, CustomTheme, RadioFeedCell};
use super::revs::{SEGMENTS, TICK};
use crate::hud::{HudState, HudTelemetry, TireCondition, VehicleCondition};
use crate::settings::hud::{HudPalette, HudSettings};
use crate::settings::{SpeedUnits, Transmission};
use crate::ui::present::Screen;
use crate::ui::theme::ElementId;

const SCREEN: Screen = Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 };
const GOLD: [u8; 4] = [255, 200, 80, 255];
const C: Colours = Colours::BRIEF;
fn token_skin(high_contrast: bool) -> Skin {
    skin(CustomLook { palette: HudPalette::Default, high_contrast }, GOLD)
}

/// Full opacity, so the colours are the tokens' own.
fn opaque() -> HudSettings {
    HudSettings { opacity: 1.0, ..HudSettings::default() }
}

fn feed(hud: HudState, settings: HudSettings, elapsed: f32) -> CustomFeed {
    CustomFeed {
        hud: Arc::new(hud),
        settings,
        screen: SCREEN,
        elapsed_s: elapsed,
        delta_s: 1.0 / 60.0,
        ..CustomFeed::default()
    }
}

/// The nodes the cluster builds for `feed` through `cell` (whose memory carries over between calls).
fn built_in(cell: &CustomFeedCell, feed: CustomFeed) -> Vec<UiNode> {
    let skin = token_skin(feed.settings.high_contrast);
    cell.set(feed);
    let theme = CustomTheme::new(RadioFeedCell::default(), cell.clone(), Default::default());
    let mut cluster = theme.element(ElementId::Speedometer.slot(), &BuildCx::new(&skin)).expect("the cluster");
    cluster.layout(&LayoutCx::new(&skin, 0.0), Rect::SCREEN);
    let mut out = DrawList::new();
    cluster.build(&mut out);
    out.iter().cloned().collect()
}

/// The nodes of one frame of `hud` from a fresh cell.
fn built(hud: HudState, settings: HudSettings) -> Vec<UiNode> {
    built_in(&CustomFeedCell::new(), feed(hud, settings, 0.0))
}

/// The texts in the order drawn, each once: a text over the world has its shadow drawn first.
fn texts(nodes: &[UiNode]) -> Vec<&str> {
    let mut texts: Vec<&str> = nodes.iter().filter_map(|node| node.text.as_deref()).collect();
    texts.dedup();
    texts
}

/// The node of `text` itself, over its shadow.
fn text<'a>(nodes: &'a [UiNode], text: &str) -> &'a UiNode {
    nodes.iter().rev().find(|node| node.text.as_deref() == Some(text)).unwrap_or_else(|| panic!("no {text:?} drawn"))
}

/// The ticks of the rev row in order: the only pieces the row's own width across (their soft sides are pieces of their own).
fn segments(nodes: &[UiNode]) -> Vec<&UiNode> {
    let core = TICK - 1.2..TICK + 0.01;
    let across = |node: &UiNode| {
        let [x, y] = [node.world.x_axis, node.world.y_axis].map(|axis| axis.truncate().length());
        x.min(y)
    };
    let even = |node: &UiNode| node.corner_colours.is_none_or(|corners| corners.iter().all(|c| *c == corners[0]));
    let plain = |node: &UiNode| even(node) && matches!(node.kind, NodeKind::Image { texture: 0, .. });
    nodes.iter().filter(|node| plain(node) && core.contains(&across(node))).collect()
}

fn cruising() -> HudState {
    HudState {
        speed: 30.0,
        rpm: 4000.0,
        gear: 3,
        has_nos: true,
        nos: 0.6,
        has_turbo: true,
        boost_psi: 9.0,
        speedbreaker: 0.4,
        ..HudState::default()
    }
}

/// An engine at `rpm` of 8000 that shifts at 6000 and turns red at 7000.
fn revving(rpm: f32) -> HudState {
    HudState {
        rpm,
        max_rpm: 8000.0,
        red_line: 7000.0,
        telemetry: HudTelemetry { shift_up_rpm: Some(6000.0), ..HudTelemetry::default() },
        ..HudState::default()
    }
}

#[test]
fn every_state_draws_its_parts() {
    let count = |hud, settings| built(hud, settings).len();
    let idle = count(HudState::default(), opaque());
    let cruise = count(cruising(), opaque());
    assert!(cruise > idle, "the nitrous");
    let cue = count(HudState { shift_light: true, ..cruising() }, opaque());
    assert!(cue != cruise, "the shift cue lights the gear");
    let tires = [TireCondition::Sound, TireCondition::Punctured, TireCondition::Blown, TireCondition::Sound];
    let condition = Some(VehicleCondition { tires, ..VehicleCondition::default() });
    let advanced = HudSettings { advanced_telemetry: true, ..opaque() };
    let known = count(HudState { condition, ..cruising() }, advanced);
    let unknown = count(cruising(), advanced);
    assert!(cruise < unknown && unknown < known, "the advanced row, and the tyres once they are known");
    let contrast = HudSettings { high_contrast: true, ..opaque() };
    assert!(count(HudState::default(), contrast) > 0);
}

#[test]
fn the_cluster_shows_the_digits_the_unit_and_the_gear() {
    let metric = HudState { speed: 83.2, use_mph: false, gear: 4, ..HudState::default() };
    let nodes = built(metric.clone(), opaque());
    assert_eq!(texts(&nodes), ["299", "KM/H", "4"], "the digits and the unit, then the gear");
    let imperial = HudState { use_mph: true, ..metric };
    let cell = CustomFeedCell::new();
    let nodes = built_in(&cell, CustomFeed { units: SpeedUnits::Imperial, ..feed(imperial, opaque(), 0.0) });
    assert_eq!(&texts(&nodes)[..2], ["186", "MPH"]);
    let reverse = built(HudState { gear: -1, ..HudState::default() }, opaque());
    assert_eq!(texts(&reverse)[2], "R");
}

#[test]
fn a_car_without_nitrous_has_no_bar_for_it() {
    let ice = |hud: HudState| built(hud, opaque()).iter().filter(|node| node.colour[..3] == C.nitrous[..3]).count();
    assert_eq!(ice(HudState::default()), 0);
    assert!(ice(cruising()) > 0);
}

#[test]
fn the_rev_row_is_white_and_red_past_the_red_line() {
    let nodes = built(revving(8000.0), opaque());
    let row = segments(&nodes);
    assert_eq!(row.len(), SEGMENTS);
    assert_eq!(row[0].colour, C.text, "it starts white");
    assert_eq!(row[SEGMENTS - 1].colour, C.danger, "red past the red line");
    let long =
        |index: usize| row[index].world.y_axis.truncate().length().max(row[index].world.x_axis.truncate().length());
    assert!(long(SEGMENTS - 1) > long(SEGMENTS / 2) && long(SEGMENTS / 2) > long(0), "and the ticks grow");
}

#[test]
fn the_revs_glide_to_new_ones_while_the_digits_jump() {
    let cell = CustomFeedCell::new();
    let lit = |nodes: &[UiNode]| segments(nodes).iter().filter(|node| node.colour[3] == 255).count();
    built_in(&cell, feed(revving(0.0), opaque(), 0.0));
    let on_the_way = built_in(&cell, feed(HudState { speed: 50.0, ..revving(8000.0) }, opaque(), 1.0 / 60.0));
    assert_eq!(texts(&on_the_way)[0], "180", "the digits are the raw speed");
    assert!(lit(&on_the_way) < SEGMENTS, "one frame in, the bar is still on its way");
    let mut settled = Vec::new();
    for frame in 2..40 {
        settled = built_in(&cell, feed(revving(8000.0), opaque(), frame as f32 / 60.0));
    }
    assert_eq!(lit(&settled), SEGMENTS);
}

#[test]
fn the_shift_cue_turns_the_gear_tile_red_and_shifting_dims_it() {
    let red = |hud: HudState| {
        let nodes = built(HudState { gear: 2, ..hud }, opaque());
        let row = segments(&nodes).len();
        nodes.iter().filter(|node| node.colour == C.danger).count() * usize::from(row > 0)
    };
    let calm = red(HudState::default());
    assert!(red(HudState { shift_light: true, ..HudState::default() }) > calm, "the tile is red for the cue");
    let gear = |hud: HudState| text(&built(HudState { gear: 2, ..hud }, opaque()), "2").colour;
    let shifting = gear(HudState { shifting: true, ..HudState::default() });
    assert_eq!(shifting[3], (255.0_f32 * super::speed::SHIFTING_ALPHA).round() as u8, "dimmed while shifting");
}

#[test]
fn a_manual_box_past_the_shift_point_cues_and_an_automatic_one_does_not() {
    let glow = |transmission| {
        let hud = HudState { gear: 2, ..revving(6500.0) };
        let feed = CustomFeed { transmission, ..feed(hud, opaque(), 0.0) };
        built_in(&CustomFeedCell::new(), feed).iter().filter(|node| node.colour == C.danger).count()
    };
    assert!(glow(Transmission::Manual) > glow(Transmission::Automatic));
}

#[test]
fn the_cluster_sits_in_the_bottom_right_of_the_content_box() {
    // 1080p is 16:9: the box is the window, 853.3 units wide; the safe inset is 3.5% of 480.
    let nodes = built(HudState::default(), opaque());
    let inset = 0.035 * 480.0;
    let (edge, foot) = (480.0 * 16.0 / 9.0 / 2.0 - inset, 240.0 - inset);
    for tick in segments(&nodes) {
        let at = tick.world.w_axis;
        assert!(at.x < edge && at.x > edge - 190.0, "in the right corner: {at}");
        assert!(at.y < foot && at.y > foot - 130.0, "above the safe area's foot: {at}");
    }
}
