//! Tests for the Speedbreaker's bar and for the HUD that makes way for it.

use std::sync::Arc;

use blackbox_ui::{BuildCx, NodeKind, Theme, UiNode};

use super::super::tokens::{CustomLook, skin};
use super::super::{CustomTheme, RadioFeedCell};
use super::*;
use crate::devtools::hud_scenarios::HudScenario;
use crate::hud::HudState;
use crate::settings::hud::HudSettings;
use crate::ui::present::Screen;
use crate::ui::theme::ElementId;

const SCREEN: Screen = Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 };
const FRAME_S: f32 = 1.0 / 60.0;

/// A HUD on its frame clock, the Speedbreaker held as each frame says.
struct Hud {
    cell: CustomFeedCell,
    now: f32,
}

impl Hud {
    fn new() -> Self {
        Self { cell: CustomFeedCell::new(), now: 0.0 }
    }

    /// Runs `state` for `frames` frames.
    fn run(&mut self, state: &HudState, frames: usize) {
        for _ in 0..frames {
            self.now += FRAME_S;
            self.cell.set(CustomFeed {
                hud: Arc::new(state.clone()),
                settings: HudSettings { opacity: 1.0, ..HudSettings::default() },
                screen: SCREEN,
                elapsed_s: self.now,
                delta_s: FRAME_S,
                ..CustomFeed::default()
            });
            self.cell.get();
        }
    }

    /// What `slot` draws on the last frame that can be seen.
    fn seen(&self, slot: ElementId) -> Vec<UiNode> {
        let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
        let theme = CustomTheme::new(RadioFeedCell::default(), self.cell.clone(), Default::default());
        let mut drawn = theme.element(slot.slot(), &BuildCx::new(&skin)).expect("a component");
        drawn.layout(&LayoutCx::new(&skin, 0.0), Rect::SCREEN);
        let mut out = DrawList::new();
        drawn.build(&mut out);
        let seen = |node: &&UiNode| {
            node.colour[3] > 0 && node.corner_colours.is_none_or(|corners| corners.iter().any(|colour| colour[3] > 0))
        };
        out.iter().filter(seen).cloned().collect()
    }
}

fn with(state: HudState, active: bool, charge: f32) -> HudState {
    HudState { speedbreaker_active: active, speedbreaker: charge, ..state }
}

fn chase(active: bool, charge: f32) -> HudState {
    with(HudScenario::PursuitActive.state(5, [1920.0, 1080.0]), active, charge)
}

#[test]
fn the_hud_makes_way_in_the_time_the_original_takes() {
    let mut level = 0.0;
    for _ in 0..18 {
        level = step(level, true, FRAME_S);
    }
    assert!((level - 0.5).abs() < 1e-3, "half way after 300 ms");
    assert_eq!(step(level, true, 1.0), 1.0);
    assert_eq!(step(level, false, 1.0), 0.0);
}

#[test]
fn a_quick_tap_turns_round_without_a_jump() {
    let mut level = 0.0;
    for frame in 0..120 {
        let next = step(level, frame / 4 % 2 == 0, FRAME_S);
        assert!((next - level).abs() <= FRAME_S / FADE_S + 1e-6);
        level = next;
        assert!(level < 0.15, "tapping never takes the HUD away");
    }
}

#[test]
fn everything_of_the_hud_leaves_for_the_bar_and_comes_back() {
    let slots = [ElementId::Speedometer, ElementId::PursuitMeter, ElementId::Minimap];
    let mut hud = Hud::new();
    hud.run(&chase(false, 0.8), 30);
    assert!(hud.seen(ElementId::Speedbreaker).is_empty(), "no bar while the Speedbreaker rests");
    for slot in slots {
        assert!(!hud.seen(slot).is_empty(), "{slot:?} is up");
    }
    hud.run(&chase(true, 0.8), 40);
    assert!(!hud.seen(ElementId::Speedbreaker).is_empty());
    for slot in slots {
        assert!(hud.seen(slot).is_empty(), "{slot:?} has gone");
    }
    hud.run(&chase(false, 0.4), 40);
    assert!(hud.seen(ElementId::Speedbreaker).is_empty());
    for slot in slots {
        assert!(!hud.seen(slot).is_empty(), "{slot:?} is back");
    }
}

#[test]
fn the_race_panels_and_the_messages_leave_too_but_a_drag_race_keeps_its_messages() {
    let slots = [ElementId::RaceStatus, ElementId::Leaderboard, ElementId::Banner];
    let message = crate::hud::Message::takedown(1, "Civic Cruiser\nCombo Bounty: 500");
    let racing = |drag| {
        let state = HudScenario::Racing.state(5, [1920.0, 1080.0]);
        with(HudState { drag, message: Some(message.clone()), ..state }, true, 0.8)
    };
    let mut hud = Hud::new();
    hud.run(&racing(false), 40);
    for slot in slots {
        assert!(hud.seen(slot).is_empty(), "{slot:?} has gone");
    }
    let mut hud = Hud::new();
    hud.run(&racing(true), 40);
    assert!(hud.seen(ElementId::RaceStatus).is_empty());
    assert!(!hud.seen(ElementId::Banner).is_empty(), "the drag package's message group does not fade");
}

/// The furthest the solid pieces of `nodes` reach to the right in a colour of the fill's hue.
fn fill_end(nodes: &[UiNode], hue: [u8; 3]) -> f32 {
    let fill = nodes.iter().filter(|node| matches!(node.kind, NodeKind::Image { texture: 0, .. }));
    let fill = fill.filter(|node| node.colour[..3] == hue);
    fill.map(|node| node.world.w_axis.x + node.world.x_axis.x / 2.0).fold(f32::MIN, f32::max)
}

#[test]
fn the_bar_runs_down_and_warns_at_the_end() {
    let hue = |key: &str| {
        let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
        let [r, g, b, _] = skin.colour(key).expect("a token");
        [r, g, b]
    };
    let shown = |charge| {
        let mut hud = Hud::new();
        hud.run(&chase(true, charge), 40);
        hud.seen(ElementId::Speedbreaker)
    };
    let (full, half) = (shown(1.0), shown(0.5));
    let own = hue(keys::SPEEDBREAKER);
    assert!(fill_end(&full, own) > fill_end(&half, own) + 50.0);
    assert_eq!(fill_end(&half, hue(keys::DANGER)), f32::MIN, "no warning yet");
    assert!(fill_end(&shown(0.2), hue(keys::DANGER)) > f32::MIN);
}

#[test]
fn the_bar_stands_clear_of_the_chases_bars() {
    // The top and the bottom of the bottom centre's pieces, within `reach` of the middle.
    let extent = |nodes: Vec<UiNode>| {
        let low = nodes.iter().filter(|node| node.world.w_axis.x.abs() < 150.0 && node.world.w_axis.y > 100.0);
        let solid = low.filter(|node| matches!(node.kind, NodeKind::Image { texture: 0, .. }));
        solid.fold((f32::MAX, f32::MIN), |(top, bottom), node| {
            let half = node.world.y_axis.y.abs() / 2.0;
            (top.min(node.world.w_axis.y - half), bottom.max(node.world.w_axis.y + half))
        })
    };
    let mut hud = Hud::new();
    hud.run(&chase(true, 0.8), 40);
    let bar = extent(hud.seen(ElementId::Speedbreaker));
    for scenario in [HudScenario::PursuitActive, HudScenario::Cooldown] {
        let mut state = scenario.state(5, [1920.0, 1080.0]);
        if let Some(chase) = &mut state.pursuit {
            chase.hiding = None;
        }
        let mut hud = Hud::new();
        hud.run(&state, 30);
        let chase = extent(hud.seen(ElementId::PursuitMeter));
        assert!(bar.1 < chase.0, "{scenario}: {bar:?} over {chase:?}");
    }
}
