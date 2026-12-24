//! The vehicle condition chip (`docs/specs/custom-hud/modes.md` section 4), slot `VehicleCondition`, bottom-left: a
//! small chip that expands on a real warning. It is not a health bar.
//!
//! - **Hidden** while the car is sound, and for a car the simulation gives no condition.
//! - **Compact**: a car icon and `Damaged`, once the body passed [`LIGHT_DAMAGE`] or a tyre is down.
//! - **Expanded** on a warning (`VehicleCondition::warning`: a tyre punctured or blown, heavy body damage, the car
//!   disabled): the icon, the worst warning's label and, for a tyre, the wheel. It stays expanded while the warning
//!   holds and [`COLLAPSE_SECS`] after it clears.
//!
//! The icon and the label carry the state; the caution and critical colours only reinforce it. The disabled warning is a
//! safety message, drawn at no less than `SAFETY_OPACITY`. The memory of the last warning ([`ConditionMemory`]) lives in
//! the layouts' memory cell (`memory.rs`), since the component is rebuilt every frame.

use blackbox_ui::{Component, DEFAULT_Z, DrawList, LayoutCx, Rect};
use glam::Vec2;

use super::feed::{CustomFeed, CustomFeedCell};
use super::layout::{Anchor, HudBox};
use super::map::place;
use super::memory::Frame;
use super::mode::HudMode;
use super::notify::icon::icon;
use super::parts::{Card, Drawn, Parts, left};
use super::text::{Label, size};
use super::tokens::{Motion, SAFETY_OPACITY, keys};
use crate::hud::{ConditionWarning, TireCondition, VehicleCondition};
use crate::i18n::t;

/// The body damage from which the chip shows compact: a presentation threshold, not a game value.
pub const LIGHT_DAMAGE: f32 = 0.15;
/// How long the chip stays expanded after its warning clears, seconds.
pub const COLLAPSE_SECS: f32 = 4.0;

/// What the chip shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ChipState {
    #[default]
    Hidden,
    Compact,
    /// The warning, and for a tyre the wheel (front left, front right, rear left, rear right).
    Expanded {
        warning: ConditionWarning,
        wheel: Option<usize>,
    },
}

/// The last warning and when it last held, so the chip collapses only [`COLLAPSE_SECS`] after it cleared.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConditionMemory {
    last: Option<(ConditionWarning, Option<usize>, f32)>,
}

impl ConditionMemory {
    /// Takes the frame's condition at `now` and says what the chip shows.
    pub fn update(&mut self, condition: Option<&VehicleCondition>, now: f32) -> ChipState {
        let Some(condition) = condition else {
            self.last = None;
            return ChipState::Hidden;
        };
        if let Some(warning) = condition.warning() {
            let wheel = wheel_of(condition, warning);
            self.last = Some((warning, wheel, now));
            return ChipState::Expanded { warning, wheel };
        }
        if let Some((warning, wheel, at)) = self.last
            && now - at < COLLAPSE_SECS
        {
            return ChipState::Expanded { warning, wheel };
        }
        self.last = None;
        match reports(condition) {
            true => ChipState::Compact,
            false => ChipState::Hidden,
        }
    }
}

/// Whether a condition has anything to report, short of a warning: body damage past [`LIGHT_DAMAGE`], or a tyre down.
fn reports(condition: &VehicleCondition) -> bool {
    condition.damaged_tires() > 0 || condition.cosmetic.is_some_and(|level| level >= LIGHT_DAMAGE)
}

/// The wheel a tyre warning is about: the first wheel in that state.
fn wheel_of(condition: &VehicleCondition, warning: ConditionWarning) -> Option<usize> {
    let state = match warning {
        ConditionWarning::TireBlown => TireCondition::Blown,
        ConditionWarning::TirePunctured => TireCondition::Punctured,
        _ => return None,
    };
    condition.tires.iter().position(|tire| *tire == state)
}

/// The chip's label for a warning, with the wheel for a tyre.
pub fn warning_label(warning: ConditionWarning, wheel: Option<usize>) -> String {
    let label = match warning {
        ConditionWarning::Critical => t!("hud-condition-disabled"),
        ConditionWarning::TireBlown => t!("hud-condition-tire-blown"),
        ConditionWarning::TirePunctured => t!("hud-condition-tire-punctured"),
        ConditionWarning::HeavyDamage => t!("hud-condition-heavy-damage"),
    };
    let Some(wheel) = wheel.and_then(wheel_name) else { return label };
    format!("{label} \u{b7} {wheel}")
}

/// A wheel's name, in wheel order.
fn wheel_name(wheel: usize) -> Option<String> {
    match wheel {
        0 => Some(t!("hud-wheel-front-left")),
        1 => Some(t!("hud-wheel-front-right")),
        2 => Some(t!("hud-wheel-rear-left")),
        3 => Some(t!("hud-wheel-rear-right")),
        _ => None,
    }
}

/// The card at scale 1: its size compact and expanded, the icon's tab and the icon's side.
const COMPACT: (f32, f32) = (112.0, 22.0);
const EXPANDED: (f32, f32) = (206.0, 24.0);
const TAB: f32 = 28.0;
const ICON: f32 = 16.0;
/// What the chip takes of the bottom-left corner at scale 1 while it is up, for what stacks over it.
const TAKEN: f32 = EXPANDED.1 + 6.0;

/// How much of the bottom-left corner the chip takes in `state`, at scale 1.
pub fn taken(state: ChipState) -> f32 {
    match state {
        ChipState::Hidden => 0.0,
        ChipState::Compact | ChipState::Expanded { .. } => TAKEN,
    }
}

/// The Custom `VehicleCondition` component. Built per resolve from the shared feed; its memory is the feed cell's.
pub struct ConditionChip {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl ConditionChip {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for ConditionChip {
    /// The chip places itself in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        let frame = self.feed.memory().frame(&feed);
        self.drawn = draw(&feed, &frame, cx);
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The chip of the frame, above the corner minimap when that is up.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let fade = frame.opacity(|mode| mode != HudMode::Hidden, &Motion::for_settings(&feed.settings));
    if fade <= 0.0 {
        return Drawn::default();
    }
    let area = place::cleared(HudBox::new(feed.screen, feed.settings.scale), &feed.settings);
    let mut parts = Parts::new(cx, area, &feed.settings);
    parts.fade(fade);
    let (size, solid, words) = match frame.condition {
        ChipState::Hidden => return Drawn::default(),
        ChipState::Compact => (COMPACT, false, t!("hud-condition-damaged")),
        ChipState::Expanded { warning, wheel } => {
            (EXPANDED, warning == ConditionWarning::Critical, warning_label(warning, wheel))
        }
    };
    if solid {
        parts.at_least(SAFETY_OPACITY);
    }
    let key = match solid {
        true => keys::CRITICAL,
        false => keys::CAUTION,
    };
    let rect = parts.place(Anchor::BottomLeft, (0.0, 0.0), (size.0, size.1 * feed.settings.text_size));
    let faces = parts.card(rect, Card { tab: TAB, key, solid, z: DEFAULT_Z });
    let side = ICON * parts.scale();
    let at = Rect::new(faces.tab.x, faces.tab.y - 0.05 * side, side, side);
    match frame.condition {
        ChipState::Expanded { warning: ConditionWarning::TireBlown | ConditionWarning::TirePunctured, .. } => {
            let ink = parts.colour(faces.icon, 1.0);
            parts.push(icon("tyre", at, ink, DEFAULT_Z - 0.1));
        }
        _ => parts.stroke(car_outline(at), 1.5, faces.icon),
    }
    let label = Label::display(words.to_uppercase(), size::NOTIFICATION_TITLE).justify(left());
    let label = parts.fitted(label, faces.text.w);
    parts.text(label, faces.text);
    parts.finish()
}

/// A car seen from the side, as a closed outline in `rect`: the body, then the cabin.
pub fn car_outline(rect: Rect) -> Vec<Vec2> {
    let at = |u: f32, v: f32| Vec2::new(rect.min_x() + u * rect.w, rect.min_y() + v * rect.h);
    vec![
        at(0.05, 0.85),
        at(0.05, 0.55),
        at(0.25, 0.5),
        at(0.38, 0.25),
        at(0.68, 0.25),
        at(0.8, 0.5),
        at(0.95, 0.55),
        at(0.95, 0.85),
        at(0.05, 0.85),
    ]
}

#[cfg(test)]
#[path = "condition_tests.rs"]
mod tests;
