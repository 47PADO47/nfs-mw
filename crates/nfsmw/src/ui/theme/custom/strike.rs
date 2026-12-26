//! The card that strikes the screen when the player does something worth one: a cop car wrecked (`pursuit/takedown.rs`)
//! and a speed camera passed (`camera_card.rs`), in the `Banner` slot.
//!
//! ```text
//! ▟▟ [icon] what it is about     ▛▛
//! ▟▟ [icon] THE FIGURE unit      ▛▛
//! ```
//!
//! It keeps the rhythm of the original's line, whose script both of them play (`docs/specs/hud-pursuit-takedown.md`
//! section 3): it is on screen within 40 ms, falls to its size in a tenth of a second, shakes until 300 ms, stands still, and
//! leaves in the last 180 ms. A flash and a light mark the hit. One that comes while the card of the one before is up
//! strikes that card again. Without motion the card only fades in and out.

use std::f32::consts::PI;

use blackbox_feng::fe_hash_upper;
use blackbox_ui::{Component, DEFAULT_Z, Image, LayoutCx, Rect, Skin};

use super::feed::CustomFeed;
use super::layout::Anchor;
use super::parts::{Parts, edges, left};
use super::race::intro::COUNT_DOWN;
use super::radar;
use super::shape::{Shape, ease_back, leaned};
use super::text::Label;
use super::tokens::{Motion, keys, ramp};

/// The card's time, seconds: the length of the original's script, when the fall ends, when the shake does, and how long
/// the leaving, the flash and the first frames take.
pub const CARD_S: f32 = 2.4;
pub const FALL_S: f32 = 0.10;
pub const SETTLE_S: f32 = 0.30;
const LEAVE_S: f32 = 0.18;
const FLASH_S: f32 = 0.20;
const COME_S: f32 = 0.04;
/// How much larger the card starts, how far it gives when it lands, and how far it shakes at scale 1.
const FALL: f32 = 0.75;
const GIVE: f32 = 0.09;
const SHAKE: f32 = 5.0;
/// The gap between the parts of the card and the room beside the words, at scale 1.
pub const GAP: f32 = 2.0;
const PAD: f32 = 13.0;
/// The widest the words may get, and the room between the figure and its unit.
const WORDS: f32 = 190.0;
const UNIT_GAP: f32 = 5.0;
/// The slashes that close the card: the width of one, the way from one to the next, and how long they take out.
const SLASH: f32 = 4.2;
const SLASH_STEP: f32 = 8.0;
const SLASH_S: f32 = 0.22;
/// The light behind the card at rest and when it lands.
const LIGHT: (f32, f32) = (0.10, 0.65);

/// How the card stands at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub opacity: f32,
    /// Its size, 1 at rest.
    pub size: f32,
    /// How far it is shaken off its place, units at scale 1.
    pub shake: (f32, f32),
    /// The flash over it, 1 as it lands.
    pub flash: f32,
    /// How far its slashes are out.
    pub slashes: f32,
}

/// The card `age` seconds after a hit `hard` times as strong as the plain one. A `chained` one strikes the card that is up.
pub fn pose(age: f32, hard: f32, chained: bool, motion: &Motion) -> Pose {
    let come = match motion.pulse_moves {
        true => ramp(age, COME_S).max(0.33),
        false => ramp(age, motion.fade_in),
    };
    let up = match chained {
        true => 1.0,
        false => come,
    };
    let opacity = up * (1.0 - ramp(age - (CARD_S - LEAVE_S), LEAVE_S));
    if !motion.pulse_moves {
        return Pose { opacity, size: 1.0, shake: (0.0, 0.0), flash: 0.0, slashes: 1.0 };
    }
    let falling = 1.0 - ramp(age, FALL_S);
    let landed = ramp(age - FALL_S, SETTLE_S - FALL_S);
    let rest = 1.0 - landed;
    let shaken = match falling > 0.0 {
        true => 0.0,
        false => SHAKE * hard * rest * rest,
    };
    Pose {
        opacity,
        size: 1.0 + FALL * hard * falling * falling - GIVE * hard * (landed * PI).sin() * rest,
        shake: (shaken * (age * 92.0).sin(), 0.6 * shaken * (age * 117.0).cos()),
        flash: 1.0 - ramp(age - FALL_S, FLASH_S),
        slashes: ease_back(age - 0.6 * FALL_S, SLASH_S),
    }
}

/// What a card says and how large its parts are at scale 1.
pub struct Card {
    /// The original's icon. It has a dark edge of its own, so it is white on every tile.
    pub icon: &'static str,
    /// The colour of the tile, the slashes and the light.
    pub key: &'static str,
    /// The small line, the figure under it, and the word after the figure.
    pub title: String,
    pub figure: String,
    pub unit: String,
    /// The card's height, which is the tile's width too, and the size of the three texts.
    pub height: f32,
    pub sizes: (f32, f32, f32),
    /// How large the card stands, and how many slashes close each end.
    pub size: f32,
    pub slashes: u32,
}

/// Where the parts of a drawn card are.
pub struct Places {
    pub card: Rect,
    pub tile: Rect,
    /// What was left free at the right end.
    pub end: Rect,
}

/// How far under the safe area's top the middle of a card of `height` is at scale 1: where the countdown and the end of a
/// chase stand, above the road, or right under the rear-view mirror.
pub fn middle(feed: &CustomFeed, height: f32) -> f32 {
    COUNT_DOWN.max(radar::down(feed, &feed.frame()) + height / 2.0)
}

/// Draws `card` round `middle` in its `pose`, with `end` units kept free at its right end. [`flash`] goes over it when the
/// rest of it is drawn.
pub fn draw(parts: &mut Parts<'_>, card: &Card, middle: f32, pose: &Pose, end: f32) -> Places {
    parts.fade(pose.opacity);
    let size = pose.size * card.size;
    let s = parts.scale();
    let u = size * s * parts.sizing().text_size;
    let height = card.height * u;
    let figure = Label::stencil(card.figure.clone(), card.sizes.1 * size).justify(left());
    let unit = Label::heading(card.unit.to_uppercase(), card.sizes.2 * size);
    let unit = unit.colour(keys::TEXT_SECONDARY).justify(left());
    let title = Label::display(card.title.to_uppercase(), card.sizes.0 * size).justify(left());
    let title = parts.fitted(title, WORDS * u);
    let after = parts.width(&figure) + UNIT_GAP * u;
    let words = (after + parts.width(&unit)).max(parts.width(&title));
    let body = words + 2.0 * PAD * u;
    let whole = height + GAP * u + body + end * u;

    let place = parts.place(Anchor::TopCentre, (0.0, middle), (1.0, 0.0));
    let rect = Rect::new(place.x + pose.shake.0 * s, place.y + pose.shake.1 * s, whole, height);
    let light = parts.colour(card.key, LIGHT.0 + LIGHT.1 * pose.flash * pose.flash);
    parts.shape(Shape::new().light((rect.x, rect.y), (0.72 * whole, 1.7 * height), light));
    slashes(parts, rect, card, pose.slashes * u);

    let tile = edges(rect.min_x(), rect.min_y(), rect.min_x() + height, rect.max_y());
    let panel = edges(tile.max_x() + GAP * u, rect.min_y(), tile.max_x() + GAP * u + body, rect.max_y());
    parts.panel(panel);
    parts.tile(tile, card.key);
    icon(parts, card.icon, Rect { w: 0.957 * tile.w, h: 0.957 * tile.h, ..tile });
    let row = |from: f32, down: f32, to: f32| {
        let left = panel.min_x() + PAD * u + from;
        let cell = edges(left, rect.min_y() + down * height, panel.max_x(), rect.min_y() + to * height);
        leaned(cell, rect.y)
    };
    // The title takes a band as high as its letters, the figure the rest.
    let split = (0.08 + 1.12 * card.sizes.0 / card.height).min(0.4);
    parts.text(title, row(0.0, 0.08, split));
    parts.text(figure, row(0.0, split, 0.98));
    parts.text(unit, row(after, split + 0.16, 1.0));
    Places { card: rect, tile, end: edges(panel.max_x() + GAP * u, rect.min_y(), rect.max_x(), rect.max_y()) }
}

/// The flash of the hit over the whole `card`.
pub fn flash(parts: &mut Parts<'_>, card: Rect, pose: &Pose) {
    parts.shape(Shape::new().slab(card, parts.colour(keys::TEXT, 0.85 * pose.flash * pose.flash)));
}

/// The slashes that close the `rect` of `card` at both ends, `out` units away from behind it.
fn slashes(parts: &mut Parts<'_>, rect: Rect, card: &Card, out: f32) {
    let paint = parts.colour(card.key, 1.0);
    let mut shape = Shape::new();
    for side in [-1.0, 1.0] {
        for step in 1..=card.slashes {
            let away = rect.w / 2.0 + out * (SLASH_STEP * step as f32 - SLASH / 2.0);
            shape = shape.slab(Rect::new(rect.x + side * away, rect.y, SLASH * out.max(0.0), rect.h), paint);
        }
    }
    parts.shape(shape);
}

fn icon(parts: &mut Parts<'_>, texture: &str, rect: Rect) {
    let white = parts.colour(keys::TEXT, 1.0);
    let mut icon = Image::raw(fe_hash_upper(texture)).with_tint(white).with_z(DEFAULT_Z);
    icon.layout(&LayoutCx::new(&Skin::new(), 0.0), rect);
    parts.push(icon);
}
