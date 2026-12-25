//! The takedown card in the `Banner` slot (`docs/specs/custom-hud/pursuit.md` section 2.2): a cop car wrecked in the chase,
//! with what it was worth as the thing read first.
//!
//! ```text
//! ▟▟ [icon] CIVIC CRUISER      [x2] ▛▛
//! ▟▟ [icon] +5,000 BOUNTY      [x2] ▛▛
//! ```
//!
//! It keeps the rhythm of the original's line (`docs/specs/hud-pursuit-takedown.md` section 3): it is on screen within 40 ms,
//! falls to its size in a tenth of a second, shakes until 300 ms, stands still, and leaves in the last 180 ms. A flash and
//! a light mark the hit.
//!
//! A wreck inside the destruction window of the one before strikes the card that is still up instead of bringing a new one:
//! it falls harder and shakes more, its multiplier lands on a tile of its own, and a slash more closes the card at each
//! end. At the highest multiplier the card turns to `danger`. Without motion the card only fades in and out.

use std::f32::consts::PI;

use blackbox_feng::fe_hash_upper;
use blackbox_ui::{Component, DEFAULT_Z, Image, LayoutCx, Rect, Skin};

use super::super::layout::Anchor;
use super::super::parts::{Parts, centred, edges, left, on};
use super::super::race::intro::COUNT_DOWN;
use super::super::shape::{Shape, ease_back, leaned};
use super::super::text::Label;
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::grouped;
use crate::hud::{Message, Wreck};
use crate::i18n::t;

/// The card's time, seconds: the length of the original's script, when the fall ends, when the shake does, and how long
/// the leaving, the flash and the first frames take.
const CARD_S: f32 = 2.4;
const FALL_S: f32 = 0.10;
const SETTLE_S: f32 = 0.30;
const LEAVE_S: f32 = 0.18;
const FLASH_S: f32 = 0.20;
const COME_S: f32 = 0.04;
/// How much larger the card starts, how far it gives when it lands, and how far it shakes at scale 1.
const FALL: f32 = 0.75;
const GIVE: f32 = 0.09;
const SHAKE: f32 = 5.0;
/// What each step of the combo adds to the hit and to the card's size, and the highest multiplier of the game. The hardest
/// hit stays clear of the pursuit panel, where the count of wrecks lights up at the same moment.
const HARDER: f32 = 0.2;
const LARGER: f32 = 0.08;
const HIGHEST: u32 = 3;
/// How long after the card its multiplier lands, and how much larger that starts.
const COMBO_LATE: f32 = 0.07;
const COMBO_FALL: f32 = 1.3;
/// The card at scale 1: its height, the tiles of the icon and of the multiplier, the icon, and the room beside the words.
const HEIGHT: f32 = 46.0;
const TILE: f32 = 46.0;
const COMBO_TILE: f32 = 50.0;
const ICON: f32 = 44.0;
const PAD: f32 = 13.0;
const GAP: f32 = 2.0;
/// The widest the words may get, and where the name ends and the bounty starts down the card.
const WORDS: f32 = 190.0;
const SPLIT: f32 = 0.36;
/// The text sizes: the bounty, the word after it, the car's name and the multiplier.
const BOUNTY: f32 = 31.0;
const WORD: f32 = 9.0;
const NAME: f32 = 11.5;
const COMBO: f32 = 31.0;
/// The slashes that close the card: the width of one, the way from one to the next, and how long they take out.
const SLASH: f32 = 4.2;
const SLASH_STEP: f32 = 8.0;
const SLASH_S: f32 = 0.22;
/// The light behind the card at rest and when it lands.
const LIGHT: (f32, f32) = (0.10, 0.65);

/// The wreck the card is about, as the frames before it saw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub serial: u32,
    /// Elapsed seconds when it came.
    pub since: f32,
    /// Whether the card of the wreck before it was still up.
    pub chained: bool,
}

/// The hit after a frame whose line is `message`: a new serial is a new hit, a line that is no takedown ends it.
pub fn hit(old: Option<Hit>, message: Option<&Message>, now: f32) -> Option<Hit> {
    let serial = message.filter(|message| message.wreck.is_some())?.serial;
    match old {
        Some(old) if old.serial == serial => Some(old),
        _ => Some(Hit { serial, since: now, chained: old.is_some() }),
    }
}

/// How the card stands at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    opacity: f32,
    /// Its size, 1 at rest.
    size: f32,
    /// How far it is shaken off its place, units at scale 1.
    shake: (f32, f32),
    /// The flash over it, 1 as it lands.
    flash: f32,
    /// How far its slashes are out.
    slashes: f32,
}

/// The card `age` seconds after a hit of the multiplier `combo`.
fn pose(age: f32, combo: u32, chained: bool, motion: &Motion) -> Pose {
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
    let hard = 1.0 + HARDER * (combo - 1) as f32;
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

/// Draws the card for `wreck`, `age` seconds after its `hit`, where the countdown and the end of a chase stand: above the
/// road, clear of the bars at the bottom.
pub fn draw(parts: &mut Parts<'_>, wreck: &Wreck, (hit, age): (Hit, f32), motion: &Motion) {
    let combo = wreck.combo.clamp(1, HIGHEST);
    let pose = pose(age, combo, hit.chained, motion);
    parts.fade(pose.opacity);
    let key = match combo {
        HIGHEST => keys::DANGER,
        _ => keys::ACCENT,
    };
    let size = pose.size * (1.0 + LARGER * (combo - 1) as f32);
    let s = parts.scale();
    let u = size * s * parts.sizing().text_size;
    let bounty = Label::stencil(format!("+{}", grouped(wreck.bounty)), BOUNTY * size).justify(left());
    let word = Label::heading(t!("hud-pursuit-bounty-label").to_uppercase(), WORD * size);
    let word = word.colour(keys::TEXT_SECONDARY).justify(left());
    let name = Label::display(wreck.car.to_uppercase(), NAME * size).justify(left());
    let name = parts.fitted(name, WORDS * u);
    let figure = parts.width(&bounty);
    let words = (figure + 5.0 * u + parts.width(&word)).max(parts.width(&name));
    let combo_width = match combo {
        1 => 0.0,
        _ => (GAP + COMBO_TILE) * u,
    };
    let body = words + 2.0 * PAD * u;
    let whole = (TILE + GAP) * u + body + combo_width;

    let place = parts.place(Anchor::TopCentre, (0.0, COUNT_DOWN - HEIGHT / 2.0), (1.0, HEIGHT));
    let (x, y) = (place.x + pose.shake.0 * s, place.y + pose.shake.1 * s);
    let card = Rect::new(x, y, whole, HEIGHT * u);
    let light = parts.colour(key, LIGHT.0 + LIGHT.1 * pose.flash * pose.flash);
    parts.shape(Shape::new().light((x, y), (0.72 * whole, 1.7 * card.h), light));
    slashes(parts, card, (combo, key), pose.slashes * u);

    let tile = edges(card.min_x(), card.min_y(), card.min_x() + TILE * u, card.max_y());
    let panel = edges(tile.max_x() + GAP * u, card.min_y(), tile.max_x() + GAP * u + body, card.max_y());
    parts.panel(panel);
    parts.tile(tile, key);
    wrecked_icon(parts, Rect::new(tile.x, tile.y, ICON * u, ICON * u));
    let row = |from: f32, down: f32, to: f32| {
        let left = panel.min_x() + PAD * u + from;
        let cell = edges(left, card.min_y() + down * card.h, panel.max_x(), card.min_y() + to * card.h);
        leaned(cell, y)
    };
    parts.text(name, row(0.0, 0.08, SPLIT));
    parts.text(bounty, row(0.0, SPLIT, 0.98));
    parts.text(word, row(figure + 5.0 * u, SPLIT + 0.16, 1.0));
    if combo > 1 {
        let tile = edges(panel.max_x() + GAP * u, card.min_y(), card.max_x(), card.max_y());
        combo_tile(parts, tile, (combo, size), age, motion);
    }
    parts.shape(Shape::new().slab(card, parts.colour(keys::TEXT, 0.85 * pose.flash * pose.flash)));
}

/// The slashes that close `card` at both ends, one for each step of the combo, `out` units away from behind it.
fn slashes(parts: &mut Parts<'_>, card: Rect, (combo, key): (u32, &str), out: f32) {
    let paint = parts.colour(key, 1.0);
    let mut shape = Shape::new();
    for side in [-1.0, 1.0] {
        for step in 1..=combo {
            let away = card.w / 2.0 + out * (SLASH_STEP * step as f32 - SLASH / 2.0);
            shape = shape.slab(Rect::new(card.x + side * away, card.y, SLASH * out.max(0.0), card.h), paint);
        }
    }
    parts.shape(shape);
}

/// The original's icon of a cop taken out. It has a dark edge of its own, so it is white on every tile.
fn wrecked_icon(parts: &mut Parts<'_>, rect: Rect) {
    let white = parts.colour(keys::TEXT, 1.0);
    let mut icon = Image::raw(fe_hash_upper("COPS_TAKENOUT_ICON")).with_tint(white).with_z(DEFAULT_Z);
    icon.layout(&LayoutCx::new(&Skin::new(), 0.0), rect);
    parts.push(icon);
}

/// The multiplier on its white tile: it lands a moment after the card.
fn combo_tile(parts: &mut Parts<'_>, tile: Rect, (combo, size): (u32, f32), age: f32, motion: &Motion) {
    let falling = match motion.pulse_moves {
        true => 1.0 - ramp(age - COMBO_LATE, FALL_S),
        false => 0.0,
    };
    let share = 1.0 - falling * falling;
    parts.dim(share, |parts| {
        parts.tile(tile, keys::TEXT);
        let label = Label::stencil(format!("x{combo}"), COMBO * size * (1.0 + COMBO_FALL * falling * falling));
        parts.text(label.colour(on(keys::TEXT)).justify(centred()), tile);
    });
}

#[cfg(test)]
#[path = "takedown_tests.rs"]
mod tests;
