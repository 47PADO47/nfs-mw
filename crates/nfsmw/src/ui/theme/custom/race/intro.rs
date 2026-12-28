//! The race's intro card and countdown (`docs/specs/custom-hud/race.md` section 2), drawn in the `Banner` slot.
//!
//! - **Intro card**, in the top-left column, so the start lights and the road stay clear: the race type, the track's name
//!   where the language has one, the laps of a lapped race, and the opponents. It slides in with the intro and leaves
//!   when the countdown starts. It is a view of the race's own intro timing, never a timer.
//! - **Countdown**, top-centre in the upper third: very large digits `3`, `2`, `1`, then the game's `GO`, one stamp per
//!   step (a held highlight under motion reduction), from `RaceHud::count`, over three lamps that light with the steps. The
//!   `GO` leaves towards the player as the lamps part ([`go_leaves`]).

use blackbox_ui::Rect;

use crate::hud::{Count, RaceIntro};
use crate::i18n::t;

use super::super::layout::Anchor;
use super::super::parts::{Parts, centred, edges, left};
use super::super::shape::{Shape, ease_out, leaned, mix};
use super::super::text::Label;
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::race_type;

/// The card at scale 1: its width, the type's slab and its size, a line's height, what the name's line adds to it, and
/// the texts' sizes.
const WIDTH: f32 = 230.0;
const TYPE_ROW: f32 = 20.0;
const TYPE_SIZE: f32 = 17.0;
const TYPE_PAD: f32 = 9.0;
const LINE: f32 = 15.0;
const NAME_EXTRA: f32 = 13.0;
const NAME_SIZE: f32 = 17.0;
const LINE_SIZE: f32 = 12.0;
/// The gap between the type's tile and the lines' panel, and the room beside the lines.
const PANEL_GAP: f32 = 2.5;
const LINE_PAD: f32 = 10.0;
/// How long after one line the next arrives, seconds.
const STAGGER: f32 = 0.07;
/// The countdown's box at scale 1, and how far down from the safe area's top its centre sits (the upper third).
const COUNT_BOX: (f32, f32) = (130.0, 84.0);
pub const COUNT_DOWN: f32 = 100.0;
/// The countdown digits' size at scale 1, how much larger a step starts, and the lamps under it.
const COUNT_SIZE: f32 = 84.0;
const COUNT_GROWTH: f32 = 0.7;
const LAMP: (f32, f32) = (30.0, 5.0);
const LAMP_GAP: f32 = 5.0;
/// The `GO` leaving: how long it takes, seconds, how much larger it gets, and how far the outer lamps go, at scale 1.
pub const GO_LEAVES: f32 = 0.18;
const GO_GROWTH: f32 = 0.35;
const LAMPS_PART: f32 = 46.0;

/// The lines of the intro card, from the top: the type, the name, the laps and opponents, the opponents' names.
pub fn intro_lines(intro: &RaceIntro) -> Vec<String> {
    let mut lines = vec![race_type(intro.kind).to_uppercase()];
    lines.extend(intro.name.clone());
    let mut facts = Vec::new();
    facts.extend(intro.laps.map(|laps| t!("hud-intro-laps", laps = laps)));
    if !intro.opponents.is_empty() {
        facts.push(t!("hud-intro-opponents", n = intro.opponents.len()));
    }
    if !facts.is_empty() {
        lines.push(facts.join(" \u{b7} "));
    }
    if !intro.opponents.is_empty() {
        lines.push(intro.opponents.join(", "));
    }
    lines
}

/// The intro card at `top` units down the top-left column, `age` seconds into the intro: the type on a tile of the accent,
/// then the other lines on a panel under it, each arriving a moment after the one above.
pub fn intro_card(parts: &mut Parts<'_>, intro: &RaceIntro, top: f32, age: f32, motion: &Motion) {
    let (s, t) = (parts.scale(), parts.sizing().text_size);
    let mut lines = intro_lines(intro).into_iter();
    let Some(kind) = lines.next() else { return };
    let rows: Vec<String> = lines.collect();
    let name_extra = match rows.is_empty() {
        true => 0.0,
        false => NAME_EXTRA,
    };
    let height = (TYPE_ROW + LINE * rows.len() as f32 + name_extra) * t;
    let ground = parts.place(Anchor::TopLeft, (0.0, top), (WIDTH, height));
    let arrive = |i: usize| ease_out(age - i as f32 * STAGGER, 2.0 * motion.slide);
    let shift = |i: usize| -3.0 * motion.slide_distance * (1.0 - arrive(i)) * s;
    let label = Label::stencil(kind, TYPE_SIZE).colour(keys::ON_ACCENT).justify(centred());
    let width = parts.width(&label) + 2.0 * TYPE_PAD * s;
    let slab = Rect::new(
        ground.min_x() + width / 2.0 + shift(0),
        ground.min_y() + TYPE_ROW * t * s / 2.0,
        width,
        TYPE_ROW * t * s,
    );
    parts.tile(slab, keys::ACCENT);
    parts.text(label, slab);
    let mut y = slab.max_y() + PANEL_GAP * s;
    let body = edges(ground.min_x(), y, ground.max_x(), ground.max_y().max(y));
    let x = body.x + shift(1);
    if !rows.is_empty() {
        parts.dim(arrive(1), |parts| parts.panel(leaned(Rect { x, ..body }, slab.y)));
    }
    for (i, line) in rows.into_iter().enumerate() {
        let (label, row) = match i {
            0 => (Label::display(line.to_uppercase(), NAME_SIZE), LINE + NAME_EXTRA - 6.0),
            _ => (Label::label(line, LINE_SIZE).colour(keys::TEXT_SECONDARY), LINE),
        };
        let (from, to) = (ground.min_x() + LINE_PAD * s, ground.max_x() - LINE_PAD * s);
        let cell = leaned(edges(from + shift(i + 1), y, to + shift(i + 1), y + row * t * s), slab.y);
        let label = parts.fitted(label.justify(left()), cell.w);
        parts.dim(arrive(i + 1), |parts| parts.text(label, cell));
        y = cell.max_y();
    }
}

/// The countdown's step `count`, `age` seconds after it came up: the number stamps down from large, a light flashes
/// behind it, and three leaning lamps under it light up one by one, all of them at the start.
pub fn countdown(parts: &mut Parts<'_>, count: Count, age: f32, motion: &Motion) {
    let t = ease_out(age, motion.pulse);
    let grow = match motion.pulse_moves {
        true => 1.0 + COUNT_GROWTH * (1.0 - t),
        false => 1.0,
    };
    let (key, lit) = match count {
        Count::Three => (keys::ACCENT, 1),
        Count::Two => (keys::ACCENT, 2),
        Count::One => (keys::ACCENT, 3),
        Count::Go => (keys::SUCCESS, 3),
    };
    let s = parts.scale();
    let rect = parts.place(Anchor::TopCentre, (0.0, COUNT_DOWN - COUNT_BOX.1 / 2.0), COUNT_BOX);
    let glow = parts.colour(key, 0.12 + 0.45 * (1.0 - t));
    parts.shape(Shape::new().light((rect.x, rect.y), (1.3 * rect.w, 1.1 * rect.h), glow));
    let text = match count {
        Count::Go => Label::stencil(count.text(), COUNT_SIZE * grow).colour(key),
        _ => Label::stencil(count.text(), COUNT_SIZE * grow),
    };
    parts.dim(t.max(0.3), |parts| parts.bare(text.justify(centred()), rect));
    let (on, off, white) = (parts.colour(key, 1.0), parts.colour(keys::INK, 0.55), parts.colour(keys::TEXT, 1.0));
    let mut lamps = Shape::new();
    for i in 0..3 {
        // The lamp of this step comes on white; at the start all of them do.
        let new = i + 1 == lit || count == Count::Go;
        let colour = match i < lit {
            true if new && motion.pulse_moves => mix(white, on, t),
            true => on,
            false => off,
        };
        lamps = lamps.slab(lamp(rect, i, 0.0, s), colour);
    }
    parts.shape(lamps);
}

/// The lamp `i` of the three under `rect`, the outer ones `apart` units further out.
fn lamp(rect: Rect, i: usize, apart: f32, s: f32) -> Rect {
    let away = (i as f32 - 1.0) * (LAMP.0 + LAMP_GAP + apart);
    Rect::new(rect.x + away * s, rect.max_y() + 8.0 * s, LAMP.0 * s, LAMP.1 * s)
}

/// The `GO`, `gone` seconds after the countdown was over.
pub fn go_leaves(parts: &mut Parts<'_>, gone: f32, motion: &Motion) {
    let t = ramp(gone, GO_LEAVES);
    let (grow, apart) = match motion.pulse_moves {
        true => (1.0 + GO_GROWTH * t * t, LAMPS_PART * t * t),
        false => (1.0, 0.0),
    };
    let s = parts.scale();
    let rect = parts.place(Anchor::TopCentre, (0.0, COUNT_DOWN - COUNT_BOX.1 / 2.0), COUNT_BOX);
    let text = Label::stencil(Count::Go.text(), COUNT_SIZE * grow).colour(keys::SUCCESS).justify(centred());
    parts.dim(1.0 - t, |parts| {
        parts.bare(text, rect);
        let green = parts.colour(keys::SUCCESS, 1.0);
        let lamps = (0..3).fold(Shape::new(), |shape, i| shape.slab(lamp(rect, i, apart, s), green));
        parts.shape(lamps);
    });
}
