//! The Custom `Notifications` slot: the notification stack and the feedback lane's chip, drawn from the frame's
//! [`NotificationView`](super::feed::NotificationView) in the Custom feed (`docs/specs/custom-hud/notifications.md`
//! section 6, `feedback.md` section 1). The queue that decides what shows is the HUD's (`hud/notify/`); this module
//! only draws it.
//!
//! - `stack`: up to three cards at the left-middle, the most urgent on top.
//! - `lane`: the chip just above the cluster.
//! - `icon`: the pictograms beside every notice and chip.
//!
//! `layout` does the frame's work, as the other Custom components do: it reads the feed and lays every part out at its
//! fade, and `build` emits what `layout` made. With no notice and no chip it emits nothing.

pub(super) mod icon;
mod lane;
mod stack;
#[cfg(test)]
mod tests;

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::feed::{CustomFeed, CustomFeedCell};
use super::layout::HudBox;
use super::parts::{Drawn, Parts};
use super::tokens::Motion;

/// The Custom `Notifications` component. Built per resolve from the shared feed; it holds no state of its own.
pub struct Notifications {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl Notifications {
    /// The stack and the lane that read `feed` (the cell the Custom theme holds).
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for Notifications {
    /// The slot's place comes from the HUD layout in the feed, not from `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        self.drawn = draw(&self.feed.get(), cx);
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// Every part of the stack and the lane for `feed`, laid out against `cx`.
fn draw(feed: &CustomFeed, cx: &LayoutCx<'_>) -> Drawn {
    let Some(view) = &feed.notifications else { return Drawn::default() };
    let frame = HudBox::new(feed.screen, feed.settings.scale);
    let motion = Motion::for_settings(&feed.settings);
    let mut parts = Parts::new(cx, frame, &feed.settings);
    stack::draw(&mut parts, &view.notices, &frame, motion);
    lane::draw(&mut parts, view.chip.as_ref(), feed, motion);
    parts.finish()
}
