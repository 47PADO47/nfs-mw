//! The Custom radio card (Custom HUD 2026, PR 11b): the song on the air on a Custom card at the bottom left of the
//! content box (`docs/specs/custom-hud/layout.md`, the bottom-left zone), above the corner minimap while it
//! is up. A few bars dance in its tab; the title is in the display face, the artist and album under it
//! in the secondary colour, and the time played at the right in the numeric face.
//!
//! - **State.** The song and how long ago it was announced come from the radio feed (`radio_feed.rs`), as before; the
//!   window and the `[custom_hud]` options (scale, text size, opacity, motion reduction) from the Custom feed.
//! - **Place.** `radio_placement::card_rect`, from the content box's bottom-left anchor (`HudBox`), at the HUD scale.
//! - **Timing.** The card is up for [`SHOW_SECS`] after the announcement. It fades in over the motion table's `fade_in`
//!   and slides in from the left over `slide` (no slide with motion reduction), and fades out over the last `fade_out`
//!   seconds ([`card_opacity`]). Its whole alpha is multiplied by `[custom_hud] opacity`. An idle card, or one past its
//!   time, builds nothing.
//!
//! [`opacity`] is the older timing (a one-second fade at the end), which the Remastered card still reads through the
//! radio feed.

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::feed::{CustomFeed, CustomFeedCell};
use super::map::place;
use super::parts::{Card, Drawn, Parts, edges, left, right};
use super::radio_feed::{RadioFeed, RadioFeedCell};
use super::radio_placement;
use super::shape::{Shape, ease_out};
use super::text::Label;
use super::tokens::{Motion, keys, ramp};

/// How long a card stays up after the radio changed, in seconds, and how much of that the older timing fades out over.
pub(super) const SHOW_SECS: f32 = 6.0;
pub(super) const FADE_SECS: f32 = 1.0;

/// The rows' text sizes at scale 1.
const TITLE_SIZE: f32 = 17.0;
const DETAIL_SIZE: f32 = 11.0;

/// The depth of the card and of the text over it.
const CARD_Z: f32 = 2.0;
const TEXT_Z: f32 = 1.0;

/// The Custom `RadioCard` component. Built per resolve from the shared feeds; it holds no state of its own.
pub struct RadioCard {
    radio: RadioFeedCell,
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl RadioCard {
    /// The card that reads the song from `radio` and the window and options from `feed` (the cells the Custom theme
    /// holds).
    pub fn new(radio: RadioFeedCell, feed: CustomFeedCell) -> Self {
        Self { radio, feed, drawn: Drawn::default() }
    }
}

impl Component for RadioCard {
    /// The card does not use `bounds`: its place comes from the HUD layout, not from the slot it is drawn in.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        self.drawn = parts(&self.radio.snapshot(), &feed, cx);
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The card's parts for one frame, back to front: nothing when there is no card or it is not showing.
fn parts(radio: &RadioFeed, feed: &CustomFeed, cx: &LayoutCx<'_>) -> Drawn {
    let Some(card) = radio.card.as_ref() else { return Drawn::default() };
    let settings = &feed.settings;
    let motion = Motion::for_settings(settings);
    let opacity = card_opacity(radio.age, &motion);
    if opacity <= 0.0 {
        return Drawn::default();
    }
    // The radio is a package of its own: the Speedbreaker leaves it up. The drag strip has no map to stand clear of.
    let whole = feed.frame().with_shown(1.0);
    let frame = match feed.hud.drag {
        true => whole,
        false => place::cleared(whole, settings),
    };
    let mut parts = Parts::new(cx, frame, settings);
    parts.fade(opacity);
    let slide = -(1.0 - ease_out(radio.age, 2.0 * motion.slide)) * 3.0 * motion.slide_distance;
    let rect = radio_placement::card_rect(&frame, settings.text_size, slide);
    let faces = parts.card(rect, Card { tab: radio_placement::TAB, key: keys::TEXT, solid: false, z: CARD_Z });
    equaliser(&mut parts, faces.tab, faces.icon, radio.age, motion.pulse_moves);
    let split = faces.text.min_y() + radio_placement::TITLE_SHARE * faces.text.h;
    let title = edges(faces.text.min_x(), faces.text.min_y() + 2.0 * parts.scale(), faces.text.max_x(), split);
    let line = edges(title.min_x(), split - parts.scale(), title.max_x(), faces.text.max_y() - 2.0 * parts.scale());
    let label = Label::display(card.title.to_uppercase(), TITLE_SIZE).justify(left()).z(TEXT_Z);
    let label = parts.fitted(label, title.w);
    parts.text(label, title);
    let time = Label::numeric(card.status(), DETAIL_SIZE).colour(keys::TEXT_SECONDARY).justify(right()).z(TEXT_Z);
    let room = line.w - parts.width(&time) - 8.0 * parts.scale();
    parts.text(time, line);
    let credit = Label::label(card.credit(), DETAIL_SIZE).colour(keys::TEXT_SECONDARY).justify(left()).z(TEXT_Z);
    let credit = parts.fitted(credit, room);
    parts.text(credit, line);
    parts.finish()
}

/// Four bars dancing in the tab while the song plays; at rest with motion reduction.
fn equaliser(parts: &mut Parts<'_>, tab: Rect, key: &str, age: f32, moves: bool) {
    let s = parts.scale();
    let colour = parts.colour(key, 1.0);
    let foot = tab.y + 0.27 * tab.h;
    let mut bars = Shape::new().at_depth(TEXT_Z);
    for (i, (rest, speed)) in [(0.55, 9.1), (1.0, 7.3), (0.7, 11.7), (0.4, 8.3)].into_iter().enumerate() {
        let level: f32 = match moves {
            true => 0.3 + 0.7 * (age * speed + i as f32 * 1.7).sin().abs(),
            false => rest,
        };
        let h = 0.54 * tab.h * level;
        bars = bars.slab(Rect::new(tab.x + (i as f32 - 1.5) * 4.2 * s, foot - h / 2.0, 2.6 * s, h), colour);
    }
    parts.shape(bars);
}

/// The card's opacity `age` seconds after its announcement, in `motion`: rising over `fade_in`, 1 while it is up, and
/// falling to 0 over the last `fade_out` seconds before [`SHOW_SECS`].
pub(super) fn card_opacity(age: f32, motion: &Motion) -> f32 {
    if !(0.0..SHOW_SECS).contains(&age) {
        return 0.0;
    }
    let rise = ramp(age, motion.fade_in);
    let fall = ramp(SHOW_SECS - age, motion.fade_out);
    rise.min(fall)
}

/// The older timing, which the Remastered card reads through `RadioFeed::opacity`: 1 while the card is up, falling to 0
/// over the last [`FADE_SECS`], and 0 from [`SHOW_SECS`] on.
pub(super) fn opacity(age: f32) -> f32 {
    ((SHOW_SECS - age) / FADE_SECS).clamp(0.0, 1.0)
}
