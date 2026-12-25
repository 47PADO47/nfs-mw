//! The free-roam extras (`[custom_hud] free_roam_extras`, on in the Advanced preset): the career's cash and the bounty, as
//! one line under the route's (`map/cue.rs`, which says how far the route's end is). Each value shows only when the
//! game has it: outside a career there is none. Drawn in the `BountyRow` slot, whose Original row belongs to the pursuit
//! board; in a chase the bounty is the pursuit panel's.

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::super::feed::{CustomFeed, CustomFeedCell};
use super::super::layout::Anchor;
use super::super::map::cue;
use super::super::memory::Frame;
use super::super::mode::HudMode;
use super::super::parts::{Drawn, Parts, edges, left};
use super::super::text::{Label, size};
use super::super::tokens::Motion;
use super::super::words::grouped;
use super::{EXTRAS_HEIGHT, GAP};
use crate::hud::HudState;
use crate::i18n::t;

/// The most room the line may take at scale 1, and the gap between its values.
const WIDTH: f32 = 260.0;
const VALUE_GAP: f32 = 12.0;
/// The room at both ends of the line's panel.
const PAD: f32 = 9.0;

/// The cash's size at scale 1.
const CASH_SIZE: f32 = 15.0;

/// The values of the line, each present only when the game has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExtrasLine {
    pub cash: Option<u32>,
    pub bounty: Option<u32>,
}

impl ExtrasLine {
    /// The line of `hud`.
    pub fn of(hud: &HudState) -> Self {
        Self { cash: hud.cash, bounty: hud.career_bounty }
    }

    pub fn is_empty(&self) -> bool {
        self.cash.is_none() && self.bounty.is_none()
    }
}

/// How much of the top-left column the line takes on this frame, at scale 1.
pub fn taken(feed: &CustomFeed) -> f32 {
    match feed.settings.free_roam_extras && !ExtrasLine::of(&feed.hud).is_empty() {
        true => EXTRAS_HEIGHT * feed.settings.text_size + GAP,
        false => 0.0,
    }
}

/// The Custom `BountyRow` component: the extras line in free roam.
pub struct Extras {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl Extras {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for Extras {
    /// The line places itself in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        let frame = self.feed.memory().frame(&feed);
        self.drawn = draw(&feed, &frame, cx);
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The line of the frame: in free roam, with the option on and a value to show. The cash is large, the bounty beside it.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let line = ExtrasLine::of(&feed.hud);
    if !feed.settings.free_roam_extras || line.is_empty() {
        return Drawn::default();
    }
    let fade = frame.opacity(|mode| mode == HudMode::FreeRoam, &Motion::for_settings(&feed.settings));
    if fade <= 0.0 {
        return Drawn::default();
    }
    let mut parts = Parts::new(cx, feed.frame(), &feed.settings);
    parts.fade(fade);
    let size = (WIDTH, EXTRAS_HEIGHT * feed.settings.text_size);
    let rect = parts.place(Anchor::TopLeft, (0.0, cue::taken(&feed.hud)), size);
    let cash = line.cash.map(|cash| Label::stencil(t!("hud-extras-cash", cash = grouped(cash)), CASH_SIZE));
    let bounty = line.bounty.map(|bounty| t!("hud-extras-bounty", bounty = grouped(bounty)).to_uppercase());
    let bounty = bounty.map(|text| Label::heading(text, size::NOTIFICATION_LINE));
    let labels: Vec<Label> = [cash, bounty].into_iter().flatten().map(|label| label.justify(left())).collect();
    let gap = VALUE_GAP * parts.scale();
    let length = labels.iter().map(|label| parts.width(label) + gap).sum::<f32>() - gap;
    let pad = PAD * parts.scale();
    parts.panel(edges(rect.min_x(), rect.min_y(), rect.min_x() + length + 2.0 * pad, rect.max_y()));
    let mut x = rect.min_x() + pad;
    for label in labels {
        let width = parts.width(&label);
        parts.text(label, edges(x, rect.min_y(), x + width, rect.max_y()));
        x += width + gap;
    }
    parts.finish()
}
