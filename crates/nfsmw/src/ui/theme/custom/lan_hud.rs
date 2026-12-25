//! The Custom LAN session HUD (`LanHud`): what a LAN session adds over the world, in the pieces the rest of the Custom
//! HUD is made of (`parts.rs`), placed from the content box's anchors (`layout.rs`) at `[custom_hud] scale`, `text_size`
//! and `opacity`.
//!
//! - **Feed.** The chat and the session notices on a panel at the bottom left, above the vehicle condition,
//!   the newest line lowest, each led by a small bar in its kind's colour. Each line keeps the fade the LAN front end
//!   gives it; a notice is in the secondary colour.
//! - **Countdown and vote.** The countdown in the upper third, centred; a vote on a band of its own under it.
//! - **Spectator.** At the top right: the heading over the name of who is followed, and the racers' board.
//!
//! It reads the LAN cell for what to show and the Custom feed for the `[custom_hud]` options; the window's shape comes
//! with the LAN HUD (`LanHud::aspect`).

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::feed::CustomFeedCell;
use super::layout::{Anchor, HudBox};
use super::map::place;
use super::parts::{Drawn, Parts, centred, edges, left, right};
use super::shape::Shape;
use super::text::{Label, size};
use super::tokens::keys;
use crate::i18n::t;
use crate::settings::hud::HudSettings;
use crate::ui::present::{FENG_HEIGHT, Screen};
use crate::ui::theme::{LanCell, LanHud, LanLineKind, LanSpectator};

/// The feed's width, its offset up from the bottom-left anchor (clear of the vehicle condition), the bar that leads a
/// line with the gap after it, and the lines' size and distance, at scale 1.
const FEED_WIDTH: f32 = 340.0;
const FEED_RAISE: f32 = 44.0;
const BAR: (f32, f32) = (2.5, 10.0);
const BAR_GAP: f32 = 7.0;
const LINE_SIZE: f32 = 12.0;
const LINE_PITCH: f32 = 16.0;
/// The countdown's drop below the top-centre anchor and its size, and the vote's band under it.
const COUNTDOWN_DROP: f32 = 62.0;
const COUNTDOWN: (f32, f32) = (420.0, 32.0);
const COUNTDOWN_SIZE: f32 = 28.0;
const VOTE_DROP: f32 = 102.0;
const VOTE: (f32, f32) = (380.0, 24.0);
/// The spectator's column: its width, the heading's height and the followed name's size and height, at scale 1.
const SPECTATOR_WIDTH: f32 = 220.0;
const HEADING_ROW: f32 = 13.0;
const NAME_SIZE: f32 = 20.0;
const NAME_ROW: f32 = 24.0;
/// The room round what stands on a panel, at scale 1.
const PAD: f32 = 10.0;

/// The Custom component of the `LanHud` slot.
pub struct LanHudParts {
    cell: LanCell,
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl LanHudParts {
    /// The session HUD in `cell`, at the options in `feed`.
    pub fn new(cell: LanCell, feed: CustomFeedCell) -> Self {
        Self { cell, feed, drawn: Drawn::default() }
    }
}

impl Component for LanHudParts {
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        self.drawn = match self.cell.hud() {
            Some(hud) => drawn(cx, &hud, &self.feed.get().settings),
            None => Drawn::default(),
        };
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The window of a LAN HUD `aspect` wide, as the layout reads a screen.
fn screen_of(aspect: f32) -> Screen {
    Screen { width: FENG_HEIGHT * aspect, height: FENG_HEIGHT, pixels_per_point: 1.0 }
}

fn drawn(cx: &LayoutCx<'_>, hud: &LanHud, settings: &HudSettings) -> Drawn {
    let frame = place::cleared(HudBox::new(screen_of(hud.aspect), settings.scale), settings);
    let mut parts = Parts::new(cx, frame, settings);
    feed(&mut parts, hud);
    if let Some(countdown) = &hud.countdown {
        let rect = parts.place(Anchor::TopCentre, (0.0, COUNTDOWN_DROP), COUNTDOWN);
        let label = Label::stencil(countdown.clone(), COUNTDOWN_SIZE).justify(centred());
        let width = parts.width(&label) + 2.0 * PAD * parts.scale();
        parts.band(Rect { w: width.min(rect.w), ..rect }, keys::ACCENT);
        parts.text(label, rect);
    }
    if let Some(vote) = &hud.vote {
        let rect = parts.place(Anchor::TopCentre, (0.0, VOTE_DROP), VOTE);
        parts.band(rect, keys::ACCENT);
        let label = parts.fitted(Label::label(vote.clone(), LINE_SIZE + 1.0).justify(centred()), 0.8 * rect.w);
        parts.text(label, rect);
    }
    if let Some(following) = &hud.spectator {
        spectator(&mut parts, following);
    }
    parts.finish()
}

/// The feed at the bottom left, the newest line lowest.
fn feed(parts: &mut Parts<'_>, hud: &LanHud) {
    if hud.feed.is_empty() {
        return;
    }
    let s = parts.scale();
    let height = LINE_PITCH * parts.sizing().text_size * hud.feed.len() as f32;
    let place = parts.place(Anchor::BottomLeft, (PAD, -FEED_RAISE), (FEED_WIDTH, height));
    let pitch = place.h / hud.feed.len() as f32;
    let brightest = hud.feed.iter().map(|line| line.opacity).fold(0.0, f32::max);
    parts.dim(brightest.clamp(0.0, 1.0), |parts| parts.panel(place.inset(-PAD * s, -3.0 * s)));
    for (i, line) in hud.feed.iter().enumerate() {
        let (text, bar) = match line.kind {
            LanLineKind::Chat => (keys::TEXT, keys::ACCENT),
            LanLineKind::Notice => (keys::TEXT_SECONDARY, keys::TEXT_SECONDARY),
        };
        let y = place.min_y() + pitch * (i as f32 + 0.5);
        let row = edges(place.min_x() + (BAR.0 + BAR_GAP) * s, y - pitch / 2.0, place.max_x(), y + pitch / 2.0);
        parts.dim(line.opacity.clamp(0.0, 1.0), |parts| {
            let colour = parts.colour(bar, 1.0);
            let lead = Rect::new(place.min_x() + BAR.0 * s / 2.0, y, BAR.0 * s, BAR.1 * s);
            parts.shape(Shape::new().slab(lead, colour));
            parts.text(Label::label(line.text.clone(), LINE_SIZE).colour(text).justify(left()), row);
        });
    }
}

/// The spectator's column at the top right: the heading, who is followed, and the racers in order.
fn spectator(parts: &mut Parts<'_>, spectator: &LanSpectator) {
    let s = parts.scale();
    let t = parts.sizing().text_size;
    let rows = LINE_PITCH * spectator.board.len() as f32;
    let place = parts.place(Anchor::TopRight, (-PAD, 3.0), (SPECTATOR_WIDTH, (HEADING_ROW + NAME_ROW + rows) * t));
    parts.panel(place.inset(-PAD * s, -3.0 * s));
    let row = |top: f32, height: f32| {
        let top = place.min_y() + top * t * s;
        edges(place.min_x(), top, place.max_x(), top + height * t * s)
    };
    let heading = Label::heading(t!("lan-hud-spectating").to_uppercase(), size::HEADING);
    parts.text(heading.justify(right()), row(0.0, HEADING_ROW));
    let name = Label::display(spectator.following.clone(), NAME_SIZE).justify(right());
    let name = parts.fitted(name, place.w);
    parts.text(name, row(HEADING_ROW, NAME_ROW));
    for (i, line) in spectator.board.iter().enumerate() {
        let label = Label::numeric(line.clone(), LINE_SIZE).colour(keys::TEXT_SECONDARY).justify(right());
        parts.text(label, row(HEADING_ROW + NAME_ROW + LINE_PITCH * i as f32, LINE_PITCH));
    }
}
